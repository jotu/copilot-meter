//! Pure glue between stored data and what the UI shows.
use crate::status::Status;

/// What we currently know, for the menubar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Freshness {
    /// No data yet.
    Loading,
    /// The latest poll succeeded.
    Fresh(Status),
    /// The latest poll failed; these are the last known numbers.
    Stale(Status),
    /// The token was rejected.
    Unauthorized,
}

/// Menubar title, e.g. `6684/7000 ▲`.
pub fn menubar_text(allowance: f64, state: &Freshness) -> String {
    let (status, stale) = match state {
        Freshness::Loading => return "?".into(),
        Freshness::Unauthorized => return "⛔".into(),
        Freshness::Fresh(status) => (status, false),
        Freshness::Stale(status) => (status, true),
    };
    // `+ 0.0` turns a rounded -0.0 into 0.0 so we never print "-0".
    let remaining = status.remaining.round() + 0.0;
    let mut text = format!("{remaining:.0}/{allowance:.0}");
    if status.over_pace {
        text.push_str(" ▲");
    }
    if stale {
        text.push_str(" ⚠");
    }
    text
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Today,
    Week,
    Month,
}

/// What a tab plots, built from stored day totals and today's snapshots.
pub fn tab_chart(
    tab: Tab,
    now: time::OffsetDateTime,
    allowance: f64,
    days: &[crate::store::DayTotal],
    snapshots: &[crate::store::Snapshot],
) -> crate::chart::ChartData {
    let now = now.to_offset(time::UtcOffset::UTC);
    let days_in_month = f64::from(now.month().length(now.year()));
    let month = || crate::chart::chart(&month_samples(now, days), allowance, days_in_month);
    match tab {
        Tab::Month => month(),
        Tab::Week => {
            let (lo, hi) = crate::chart::week_window(now.date());
            crate::chart::window(&month(), lo, hi)
        }
        Tab::Today => {
            let today = now.date();
            let before_today: f64 = days
                .iter()
                .filter(|d| d.date < today)
                .map(|d| d.credits)
                .sum();
            let samples = crate::intraday::today_samples(before_today, snapshots, today);
            let (lo, hi) = crate::chart::day_window(today);
            crate::chart::window(
                &crate::chart::chart(&samples, allowance, days_in_month),
                lo,
                hi,
            )
        }
    }
}

/// Cumulative samples from the month start: one per finished day, then one at `now`.
fn month_samples(
    now: time::OffsetDateTime,
    days: &[crate::store::DayTotal],
) -> Vec<crate::chart::Sample> {
    use crate::chart::Sample;
    let today = now.date();
    let credits_on = |day: u8| {
        days.iter()
            .find(|d| d.date.day() == day)
            .map_or(0.0, |d| d.credits)
    };
    let mut samples = vec![Sample { x: 0.0, y: 0.0 }];
    let mut total = 0.0;
    for day in 1..today.day() {
        total += credits_on(day);
        samples.push(Sample {
            x: f64::from(day),
            y: total,
        });
    }
    total += credits_on(today.day());
    let into_today = (now - today.midnight().assume_utc()).as_seconds_f64() / 86_400.0;
    samples.push(Sample {
        x: f64::from(today.day() - 1) + into_today,
        y: total,
    });
    samples
}

/// Heading shown above the chart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub title: String,
    pub subline: String,
}

/// Heading for a tab: what period is being shown, and where we are in it. UTC, like the data.
pub fn header(tab: Tab, now: time::OffsetDateTime) -> Header {
    let now = now.to_offset(time::UtcOffset::UTC);
    let date = now.date();
    let month_name = date.month().to_string();
    let days_in_month = date.month().length(date.year());
    match tab {
        Tab::Month => {
            let left = days_in_month - date.day();
            let resets = match left {
                0 => "resets at midnight UTC".to_string(),
                1 => "resets in 1 day".to_string(),
                n => format!("resets in {n} days"),
            };
            Header {
                title: format!("{month_name} {}", date.year()),
                subline: format!("Day {} of {days_in_month} · {resets}", date.day()),
            }
        }
        Tab::Week => {
            let monday =
                date.day() as i64 - 1 - i64::from(date.weekday().number_days_from_monday());
            let first = (monday + 1).max(1);
            let last = (monday + 7).min(i64::from(days_in_month));
            Header {
                title: format!("{first} – {last} {} {}", &month_name[..3], date.year()),
                subline: format!("Week {} · Monday to Sunday, UTC", date.iso_week()),
            }
        }
        Tab::Today => Header {
            title: format!("{} {} {month_name}", date.weekday(), date.day()),
            subline: "UTC day".into(),
        },
    }
}

/// Where the month is heading if usage continues at the average rate so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Projection {
    pub end_total: f64,
    /// From `(now, used)` to `(month end, end_total)`, in chart coordinates.
    pub line: [crate::chart::Sample; 2],
}

/// Linear extrapolation of month-to-date usage. `None` while it would be mostly noise.
pub fn project(used: f64, now: time::OffsetDateTime) -> Option<Projection> {
    let now = now.to_offset(time::UtcOffset::UTC);
    let days_in_month = f64::from(now.month().length(now.year()));
    let elapsed = f64::from(now.day() - 1)
        + (now - now.date().midnight().assume_utc()).as_seconds_f64() / 86_400.0;
    if elapsed < 3.0 {
        return None;
    }
    let end_total = used / elapsed * days_in_month;
    Some(Projection {
        end_total,
        line: [
            crate::chart::Sample {
                x: elapsed,
                y: used,
            },
            crate::chart::Sample {
                x: days_in_month,
                y: end_total,
            },
        ],
    })
}

/// Dates covered by a tab, as `(first, end_exclusive)`. Weeks are clipped to their month.
pub fn period(tab: Tab, date: time::Date) -> (time::Date, time::Date) {
    let first_of_next_month = || {
        let (year, month) = match date.month() {
            time::Month::December => (date.year() + 1, time::Month::January),
            m => (date.year(), m.next()),
        };
        time::Date::from_calendar_date(year, month, 1).expect("first of a month is valid")
    };
    match tab {
        Tab::Today => (date, date + time::Duration::days(1)),
        Tab::Month => (
            date.replace_day(1).expect("day 1 is valid"),
            first_of_next_month(),
        ),
        Tab::Week => {
            let monday =
                date - time::Duration::days(i64::from(date.weekday().number_days_from_monday()));
            let first = if monday.month() == date.month() {
                monday
            } else {
                date.replace_day(1).expect("day 1 is valid")
            };
            let end = (monday + time::Duration::days(7)).min(first_of_next_month());
            (first, end)
        }
    }
}

/// One row of the per-model breakdown.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelShare {
    pub name: String,
    pub credits: f64,
    /// Fraction of the period's total, 0..=1.
    pub share: f64,
}

/// Largest `top` models (input is largest first), the rest lumped into "Other".
pub fn model_shares(models: &[crate::usage::ModelUsage], top: usize) -> Vec<ModelShare> {
    let total: f64 = models.iter().map(|m| m.credits).sum();
    let row = |name: &str, credits: f64| ModelShare {
        name: name.into(),
        credits,
        share: credits / total,
    };
    let mut rows: Vec<ModelShare> = models
        .iter()
        .take(top)
        .map(|m| row(&m.model, m.credits))
        .collect();
    if models.len() > top {
        let rest: f64 = models[top..].iter().map(|m| m.credits).sum();
        rows.push(row("Other", rest));
    }
    rows
}

use time::{Date, OffsetDateTime};

use crate::store::Store;

/// Why a billing API call failed.
#[derive(Debug, Clone, PartialEq)]
pub enum ApiError {
    /// 401/403: the token is invalid or lacks permission; retrying won't help.
    Unauthorized,
    /// Anything else (offline, rate limit, 5xx): try again on the next poll.
    Transient(String),
}

/// The billing API, as seen by the poller.
pub trait UsageApi {
    /// Gross credits used on one UTC day.
    fn fetch_day(&self, date: Date) -> Result<f64, ApiError>;
}

#[derive(Debug)]
pub enum RefreshError {
    Api(ApiError),
    Store(rusqlite::Error),
}

/// One poll cycle: bring the store up to date and return the month-to-date total.
pub fn refresh(
    store: &Store,
    api: &dyn UsageApi,
    now: OffsetDateTime,
) -> Result<f64, RefreshError> {
    let now = now.to_offset(time::UtcOffset::UTC);
    let today = now.date();

    let cached: std::collections::HashMap<Date, f64> = store
        .days_in_month(today.year(), today.month())
        .map_err(RefreshError::Store)?
        .into_iter()
        .filter(|d| d.is_final)
        .map(|d| (d.date, d.credits))
        .collect();

    // Fetch everything first so a failure part-way leaves the store untouched.
    let mut days = Vec::new();
    for day in 1..=today.day() {
        let date = today
            .replace_day(day)
            .expect("day of month so far is valid");
        match cached.get(&date) {
            Some(&credits) => days.push((date, credits, false)),
            None => {
                let credits = api.fetch_day(date).map_err(RefreshError::Api)?;
                days.push((date, credits, true));
            }
        }
    }

    let mut total = 0.0;
    for (date, credits, fetched) in days {
        if fetched {
            let is_final = (today - date).whole_days() >= 2;
            store
                .save_day(date, credits, is_final)
                .map_err(RefreshError::Store)?;
        }
        total += credits;
    }
    store
        .record_snapshot(now, total)
        .map_err(RefreshError::Store)?;
    Ok(total)
}

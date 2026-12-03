mod common;

use common::{at, dec};
use copilot_meter::chart::{ChartData, Sample, Segment};
use copilot_meter::store::{DayTotal, Snapshot};
use copilot_meter::view::{Tab, tab_chart};

// Allowance 31 over December's 31 days => pace is exactly 1 credit per day.
const ALLOWANCE: f64 = 31.0;

fn day(d: u8, credits: f64) -> DayTotal {
    DayTotal {
        date: dec(d),
        credits,
        is_final: true,
    }
}

fn pts(points: &[(f64, f64)]) -> Vec<Sample> {
    points.iter().map(|&(x, y)| Sample { x, y }).collect()
}

fn usage(chart: &ChartData) -> Vec<(bool, Vec<Sample>)> {
    chart
        .usage
        .iter()
        .map(|Segment { over, points }| (*over, points.clone()))
        .collect()
}

#[test]
fn month_line_ends_at_now_not_at_the_end_of_today() {
    // Dec 1: 0.5, Dec 2: 0.5, Dec 3 so far (noon): 0.25.
    let days = [day(1, 0.5), day(2, 0.5), day(3, 0.25)];

    let chart = tab_chart(Tab::Month, at(3, 12, 0), ALLOWANCE, &days, &[]);

    assert_eq!(chart.pace, pts(&[(0.0, 0.0), (31.0, 31.0)]));
    assert_eq!(
        usage(&chart),
        vec![(
            false,
            pts(&[(0.0, 0.0), (1.0, 0.5), (2.0, 1.0), (2.5, 1.25)])
        )]
    );
}

#[test]
fn days_missing_from_the_store_count_as_zero() {
    // Nothing stored for Dec 1.
    let days = [day(2, 0.5), day(3, 0.25)];

    let chart = tab_chart(Tab::Month, at(3, 12, 0), ALLOWANCE, &days, &[]);

    assert_eq!(
        usage(&chart),
        vec![(
            false,
            pts(&[(0.0, 0.0), (1.0, 0.0), (2.0, 0.5), (2.5, 0.75)])
        )]
    );
}

#[test]
fn first_week_is_clipped_to_the_month_start_and_pace_covers_just_the_week() {
    // Thu Dec 3 is in the week Mon Nov 30..Sun Dec 6, clamped to x = 0..6.
    let days = [day(1, 0.5), day(2, 0.5), day(3, 0.25)];

    let chart = tab_chart(Tab::Week, at(3, 12, 0), ALLOWANCE, &days, &[]);

    assert_eq!(chart.pace, pts(&[(0.0, 0.0), (6.0, 6.0)]));
    assert_eq!(
        usage(&chart),
        vec![(
            false,
            pts(&[(0.0, 0.0), (1.0, 0.5), (2.0, 1.0), (2.5, 1.25)])
        )]
    );
}

#[test]
fn a_later_week_starts_at_its_monday_with_the_month_to_date_total() {
    // Thu Dec 10 noon; the week is Mon Dec 7 (x=6) .. Mon Dec 14 (x=13). 1 credit per day so far.
    let days: Vec<DayTotal> = (1..=9).map(|d| day(d, 1.0)).collect();

    let chart = tab_chart(Tab::Week, at(10, 12, 0), ALLOWANCE, &days, &[]);

    assert_eq!(chart.pace, pts(&[(6.0, 6.0), (13.0, 13.0)]));
    assert_eq!(
        usage(&chart),
        vec![(
            false,
            pts(&[(6.0, 6.0), (7.0, 7.0), (8.0, 8.0), (9.0, 9.0), (9.5, 9.0)])
        )]
    );
}

#[test]
fn today_starts_at_midnight_with_yesterdays_total_and_follows_snapshots() {
    // Dec 1: 1, Dec 2: 1, Dec 3 so far: 0.5. Snapshots carry month-to-date totals.
    let days = [day(1, 1.0), day(2, 1.0), day(3, 0.5)];
    let snaps = [
        Snapshot {
            at: at(3, 6, 0),
            month_total: 2.25,
        },
        Snapshot {
            at: at(3, 12, 0),
            month_total: 2.5,
        },
    ];

    let chart = tab_chart(Tab::Today, at(3, 12, 0), ALLOWANCE, &days, &snaps);

    // Day window x = 2..3; usage rides exactly on the pace line so it stays "under".
    assert_eq!(chart.pace, pts(&[(2.0, 2.0), (3.0, 3.0)]));
    assert_eq!(
        usage(&chart),
        vec![(false, pts(&[(2.0, 2.0), (2.25, 2.25), (2.5, 2.5)]))]
    );
}

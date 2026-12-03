mod common;

use common::at;
use copilot_meter::chart::Sample;
use copilot_meter::view::{Projection, project};

// December has 31 days; `now` below is 12:00 on day N, i.e. N - 0.5 days into the month.

#[test]
fn hidden_for_the_first_three_days() {
    assert_eq!(project(100.0, at(3, 23, 0)), None);
}

#[test]
fn extrapolates_the_average_daily_rate_to_month_end() {
    // Dec 11 12:00 = 10.5 days elapsed; 105 credits => 10/day => 310 over 31 days.
    let p = project(105.0, at(11, 12, 0)).unwrap();
    assert_eq!(p.end_total, 310.0);
    assert_eq!(
        p.line,
        [Sample { x: 10.5, y: 105.0 }, Sample { x: 31.0, y: 310.0 }]
    );
}

#[test]
fn shows_from_the_start_of_day_four() {
    assert!(project(30.0, at(4, 0, 0)).is_some());
}

#[test]
fn the_end_total_can_exceed_any_allowance() {
    let p: Projection = project(7000.0, at(11, 12, 0)).unwrap();
    assert!(p.end_total > 20_000.0);
}

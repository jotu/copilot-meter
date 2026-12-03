use copilot_meter::chart::{ChartData, Sample, day_window, month_chart, week_window, window};
use time::{Date, Month};

fn dec(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, day).unwrap()
}

fn assert_close(got: &ChartData, want_pace: &[(f64, f64)], want_usage: &[(bool, Vec<(f64, f64)>)]) {
    let close = |a: &[Sample], b: &[(f64, f64)]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, &(x, y))| (p.x - x).abs() < 1e-9 && (p.y - y).abs() < 1e-9)
    };
    let usage_ok = got.usage.len() == want_usage.len()
        && got
            .usage
            .iter()
            .zip(want_usage)
            .all(|(g, (over, pts))| g.over == *over && close(&g.points, pts));
    assert!(
        close(&got.pace, want_pace) && usage_ok,
        "got {got:#?}\nwant pace {want_pace:?}\nwant usage {want_usage:?}"
    );
}

#[test]
fn window_cuts_pace_and_segments_with_interpolated_edges() {
    // Same crossing chart as the chart tests: under up to (1.25, 1.25), over after that.
    let full = month_chart(&[0.5, 3.0], 30.0, 30.0);
    let w = window(&full, 0.5, 1.5);
    assert_close(
        &w,
        &[(0.5, 0.5), (1.5, 1.5)],
        &[
            (false, vec![(0.5, 0.25), (1.0, 0.5), (1.25, 1.25)]),
            (true, vec![(1.25, 1.25), (1.5, 2.0)]),
        ],
    );
}

#[test]
fn day_window_spans_that_utc_day() {
    assert_eq!(day_window(dec(3)), (2.0, 3.0));
}

#[test]
fn first_week_is_clamped_to_the_month_start() {
    // Dec 1 2026 is a Tuesday; Thu Dec 3 is in the week Mon Nov 30 .. Sun Dec 6.
    assert_eq!(week_window(dec(3)), (0.0, 6.0));
}

#[test]
fn middle_week_runs_monday_to_next_monday() {
    // Thu Dec 10 -> Mon Dec 7 (x=6) .. Mon Dec 14 (x=13).
    assert_eq!(week_window(dec(10)), (6.0, 13.0));
}

#[test]
fn last_week_is_clamped_to_the_month_end() {
    // Tue Dec 29 -> Mon Dec 28 (x=27) .. would be Jan 4, clamped to 31 days.
    assert_eq!(week_window(dec(29)), (27.0, 31.0));
}

#[test]
fn a_sample_exactly_on_the_window_edge_is_not_duplicated() {
    // Samples at x = 0, 1, 2; the window starts exactly on the sample at x = 1.
    let full = month_chart(&[1.0, 1.0], 30.0, 30.0);
    let w = window(&full, 1.0, 2.0);
    assert_close(
        &w,
        &[(1.0, 1.0), (2.0, 2.0)],
        &[(false, vec![(1.0, 1.0), (2.0, 2.0)])],
    );
}

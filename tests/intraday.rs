mod common;

use common::{at, dec};
use copilot_meter::chart::Sample;
use copilot_meter::intraday::today_samples;
use copilot_meter::store::Snapshot;

fn snap(day: u8, hour: u8, minute: u8, total: f64) -> Snapshot {
    Snapshot {
        at: at(day, hour, minute),
        month_total: total,
    }
}

fn s(x: f64, y: f64) -> Sample {
    Sample { x, y }
}

#[test]
fn curve_starts_at_midnight_with_yesterdays_total_then_follows_snapshots() {
    let got = today_samples(
        100.0,
        &[snap(3, 6, 0, 110.0), snap(3, 12, 0, 130.0)],
        dec(3),
    );
    // Dec 3 begins at x=2 (two full days elapsed); 06:00 is a quarter day later.
    assert_eq!(got, vec![s(2.0, 100.0), s(2.25, 110.0), s(2.5, 130.0)]);
}

#[test]
fn before_any_snapshot_today_the_curve_is_just_the_starting_point() {
    assert_eq!(today_samples(100.0, &[], dec(3)), vec![s(2.0, 100.0)]);
}

#[test]
fn snapshots_from_other_days_are_ignored() {
    let got = today_samples(
        100.0,
        &[
            snap(2, 23, 55, 90.0), // yesterday
            snap(3, 6, 0, 110.0),  // today
            snap(4, 0, 0, 150.0),  // tomorrow's midnight is not part of today
        ],
        dec(3),
    );
    assert_eq!(got, vec![s(2.0, 100.0), s(2.25, 110.0)]);
}

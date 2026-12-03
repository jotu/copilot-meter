use copilot_meter::status::Status;
use copilot_meter::view::{Freshness, menubar_text};

fn status(remaining: f64, over_pace: bool) -> Status {
    Status {
        remaining,
        over_pace,
        over_allowance: remaining < 0.0,
    }
}

#[test]
fn fresh_and_under_pace_shows_remaining_over_allowance() {
    assert_eq!(
        menubar_text(7000.0, &Freshness::Fresh(status(6684.0, false))),
        "6684/7000"
    );
}

#[test]
fn over_pace_adds_a_marker() {
    assert_eq!(
        menubar_text(7000.0, &Freshness::Fresh(status(6684.0, true))),
        "6684/7000 ▲"
    );
}

#[test]
fn stale_data_adds_a_warning_after_any_pace_marker() {
    assert_eq!(
        menubar_text(7000.0, &Freshness::Stale(status(6684.0, false))),
        "6684/7000 ⚠"
    );
    assert_eq!(
        menubar_text(7000.0, &Freshness::Stale(status(6684.0, true))),
        "6684/7000 ▲ ⚠"
    );
}

#[test]
fn loading_and_unauthorized_have_their_own_symbols() {
    assert_eq!(menubar_text(7000.0, &Freshness::Loading), "?");
    assert_eq!(menubar_text(7000.0, &Freshness::Unauthorized), "⛔");
}

#[test]
fn remaining_is_rounded_and_never_shows_negative_zero() {
    assert_eq!(
        menubar_text(7000.0, &Freshness::Fresh(status(6683.6, false))),
        "6684/7000"
    );
    assert_eq!(
        menubar_text(7000.0, &Freshness::Fresh(status(-0.4, true))),
        "0/7000 ▲"
    );
    assert_eq!(
        menubar_text(7000.0, &Freshness::Fresh(status(-120.0, true))),
        "-120/7000 ▲"
    );
}

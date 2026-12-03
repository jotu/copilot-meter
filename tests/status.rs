use copilot_meter::status::{Status, status};

#[test]
fn under_pace() {
    assert_eq!(
        status(7000.0, 100.0, 500.0),
        Status {
            remaining: 6900.0,
            over_pace: false,
            over_allowance: false
        }
    );
}

#[test]
fn over_pace_but_within_allowance() {
    assert_eq!(
        status(7000.0, 600.0, 500.0),
        Status {
            remaining: 6400.0,
            over_pace: true,
            over_allowance: false
        }
    );
}

#[test]
fn over_allowance_goes_negative() {
    assert_eq!(
        status(7000.0, 7100.0, 7000.0),
        Status {
            remaining: -100.0,
            over_pace: true,
            over_allowance: true
        }
    );
}

#[test]
fn exactly_on_pace_and_exactly_at_allowance_are_not_over() {
    assert_eq!(
        status(7000.0, 7000.0, 7000.0),
        Status {
            remaining: 0.0,
            over_pace: false,
            over_allowance: false
        }
    );
}

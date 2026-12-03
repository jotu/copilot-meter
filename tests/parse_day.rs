use copilot_meter::usage::parse_day;
use serde_json::Value;

fn fixture_day(date: &str) -> Value {
    let all: Value =
        serde_json::from_str(include_str!("fixtures/usage-month.json")).expect("fixture parses");
    all[date].clone()
}

#[test]
fn sums_gross_credits_across_models() {
    // 167.44478 + 41.21636 + 4.824515 from the three models on that day
    let got = parse_day(&fixture_day("2026-12-03"));
    assert!((got - 213.485655).abs() < 1e-9, "got {got}");
}

#[test]
fn day_without_usage_is_exactly_zero() {
    let got = parse_day(&fixture_day("2026-12-01"));
    assert_eq!(got, 0.0);
    assert!(got.is_sign_positive(), "must not be -0.0");
}

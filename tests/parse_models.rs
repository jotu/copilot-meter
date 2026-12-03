use copilot_meter::usage::{ModelUsage, parse_models};
use serde_json::{Value, json};

fn fixture_day(date: &str) -> Value {
    let all: Value =
        serde_json::from_str(include_str!("fixtures/usage-month.json")).expect("fixture parses");
    all[date].clone()
}

fn m(model: &str, credits: f64) -> ModelUsage {
    ModelUsage {
        model: model.into(),
        credits,
    }
}

#[test]
fn lists_credits_per_model_largest_first() {
    assert_eq!(
        parse_models(&fixture_day("2026-12-03")),
        vec![
            m("Claude Opus 5.5", 167.44478),
            m("Claude Sonnet 5.5", 41.21636),
            m("GPT-6.1 Terra", 4.824515),
        ]
    );
}

#[test]
fn day_without_usage_has_no_models() {
    assert_eq!(parse_models(&fixture_day("2026-12-01")), vec![]);
}

#[test]
fn items_of_the_same_model_are_summed_and_zero_models_dropped() {
    let response = json!({"usageItems": [
        {"model": "A", "grossQuantity": 1.5},
        {"model": "B", "grossQuantity": 0.0},
        {"model": "A", "grossQuantity": 2.0},
    ]});
    assert_eq!(parse_models(&response), vec![m("A", 3.5)]);
}

#[test]
fn an_item_without_a_model_is_called_unknown() {
    let response = json!({"usageItems": [{"grossQuantity": 4.0}]});
    assert_eq!(parse_models(&response), vec![m("Unknown", 4.0)]);
}

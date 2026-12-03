use serde_json::Value;

/// Total gross AI credits in one day's billing API response.
pub fn parse_day(response: &Value) -> f64 {
    let total: f64 = response["usageItems"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i["grossQuantity"].as_f64())
                .sum()
        })
        .unwrap_or(0.0);
    // An empty float sum is -0.0 in Rust; normalise so it never reaches the UI.
    total + 0.0
}

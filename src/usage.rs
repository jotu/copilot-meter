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

/// Credits attributed to one model.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelUsage {
    pub model: String,
    pub credits: f64,
}

/// Gross credits per model for one day's response: largest first, zero models dropped.
pub fn parse_models(response: &Value) -> Vec<ModelUsage> {
    let mut totals: Vec<ModelUsage> = Vec::new();
    for item in response["usageItems"].as_array().into_iter().flatten() {
        let Some(credits) = item["grossQuantity"].as_f64() else {
            continue;
        };
        let model = item["model"].as_str().unwrap_or("Unknown");
        match totals.iter_mut().find(|t| t.model == model) {
            Some(t) => t.credits += credits,
            None => totals.push(ModelUsage {
                model: model.into(),
                credits,
            }),
        }
    }
    totals.retain(|t| t.credits > 0.0);
    totals.sort_by(|a, b| {
        b.credits
            .total_cmp(&a.credits)
            .then_with(|| a.model.cmp(&b.model))
    });
    totals
}

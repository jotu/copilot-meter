/// A point on a chart. `x` is days since the UTC month start, `y` is cumulative credits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
}

/// A run of the usage line that is entirely under or entirely over the pace line.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub over: bool,
    pub points: Vec<Sample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChartData {
    /// The blue plan line.
    pub pace: Vec<Sample>,
    /// The green/red usage line.
    pub usage: Vec<Segment>,
}

/// Build chart data from cumulative samples (ordered by x).
pub fn chart(samples: &[Sample], allowance: f64, days_in_month: f64) -> ChartData {
    let pace_at = |x: f64| allowance / days_in_month * x;
    let mut usage: Vec<Segment> = Vec::new();
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (d0, d1) = (a.y - pace_at(a.x), b.y - pace_at(b.x));
        if d0 * d1 < 0.0 {
            // Strictly opposite sides: split where usage meets the pace line.
            let t = d0 / (d0 - d1);
            let mid = Sample { x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y) };
            push_interval(&mut usage, a, mid, d0 > 0.0);
            push_interval(&mut usage, mid, b, d1 > 0.0);
        } else {
            push_interval(&mut usage, a, b, d0 + d1 > 0.0);
        }
    }
    ChartData {
        pace: vec![Sample { x: 0.0, y: 0.0 }, Sample { x: days_in_month, y: allowance }],
        usage,
    }
}

/// Append a straight interval, extending the last segment when it has the same colour.
fn push_interval(usage: &mut Vec<Segment>, a: Sample, b: Sample, over: bool) {
    match usage.last_mut() {
        Some(last) if last.over == over => last.points.push(b),
        _ => usage.push(Segment { over, points: vec![a, b] }),
    }
}

/// Build chart data from per-day credit totals, starting at the month start.
pub fn month_chart(daily: &[f64], allowance: f64, days_in_month: f64) -> ChartData {
    let mut total = 0.0;
    let mut samples = vec![Sample { x: 0.0, y: 0.0 }];
    for (i, credits) in daily.iter().enumerate() {
        total += credits;
        samples.push(Sample { x: (i + 1) as f64, y: total });
    }
    chart(&samples, allowance, days_in_month)
}

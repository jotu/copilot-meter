use copilot_meter::chart::{ChartData, Sample, Segment, month_chart};

// Allowance 30 over 30 days => pace is exactly 1 credit per day, easy to check by hand.
const ALLOWANCE: f64 = 30.0;
const DAYS: f64 = 30.0;

fn s(x: f64, y: f64) -> Sample {
    Sample { x, y }
}

fn seg(over: bool, pts: &[(f64, f64)]) -> Segment {
    Segment {
        over,
        points: pts.iter().map(|&(x, y)| s(x, y)).collect(),
    }
}

fn chart_of(daily: &[f64]) -> ChartData {
    month_chart(daily, ALLOWANCE, DAYS)
}

#[test]
fn usage_below_pace_is_one_under_segment_and_pace_spans_the_month() {
    let c = chart_of(&[0.5, 0.5]);
    assert_eq!(c.pace, vec![s(0.0, 0.0), s(30.0, 30.0)]);
    assert_eq!(
        c.usage,
        vec![seg(false, &[(0.0, 0.0), (1.0, 0.5), (2.0, 1.0)])]
    );
}

#[test]
fn usage_above_pace_is_one_over_segment() {
    // Starts exactly on the pace line at x=0 (touching counts as under), then leaves it upward.
    let c = chart_of(&[5.0, 5.0]);
    assert_eq!(
        c.usage,
        vec![seg(true, &[(0.0, 0.0), (1.0, 5.0), (2.0, 10.0)])]
    );
}

#[test]
fn crossing_up_splits_exactly_at_the_intersection() {
    // Day 1: 0.5 (pace 1). Day 2: +3 => 3.5 (pace 2). Between x=1 and 2 usage is .5+3t,
    // pace is 1+t, they meet at t=0.25 => (1.25, 1.25).
    let c = chart_of(&[0.5, 3.0]);
    assert_eq!(
        c.usage,
        vec![
            seg(false, &[(0.0, 0.0), (1.0, 0.5), (1.25, 1.25)]),
            seg(true, &[(1.25, 1.25), (2.0, 3.5)]),
        ]
    );
}

#[test]
fn crossing_back_below_pace_splits_again() {
    // 3.5 on day 1 then idle: pace catches up with the flat usage line at x=3.5.
    let c = chart_of(&[3.5, 0.0, 0.0, 0.0]);
    assert_eq!(
        c.usage,
        vec![
            seg(
                true,
                &[(0.0, 0.0), (1.0, 3.5), (2.0, 3.5), (3.0, 3.5), (3.5, 3.5)]
            ),
            seg(false, &[(3.5, 3.5), (4.0, 3.5)]),
        ]
    );
}

#[test]
fn usage_exactly_on_pace_counts_as_under() {
    let c = chart_of(&[1.0, 1.0]);
    assert_eq!(
        c.usage,
        vec![seg(false, &[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)])]
    );
}

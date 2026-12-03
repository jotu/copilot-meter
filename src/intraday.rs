use time::Date;

use crate::chart::Sample;
use crate::store::Snapshot;

/// Samples for the Today chart: it starts at 00:00 UTC with the total through yesterday and
/// follows each snapshot taken on `day`. `x` is days since the month start.
pub fn today_samples(total_before_today: f64, snapshots: &[Snapshot], day: Date) -> Vec<Sample> {
    let start_x = f64::from(day.day() - 1);
    let day_start = day.midnight().assume_utc();
    let mut samples = vec![Sample {
        x: start_x,
        y: total_before_today,
    }];
    let day_end = day_start + time::Duration::days(1);
    for snap in snapshots
        .iter()
        .filter(|s| s.at >= day_start && s.at < day_end)
    {
        let seconds_in = (snap.at - day_start).as_seconds_f64();
        samples.push(Sample {
            x: start_x + seconds_in / 86_400.0,
            y: snap.month_total,
        });
    }
    samples
}

mod common;

use common::at;
use copilot_meter::view::{Tab, header};

fn h(tab: Tab, day: u8, hour: u8) -> (String, String) {
    let h = header(tab, at(day, hour, 0));
    (h.title, h.subline)
}

#[test]
fn month_names_the_month_and_counts_days() {
    assert_eq!(
        h(Tab::Month, 4, 12),
        (
            "December 2026".into(),
            "Day 4 of 31 · resets in 27 days".into()
        )
    );
}

#[test]
fn month_reset_wording_near_the_end() {
    assert_eq!(h(Tab::Month, 30, 9).1, "Day 30 of 31 · resets in 1 day");
    assert_eq!(
        h(Tab::Month, 31, 9).1,
        "Day 31 of 31 · resets at midnight UTC"
    );
}

#[test]
fn first_week_is_clipped_to_the_month_start() {
    // Dec 1 2026 is a Tuesday, so the week of Dec 3 only has Dec 1 to Dec 6 in this month.
    assert_eq!(
        h(Tab::Week, 3, 12),
        (
            "1 – 6 Dec 2026".into(),
            "Week 49 · Monday to Sunday, UTC".into()
        )
    );
}

#[test]
fn a_full_week_spans_monday_to_sunday() {
    assert_eq!(h(Tab::Week, 10, 12).0, "7 – 13 Dec 2026");
}

#[test]
fn last_week_is_clipped_to_the_month_end() {
    // Mon Dec 28 .. Sun Jan 3, clipped to Dec 31.
    assert_eq!(h(Tab::Week, 30, 12).0, "28 – 31 Dec 2026");
}

#[test]
fn today_names_the_weekday_and_date() {
    assert_eq!(
        h(Tab::Today, 3, 12),
        ("Thursday 3 December".into(), "UTC day".into())
    );
}

#[test]
fn week_number_is_the_iso_week() {
    assert_eq!(h(Tab::Week, 10, 12).1, "Week 50 · Monday to Sunday, UTC");
    // Mon Dec 28 2026 starts ISO week 53 (2026 has 53 weeks).
    assert_eq!(h(Tab::Week, 30, 12).1, "Week 53 · Monday to Sunday, UTC");
}

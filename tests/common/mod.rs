#![allow(dead_code)]
use time::{Date, Month, OffsetDateTime};

/// December 2026 date.
pub fn dec(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, day).unwrap()
}

/// UTC timestamp on a December 2026 day.
pub fn at(day: u8, hour: u8, minute: u8) -> OffsetDateTime {
    dec(day).with_hms(hour, minute, 0).unwrap().assume_utc()
}

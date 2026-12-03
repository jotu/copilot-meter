//! Pure glue between stored data and what the UI shows.
use crate::status::Status;

/// What we currently know, for the menubar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Freshness {
    /// No data yet.
    Loading,
    /// The latest poll succeeded.
    Fresh(Status),
    /// The latest poll failed; these are the last known numbers.
    Stale(Status),
    /// The token was rejected.
    Unauthorized,
}

/// Menubar title, e.g. `6684/7000 ▲`.
pub fn menubar_text(allowance: f64, state: &Freshness) -> String {
    let (status, stale) = match state {
        Freshness::Loading => return "?".into(),
        Freshness::Unauthorized => return "⛔".into(),
        Freshness::Fresh(status) => (status, false),
        Freshness::Stale(status) => (status, true),
    };
    // `+ 0.0` turns a rounded -0.0 into 0.0 so we never print "-0".
    let remaining = status.remaining.round() + 0.0;
    let mut text = format!("{remaining:.0}/{allowance:.0}");
    if status.over_pace {
        text.push_str(" ▲");
    }
    if stale {
        text.push_str(" ⚠");
    }
    text
}

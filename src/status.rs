/// Headline numbers for the menubar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Status {
    /// Credits left this month; negative once the allowance is exceeded.
    pub remaining: f64,
    /// Usage is above the linear pace line.
    pub over_pace: bool,
    /// Usage has exceeded the whole monthly allowance.
    pub over_allowance: bool,
}

pub fn status(allowance: f64, used: f64, pace_now: f64) -> Status {
    Status {
        remaining: allowance - used,
        over_pace: used > pace_now,
        over_allowance: used > allowance,
    }
}

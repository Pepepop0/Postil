//! Ids of the inputs and actions the cards send back.

pub const SEARCH: &str = "search";
pub const LOAD_MORE: &str = "load-more";
pub const BACK: &str = "back";
pub const WEEK_PREVIOUS: &str = "week-previous";
pub const WEEK_THIS: &str = "week-this";
pub const WEEK_NEXT: &str = "week-next";
pub const TEST_CONNECTION: &str = "test-connection";
pub const TIMER_START: &str = "timer-start";
pub const TIMER_STOP: &str = "timer-stop";

pub const WL_DURATION: &str = "wl-duration";
pub const WL_COMMENT: &str = "wl-comment";
pub const WL_SUBMIT: &str = "wl-submit";
pub const WL_CANCEL: &str = "wl-cancel";
pub const WL_WEEK_PREVIOUS: &str = "wl-week-previous";
pub const WL_WEEK_NEXT: &str = "wl-week-next";
/// `wl-dur-<seconds>`: a duration chip.
pub const WL_DURATION_PREFIX: &str = "wl-dur-";
/// `wl-day-<local day number>`: a day chip.
pub const WL_DAY_PREFIX: &str = "wl-day-";

/// Item menu entries of a list row, with the seconds each quick log writes.
pub const QUICK_LOGS: [(&str, &str, u64); 3] = [
    ("log-30", "Apontar 30 min", 30 * 60),
    ("log-60", "Apontar 1 h", 3600),
    ("log-120", "Apontar 2 h", 2 * 3600),
];

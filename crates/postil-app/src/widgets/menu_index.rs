//! Highlight movement in a menu, as pure index arithmetic.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The highlighted index after `step`. `Next` and `Previous` wrap around; an empty menu stays at 0.
pub fn step(current: usize, len: usize, step: Step) -> usize {
    if len == 0 {
        return 0;
    }
    match step {
        Step::Next => (current + 1) % len,
        Step::Previous => (current + len - 1) % len,
        Step::First => 0,
        Step::Last => len - 1,
    }
}

/// The step a key name stands for, when it moves the highlight.
pub fn step_for_key(key: &str) -> Option<Step> {
    match key {
        "down" => Some(Step::Next),
        "up" => Some(Step::Previous),
        "home" => Some(Step::First),
        "end" => Some(Step::Last),
        _ => None,
    }
}

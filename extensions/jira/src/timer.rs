//! The running timer, kept in `timer.json` so it counts wall-clock time across restarts.
//! Storage has no delete, so "deleting" the file writes it empty; an empty file means no timer.

use serde::{Deserialize, Serialize};

use crate::key::IssueKey;
use crate::storage::Storage;

const FILE: &str = "timer.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    pub key: String,
    pub summary: String,
    /// Unix seconds.
    pub start: u64,
}

impl Timer {
    /// Seconds since the start; a clock that went backwards counts as zero.
    pub fn elapsed(&self, now: u64) -> u64 {
        now.saturating_sub(self.start)
    }

    /// `h:mm:ss`.
    pub fn clock(&self, now: u64) -> String {
        let secs = self.elapsed(now);
        format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
    }
}

/// The saved timer. An unreadable file is ignored and emptied.
pub fn load(storage: &dyn Storage) -> Option<Timer> {
    let bytes = storage.read(FILE).ok()??;
    if bytes.is_empty() {
        return None;
    }
    let timer = serde_json::from_slice::<Timer>(&bytes)
        .ok()
        .filter(|timer| IssueKey::parse(&timer.key).is_some());
    if timer.is_none() {
        // A failed cleanup only means the next start tries again.
        let _ = clear(storage);
    }
    timer
}

pub fn save(storage: &dyn Storage, timer: &Timer) -> Result<(), String> {
    let data = serde_json::to_vec(timer).map_err(|error| format!("timer: {error}"))?;
    storage.write(FILE, &data)
}

pub fn clear(storage: &dyn Storage) -> Result<(), String> {
    storage.write(FILE, &[])
}

/// Rounds up to a multiple of `step_minutes`; zero becomes one step.
pub fn round_up(elapsed_secs: u64, step_minutes: u64) -> u64 {
    let step = step_minutes.max(1) * 60;
    elapsed_secs.div_ceil(step).max(1) * step
}

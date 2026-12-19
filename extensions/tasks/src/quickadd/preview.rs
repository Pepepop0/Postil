//! The live line under the capture input showing what was understood.

use super::Parsed;
use crate::date::Local;
use crate::labels::date_label;
use crate::task::NO_PRIORITY;

const HINT: &str = "Dica: \"amanhã\", \"sexta 9h\", \"p1\", \"#vermelho\"";

/// `Prazo: amanhã 15:00 · P1 · #vermelho · Todo dia`, or a hint when nothing was understood.
pub fn preview(parsed: &Parsed, local: Local) -> String {
    let mut parts = Vec::new();
    match (parsed.date, parsed.time) {
        (Some(date), time) => {
            let day = date_label(date, None, local).to_lowercase();
            let time = time.map(|time| format!(" {time}")).unwrap_or_default();
            parts.push(format!("Prazo: {day}{time}"));
        }
        (None, Some(time)) => parts.push(format!("Hora: {time}")),
        (None, None) => {}
    }
    if parsed.priority < NO_PRIORITY {
        parts.push(format!("P{}", parsed.priority));
    }
    if let Some(color) = &parsed.color {
        parts.push(format!("#{color}"));
    }
    if parsed.reminders.len() > 1 {
        let times: Vec<String> = parsed.reminders.iter().map(ToString::to_string).collect();
        parts.push(format!("Lembretes: {}", times.join(", ")));
    }
    if let Some(repeat) = parsed.repeat {
        parts.push(repeat.label().to_owned());
    }
    if parts.is_empty() {
        return HINT.to_owned();
    }
    parts.join(" · ")
}

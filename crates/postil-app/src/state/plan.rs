//! Which of the active ids can be started, given the extensions found on disk.

/// An id that names a folder of the extensions directory and nothing else.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Active ids to start, in the order listed.
    pub start: Vec<String>,
    /// Active ids that are invalid or have no folder.
    pub absent: Vec<String>,
    /// Ids listed more than once; only the first occurrence is started.
    pub duplicated: Vec<String>,
}

pub fn plan(active: &[String], installed: &[String]) -> Plan {
    let mut plan = Plan::default();
    for id in active {
        if plan.start.contains(id) {
            if !plan.duplicated.contains(id) {
                plan.duplicated.push(id.clone());
            }
        } else if valid_id(id) && installed.contains(id) {
            plan.start.push(id.clone());
        } else if !plan.absent.contains(id) {
            plan.absent.push(id.clone());
        }
    }
    plan
}

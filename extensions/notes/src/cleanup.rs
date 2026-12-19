//! Automatic removal of old archived notes.

use crate::clock::Local;
use crate::names::join;
use crate::store::{ARCHIVE_DIR, Store};

const DAY_SECS: u64 = 86_400;

impl Store {
    /// Removes archived notes older than `days`, at most once per local day. `days == 0`
    /// never removes. The day is only marked when every removal worked, so a failure retries.
    pub fn clean_archive(&mut self, days: u32, local: Local) -> Result<(), String> {
        let today = local.today();
        if days == 0 || self.prefs.cleanup_day == Some(today) {
            return Ok(());
        }
        let cutoff = local.now.saturating_sub(u64::from(days) * DAY_SECS);
        let old: Vec<String> = self
            .archive
            .values()
            .filter(|rec| rec.meta.archived_at.unwrap_or(rec.modified) < cutoff)
            .map(|rec| rec.file.clone())
            .collect();
        for file in old {
            if let Err(error) = self.files.delete(&join(ARCHIVE_DIR, &file)) {
                self.persist();
                return Err(error);
            }
            self.archive.remove(&file);
        }
        self.prefs.cleanup_day = Some(today);
        self.persist();
        Ok(())
    }
}

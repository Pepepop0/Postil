//! Brings the in-memory records in line with a folder listing, reading only what changed.

use std::collections::{BTreeMap, HashSet};

use crate::files::{Entry, Files};
use crate::meta::NoteMeta;
use crate::names::{is_note_name, join};
use crate::record::Rec;

pub type Pending = BTreeMap<String, NoteMeta>;

pub struct Scanner<'a> {
    pub files: &'a dyn Files,
    pub dir: &'a str,
    /// A note that stays as it is in memory (the one open in the detail view).
    pub skip: Option<&'a str>,
}

impl Scanner<'_> {
    /// Returns one warning per file that could not be read. New records take their metadata
    /// from `pending`, or get defaults.
    pub fn run(
        &self,
        entries: &[Entry],
        recs: &mut BTreeMap<String, Rec>,
        pending: &mut Pending,
    ) -> Vec<String> {
        let notes: Vec<&Entry> = entries
            .iter()
            .filter(|entry| !entry.is_dir && is_note_name(&entry.name))
            .collect();
        let live: HashSet<&str> = notes.iter().map(|entry| entry.name.as_str()).collect();
        recs.retain(|name, _| live.contains(name.as_str()) || self.skip == Some(name));
        let mut warnings = Vec::new();
        for entry in notes {
            if let Err(error) = self.refresh_one(entry, recs, pending) {
                warnings.push(format!("{}: {error}", entry.name));
            }
        }
        warnings
    }

    fn refresh_one(
        &self,
        entry: &Entry,
        recs: &mut BTreeMap<String, Rec>,
        pending: &mut Pending,
    ) -> Result<(), String> {
        let current = recs.get(&entry.name);
        if self.skip == Some(entry.name.as_str()) && current.is_some() {
            return Ok(());
        }
        let stamp = Some((entry.modified, entry.size));
        if current.is_some_and(|rec| rec.stamp == stamp) {
            return Ok(());
        }
        let Some(bytes) = self.files.read(&join(self.dir, &entry.name))? else {
            recs.remove(&entry.name);
            return Ok(());
        };
        let body = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(rec) = recs.get_mut(&entry.name) {
            rec.set_body(body);
            rec.modified = entry.modified;
            rec.stamp = stamp;
            return Ok(());
        }
        let meta = pending.remove(&entry.name).unwrap_or_else(|| NoteMeta {
            created: entry.modified,
            ..NoteMeta::default()
        });
        let mut rec = Rec::new(entry.name.clone(), body, entry.modified, meta);
        rec.stamp = stamp;
        recs.insert(entry.name.clone(), rec);
        Ok(())
    }
}

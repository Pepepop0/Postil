//! The notes cache plus loading, refreshing and persisting the metadata.

use std::collections::BTreeMap;

use crate::files::Files;
use crate::meta::{self, Folder, Meta, Prefs, Sort};
use crate::record::Rec;
use crate::scan::{Pending, Scanner};

pub const ARCHIVE_DIR: &str = ".arquivo";

pub struct Store {
    pub(crate) files: Box<dyn Files>,
    clock: Box<dyn Fn() -> u64>,
    pub notes: BTreeMap<String, Rec>,
    pub archive: BTreeMap<String, Rec>,
    pub folders: Vec<Folder>,
    pub sort: Sort,
    pub day_grouping: bool,
    pub prefs: Prefs,
    /// Set when the last metadata write failed; cleared by the next successful one.
    pub meta_error: Option<String>,
}

impl Store {
    pub fn new(files: Box<dyn Files>, clock: Box<dyn Fn() -> u64>) -> Self {
        Self {
            files,
            clock,
            notes: BTreeMap::new(),
            archive: BTreeMap::new(),
            folders: Vec::new(),
            sort: Sort::default(),
            day_grouping: true,
            prefs: Prefs::default(),
            meta_error: None,
        }
    }

    pub fn now(&self) -> u64 {
        (self.clock)()
    }

    /// Reads metadata and folder listings from scratch. Returns notices for the user.
    pub fn load(&mut self) -> Result<Vec<String>, String> {
        let (meta, notice) = meta::load(&*self.files)?;
        self.folders = meta.folders;
        self.sort = meta.sort;
        self.day_grouping = meta.day_grouping;
        self.prefs = meta.prefs;
        self.notes.clear();
        self.archive.clear();
        self.meta_error = None;
        let mut pending = (meta.notes, meta.archived);
        let mut notices: Vec<String> = notice.into_iter().collect();
        notices.extend(self.scan(None, &mut pending)?);
        self.drop_unknown_folders();
        Ok(notices)
    }

    /// Re-lists the folders. `keep` is a note left untouched in memory. Returns warnings.
    pub fn refresh(&mut self, keep: Option<&str>) -> Result<Vec<String>, String> {
        self.scan(keep, &mut (Pending::new(), Pending::new()))
    }

    fn scan(
        &mut self,
        keep: Option<&str>,
        pending: &mut (Pending, Pending),
    ) -> Result<Vec<String>, String> {
        let root = self.files.list("")?;
        let files = &*self.files;
        let mut warnings = Scanner {
            files,
            dir: "",
            skip: keep,
        }
        .run(&root, &mut self.notes, &mut pending.0);
        if !root
            .iter()
            .any(|entry| entry.is_dir && entry.name == ARCHIVE_DIR)
        {
            self.archive.clear();
            return Ok(warnings);
        }
        let entries = files.list(ARCHIVE_DIR)?;
        let scanner = Scanner {
            files,
            dir: ARCHIVE_DIR,
            skip: None,
        };
        warnings.extend(scanner.run(&entries, &mut self.archive, &mut pending.1));
        Ok(warnings)
    }

    fn drop_unknown_folders(&mut self) {
        let known: Vec<&str> = self.folders.iter().map(|f| f.id.as_str()).collect();
        for rec in self.notes.values_mut().chain(self.archive.values_mut()) {
            if rec
                .meta
                .folder
                .as_deref()
                .is_some_and(|id| !known.contains(&id))
            {
                rec.meta.folder = None;
            }
        }
    }

    /// Writes the metadata after the `.md` change. A failure is kept in `meta_error`.
    pub fn persist(&mut self) {
        let meta = Meta {
            notes: metas(&self.notes),
            archived: metas(&self.archive),
            folders: self.folders.clone(),
            sort: self.sort,
            day_grouping: self.day_grouping,
            prefs: self.prefs.clone(),
        };
        self.meta_error = meta::save(&*self.files, &meta)
            .err()
            .map(|error| format!("Metadados não gravados: {error}"));
    }

    /// Remembers the note that is open (or none), so the next run can reopen it.
    pub fn set_last(&mut self, file: Option<&str>) {
        if self.prefs.last.as_deref() == file {
            return;
        }
        self.prefs.last = file.map(str::to_owned);
        self.persist();
    }

    pub fn cycle_sort(&mut self) {
        self.sort = self.sort.next();
        self.persist();
    }

    pub fn toggle_grouping(&mut self) {
        self.day_grouping = !self.day_grouping;
        self.persist();
    }
}

fn metas(recs: &BTreeMap<String, Rec>) -> BTreeMap<String, meta::NoteMeta> {
    recs.iter()
        .map(|(file, rec)| (file.clone(), rec.meta.clone()))
        .collect()
}

//! One cached note: the file name, its text and its metadata.

use crate::meta::NoteMeta;
use crate::names::stem;
use crate::text::{fold, preview};

#[derive(Debug, Clone)]
pub struct Rec {
    pub file: String,
    /// Folded title, the sort and search key.
    pub key: String,
    pub body: String,
    pub preview: String,
    /// Seconds since the epoch; for notes written by us, the time of the write.
    pub modified: u64,
    /// `(modified, size)` last seen on disk; `None` after our own write, so the next scan reads it.
    pub stamp: Option<(u64, u64)>,
    pub meta: NoteMeta,
}

impl Rec {
    pub fn new(file: String, body: String, modified: u64, meta: NoteMeta) -> Self {
        Self {
            key: fold(stem(&file)),
            preview: preview(&body),
            file,
            body,
            modified,
            stamp: None,
            meta,
        }
    }

    pub fn stem(&self) -> &str {
        stem(&self.file)
    }

    pub fn set_body(&mut self, body: String) {
        self.preview = preview(&body);
        self.body = body;
    }

    pub fn set_file(&mut self, file: String) {
        self.key = fold(stem(&file));
        self.file = file;
    }
}

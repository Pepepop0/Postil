//! Operations on notes. The `.md` file changes first, then the cache, then the metadata.

use std::collections::HashSet;

use crate::meta::NoteMeta;
use crate::names::{UNTITLED, file_name, join, sanitize_title, stem, unique_name};
use crate::record::Rec;
use crate::store::{ARCHIVE_DIR, Store};
use crate::text::is_blank;

const ASSET_DIR: &str = "anexos/";

/// What deleting a blank note does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyNotes {
    Remove,
    Archive,
}

/// What `delete_note` did.
#[derive(Debug)]
pub enum Deleted {
    Removed,
    /// Moved to the archive under this name.
    Archived(String),
}

impl Store {
    /// Creates an empty note named `Sem título`; returns its file name.
    pub fn create_note(&mut self, folder: Option<&str>) -> Result<String, String> {
        let taken = self.taken_in_root()?;
        let stem = unique_name(UNTITLED, &|s| taken.contains(&file_name(s)));
        let file = file_name(&stem);
        self.files.write(&file, b"")?;
        let now = self.now();
        let top = self
            .notes
            .values()
            .map(|rec| rec.meta.order)
            .min()
            .unwrap_or(0);
        let meta = NoteMeta {
            created: now,
            folder: folder.map(str::to_owned),
            order: top.saturating_sub(1),
            ..NoteMeta::default()
        };
        self.notes.insert(
            file.clone(),
            Rec::new(file.clone(), String::new(), now, meta),
        );
        self.persist();
        Ok(file)
    }

    /// Writes the text of a note (creating the record when the note vanished from the cache).
    pub fn save_text(&mut self, file: &str, text: &str) -> Result<(), String> {
        self.files.write(file, text.as_bytes())?;
        let now = self.now();
        if let Some(rec) = self.notes.get_mut(file) {
            rec.set_body(text.to_owned());
            rec.modified = now;
            rec.stamp = None;
            return Ok(());
        }
        let meta = NoteMeta {
            created: now,
            ..NoteMeta::default()
        };
        self.notes.insert(
            file.to_owned(),
            Rec::new(file.to_owned(), text.to_owned(), now, meta),
        );
        self.persist();
        Ok(())
    }

    /// Reads a note from disk into the cache and returns its text.
    pub fn reload(&mut self, file: &str) -> Result<String, String> {
        let Some(bytes) = self.files.read(file)? else {
            self.notes.remove(file);
            return Err(format!("A nota {file} não existe mais."));
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if let Some(rec) = self.notes.get_mut(file) {
            rec.set_body(text.clone());
            rec.stamp = None;
        }
        Ok(text)
    }

    /// Renames the note after `title` (sanitised, with a numeric suffix on collision).
    /// Returns the new file name.
    pub fn rename_note(&mut self, file: &str, title: &str) -> Result<String, String> {
        let taken = self.taken_in_root()?;
        let stem = unique_name(&sanitize_title(title), &|s| {
            let candidate = file_name(s);
            candidate != file && taken.contains(&candidate)
        });
        let target = file_name(&stem);
        if target == file {
            return Ok(target);
        }
        let mut rec = self
            .notes
            .remove(file)
            .ok_or_else(|| format!("Nota desconhecida: {file}"))?;
        if let Err(error) = self.files.rename(file, &target) {
            self.notes.insert(file.to_owned(), rec);
            return Err(error);
        }
        rec.set_file(target.clone());
        self.notes.insert(target.clone(), rec);
        self.persist();
        Ok(target)
    }

    pub fn set_pinned(&mut self, file: &str, pinned: bool) -> Result<(), String> {
        self.note_mut(file)?.meta.pinned = pinned;
        self.persist();
        Ok(())
    }

    pub fn set_color(&mut self, file: &str, color: Option<&str>) -> Result<(), String> {
        self.note_mut(file)?.meta.color = color.map(str::to_owned);
        self.persist();
        Ok(())
    }

    pub fn set_folder(&mut self, file: &str, folder: Option<&str>) -> Result<(), String> {
        if let Some(id) = folder {
            self.folder(id)?;
        }
        self.note_mut(file)?.meta.folder = folder.map(str::to_owned);
        self.persist();
        Ok(())
    }

    /// Deletes a blank note when `empty` says so, otherwise archives it.
    pub fn delete_note(&mut self, file: &str, empty: EmptyNotes) -> Result<Deleted, String> {
        let text = self.files.read(file)?;
        let Some(text) = text else {
            self.notes.remove(file);
            self.persist();
            return Ok(Deleted::Removed);
        };
        let removable = empty == EmptyNotes::Remove && is_blank(&String::from_utf8_lossy(&text));
        if !removable {
            return self.archive_note(file).map(Deleted::Archived);
        }
        self.files.delete(file)?;
        self.notes.remove(file);
        self.persist();
        Ok(Deleted::Removed)
    }

    /// Moves the note into the archive folder; returns its name there.
    fn archive_note(&mut self, file: &str) -> Result<String, String> {
        let taken = self.taken_in_archive()?;
        let name = file_name(&unique_name(stem(file), &|s| taken.contains(&file_name(s))));
        self.files.mkdir(ARCHIVE_DIR)?;
        self.files.rename(file, &join(ARCHIVE_DIR, &name))?;
        if let Some(mut rec) = self.notes.remove(file) {
            rec.set_file(name.clone());
            rec.meta.archived_at = Some(self.now());
            self.archive.insert(name.clone(), rec);
        }
        self.persist();
        Ok(name)
    }

    /// Moves an archived note back to the root; returns its new file name.
    pub fn restore(&mut self, file: &str) -> Result<String, String> {
        let taken = self.taken_in_root()?;
        let name = file_name(&unique_name(stem(file), &|s| taken.contains(&file_name(s))));
        self.files.rename(&join(ARCHIVE_DIR, file), &name)?;
        if let Some(mut rec) = self.archive.remove(file) {
            rec.set_file(name.clone());
            rec.meta.archived_at = None;
            if rec
                .meta
                .folder
                .as_deref()
                .is_some_and(|id| self.folder(id).is_err())
            {
                rec.meta.folder = None;
            }
            self.notes.insert(name.clone(), rec);
        }
        self.persist();
        Ok(name)
    }

    /// Names in use at the root: the real folder listing plus the cache.
    fn taken_in_root(&self) -> Result<HashSet<String>, String> {
        let mut taken: HashSet<String> = self.files.list("")?.into_iter().map(|e| e.name).collect();
        taken.extend(self.notes.keys().cloned());
        Ok(taken)
    }

    /// Names in use in the archive folder: the real listing (when it exists) plus the cache.
    fn taken_in_archive(&self) -> Result<HashSet<String>, String> {
        let root = self.files.list("")?;
        let mut taken: HashSet<String> = self.archive.keys().cloned().collect();
        if root.iter().any(|e| e.is_dir && e.name == ARCHIVE_DIR) {
            taken.extend(self.files.list(ARCHIVE_DIR)?.into_iter().map(|e| e.name));
        }
        Ok(taken)
    }

    pub fn delete_forever(&mut self, file: &str) -> Result<(), String> {
        self.files.delete(&join(ARCHIVE_DIR, file))?;
        self.archive.remove(file);
        self.persist();
        Ok(())
    }

    pub fn empty_archive(&mut self) -> Result<(), String> {
        let files: Vec<String> = self.archive.keys().cloned().collect();
        for file in files {
            if let Err(error) = self.files.delete(&join(ARCHIVE_DIR, &file)) {
                self.persist();
                return Err(error);
            }
            self.archive.remove(&file);
        }
        self.persist();
        Ok(())
    }

    /// Stores a pasted attachment under `anexos/`.
    pub fn save_asset(&self, path: &str, data: &[u8]) -> Result<(), String> {
        if !path.starts_with(ASSET_DIR) {
            return Err(format!("Anexo fora de {ASSET_DIR}: {path}"));
        }
        self.files.write(path, data)
    }

    fn note_mut(&mut self, file: &str) -> Result<&mut Rec, String> {
        self.notes
            .get_mut(file)
            .ok_or_else(|| format!("Nota desconhecida: {file}"))
    }
}

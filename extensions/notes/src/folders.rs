//! Virtual folders and manual ordering (both live only in the metadata).

use crate::meta::{Folder, Sort};
use crate::store::Store;

impl Store {
    pub fn folder(&self, id: &str) -> Result<&Folder, String> {
        self.folders
            .iter()
            .find(|folder| folder.id == id)
            .ok_or_else(|| format!("Pasta desconhecida: {id}"))
    }

    /// Adds a folder named `name`; returns its id.
    pub fn add_folder(&mut self, name: &str) -> String {
        let next = self
            .folders
            .iter()
            .filter_map(|folder| folder.id.strip_prefix('f')?.parse::<u32>().ok())
            .max()
            .map_or(1, |max| max + 1);
        let order = self
            .folders
            .iter()
            .map(|f| f.order)
            .max()
            .map_or(0, |o| o + 1);
        let id = format!("f{next}");
        self.folders.push(Folder {
            id: id.clone(),
            name: name.trim().to_owned(),
            order,
        });
        self.folders.sort_by_key(|folder| folder.order);
        self.persist();
        id
    }

    /// Adds a folder named `base`, or `base 2`, `base 3`... when the name is taken.
    pub fn add_folder_unique(&mut self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut n: u32 = 2;
        while self.folders.iter().any(|folder| folder.name == name) {
            name = format!("{base} {n}");
            n += 1;
        }
        self.add_folder(&name)
    }

    pub fn rename_folder(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.folder(id)?;
        if let Some(folder) = self.folders.iter_mut().find(|folder| folder.id == id) {
            folder.name = name.trim().to_owned();
        }
        self.persist();
        Ok(())
    }

    /// Removes the folder; its notes go back to `Sem pasta`.
    pub fn delete_folder(&mut self, id: &str) -> Result<(), String> {
        self.folder(id)?;
        self.folders.retain(|folder| folder.id != id);
        for rec in self.notes.values_mut().chain(self.archive.values_mut()) {
            if rec.meta.folder.as_deref() == Some(id) {
                rec.meta.folder = None;
            }
        }
        self.persist();
        Ok(())
    }

    /// Puts `file` right before or after `target` and switches to manual sorting. The
    /// starting sequence is the order currently shown, so nothing else moves.
    pub fn reorder(&mut self, file: &str, target: &str, after: bool) -> Result<(), String> {
        let mut sequence: Vec<String> = self
            .sorted(self.sort)
            .into_iter()
            .map(|rec| rec.file.clone())
            .collect();
        if !sequence.iter().any(|name| name == target) || !sequence.iter().any(|n| n == file) {
            return Err("Nota desconhecida para reordenar".to_owned());
        }
        sequence.retain(|name| name != file);
        let at = sequence.iter().position(|name| name == target).unwrap_or(0);
        sequence.insert(if after { at + 1 } else { at }, file.to_owned());
        for (index, name) in sequence.iter().enumerate() {
            if let Some(rec) = self.notes.get_mut(name) {
                rec.meta.order = i64::try_from(index).unwrap_or(i64::MAX);
            }
        }
        self.sort = Sort::Manual;
        self.persist();
        Ok(())
    }
}

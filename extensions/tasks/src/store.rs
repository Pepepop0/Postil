//! The task list and its file, `tasks.json`, in the extension's storage.

use serde::{Deserialize, Serialize};

use crate::ports::Storage;
use crate::task::Task;

const FILE: &str = "tasks.json";
const CORRUPT_COPY: &str = "tasks.corrupt.json";
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct TaskFile {
    version: u32,
    tasks: Vec<Task>,
}

#[derive(Debug, Default)]
pub struct Store {
    pub tasks: Vec<Task>,
    next_seq: u32,
}

impl Store {
    /// Loads the list. A missing file is an empty list; an unreadable one is an empty list
    /// too, kept aside as `tasks.corrupt.json`, with a warning.
    pub fn load(storage: &dyn Storage) -> Result<(Self, Option<String>), String> {
        let Some(bytes) = storage.read(FILE)? else {
            return Ok((Self::default(), None));
        };
        match serde_json::from_slice::<TaskFile>(&bytes) {
            Ok(file) => Ok((
                Self {
                    tasks: file.tasks,
                    next_seq: 0,
                },
                None,
            )),
            Err(error) => {
                storage.write(CORRUPT_COPY, &bytes)?;
                let warning =
                    format!("{FILE} ilegível ({error}); lista vazia, cópia em {CORRUPT_COPY}");
                Ok((Self::default(), Some(warning)))
            }
        }
    }

    pub fn save(&self, storage: &dyn Storage) -> Result<(), String> {
        let file = TaskFile {
            version: FORMAT_VERSION,
            tasks: self.tasks.clone(),
        };
        let bytes = serde_json::to_vec(&file).map_err(|error| error.to_string())?;
        storage.write(FILE, &bytes)
    }

    pub fn get(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|task| task.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|task| task.id == id)
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.tasks.iter().position(|task| task.id == id)
    }

    /// An id unused in the list: the creation time in hex plus a counter.
    pub fn new_id(&mut self, now: u64) -> String {
        loop {
            let id = format!("{now:x}{:03x}", self.next_seq);
            self.next_seq += 1;
            if self.get(&id).is_none() {
                return id;
            }
        }
    }

    /// Puts `task` back at `index` (clamped) or replaces the task with the same id.
    pub fn restore(&mut self, task: Task, index: usize) {
        match self.position(&task.id) {
            Some(at) => self.tasks[at] = task,
            None => self.tasks.insert(index.min(self.tasks.len()), task),
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<(Task, usize)> {
        let index = self.position(id)?;
        Some((self.tasks.remove(index), index))
    }
}

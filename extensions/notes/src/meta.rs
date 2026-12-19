//! `.postil-notes.json`: the metadata that does not live inside the `.md` files.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::files::Files;
use crate::names::unique_name;

pub const META_FILE: &str = ".postil-notes.json";
const BACKUP_FILE: &str = ".postil-notes.json.bak";

pub const PALETTE: [&str; 8] = [
    "vermelho", "laranja", "amarelo", "verde", "azul", "roxo", "rosa", "cinza",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Recentes,
    Nome,
    Criacao,
    Manual,
}

impl Sort {
    pub fn next(self) -> Self {
        match self {
            Self::Recentes => Self::Nome,
            Self::Nome => Self::Criacao,
            Self::Criacao => Self::Manual,
            Self::Manual => Self::Recentes,
        }
    }

    /// Date-ordered sorts, the only ones the day grouping applies to.
    pub fn is_chronological(self) -> bool {
        matches!(self, Self::Recentes | Self::Criacao)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Recentes => "recentes",
            Self::Nome => "nome",
            Self::Criacao => "criação",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteMeta {
    pub color: Option<String>,
    pub pinned: bool,
    pub folder: Option<String>,
    pub order: i64,
    pub created: u64,
    /// When the note went to the archive; `None` for notes archived before this was recorded.
    pub archived_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub order: i64,
}

/// Small remembered state of the extension itself.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// The note that was open when the extension last ran.
    pub last: Option<String>,
    /// The local day number of the last archive cleanup.
    pub cleanup_day: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub notes: BTreeMap<String, NoteMeta>,
    pub archived: BTreeMap<String, NoteMeta>,
    pub folders: Vec<Folder>,
    pub sort: Sort,
    pub day_grouping: bool,
    pub prefs: Prefs,
}

impl Default for Meta {
    fn default() -> Self {
        Self {
            notes: BTreeMap::new(),
            archived: BTreeMap::new(),
            folders: Vec::new(),
            sort: Sort::default(),
            day_grouping: true,
            prefs: Prefs::default(),
        }
    }
}

/// Reads the metadata. Unreadable JSON is moved aside and defaults are used; the second value
/// is the notice to show the user in that case.
pub fn load(files: &dyn Files) -> Result<(Meta, Option<String>), String> {
    let Some(bytes) = files.read(META_FILE)? else {
        return Ok((Meta::default(), None));
    };
    let error = match serde_json::from_slice(&bytes) {
        Ok(meta) => return Ok((meta, None)),
        Err(error) => error,
    };
    let backup = back_up(files)?;
    let notice = format!(
        "Os metadados estavam ilegíveis ({error}); a cópia ficou em {backup} e as notas voltam aos padrões."
    );
    Ok((Meta::default(), Some(notice)))
}

fn back_up(files: &dyn Files) -> Result<String, String> {
    let names: Vec<String> = files.list("")?.into_iter().map(|e| e.name).collect();
    let backup = unique_name(BACKUP_FILE, &|candidate| {
        names.iter().any(|name| name == candidate)
    });
    files
        .rename(META_FILE, &backup)
        .map_err(|e| format!("cannot back up the unreadable metadata: {e}"))?;
    Ok(backup)
}

pub fn save(files: &dyn Files, meta: &Meta) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(meta).map_err(|e| e.to_string())?;
    files.write(META_FILE, &bytes)
}

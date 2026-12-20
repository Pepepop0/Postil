//! Reading `config.toml` and deriving the runtime policies that depend on it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::bindings::Field;
use crate::files::FileRoot;
use crate::manifest::Manifest;
use crate::policy::HttpPolicy;

/// The files root as resolved from the config; an unusable root is kept as an error.
pub(crate) type FilesRoot = Option<Result<Arc<FileRoot>, String>>;

/// What the config decides at run time: the allowed hosts and the files root.
pub(crate) struct Resolved {
    pub policy: Arc<HttpPolicy>,
    pub files: FilesRoot,
}

pub(crate) fn resolve(manifest: &Manifest, config: &[Field]) -> Resolved {
    let pairs: Vec<(String, String)> = config
        .iter()
        .map(|f| (f.name.clone(), f.value.clone()))
        .collect();
    Resolved {
        policy: Arc::new(HttpPolicy::resolve(&manifest.http, &pairs)),
        files: resolve_files_root(manifest, config).map(|root| root.map(Arc::new)),
    }
}

/// Resolves the `[files]` root: the config value, with a leading `~/` expanded.
/// A missing or unusable root is kept as an error so each call can report it.
fn resolve_files_root(manifest: &Manifest, config: &[Field]) -> Option<Result<FileRoot, String>> {
    let rule = manifest.files.as_ref()?;
    let value = config
        .iter()
        .find(|f| f.name == rule.root_config)
        .map(|f| f.value.as_str());
    let Some(value) = value else {
        return Some(Err(format!("config key '{}' is missing", rule.root_config)));
    };
    let path = match value.strip_prefix("~/") {
        Some(rest) => match dirs::home_dir() {
            Some(home) => home.join(rest),
            None => return Some(Err("cannot determine the home folder".to_owned())),
        },
        None => PathBuf::from(value),
    };
    if !path.is_absolute() {
        return Some(Err(format!(
            "'{}' must be an absolute path",
            rule.root_config
        )));
    }
    Some(FileRoot::new(&path))
}

pub(crate) fn read_config(dir: &Path) -> Result<Vec<Field>, String> {
    let path = dir.join("config.toml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read config.toml: {e}")),
    };
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("invalid config.toml: {e}"))?;
    let field = |(name, value): (String, toml::Value)| Field {
        name,
        value: match value {
            toml::Value::String(text) => text,
            other => other.to_string(),
        },
    };
    Ok(table.into_iter().map(field).collect())
}

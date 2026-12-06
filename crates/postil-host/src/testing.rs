//! Helpers for integration tests that need real compiled extensions. Enabled by the `testing` feature.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock, PoisonError};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Compiles `package` to `wasm32-wasip2` once per process and returns the `.wasm` path.
pub fn build_extension(package: &str) -> PathBuf {
    static BUILT: OnceLock<Mutex<HashMap<String, PathBuf>>> = OnceLock::new();
    let mut built = BUILT
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(path) = built.get(package) {
        return path.clone();
    }
    let root = workspace_root();
    let target_dir = root.join("target/wasm");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let status = Command::new(cargo)
        .current_dir(&root)
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-wasip2",
            "-p",
            package,
        ])
        .arg("--target-dir")
        .arg(&target_dir)
        .status()
        .expect("cannot run cargo");
    assert!(status.success(), "building extension {package} failed");
    let path = target_dir
        .join("wasm32-wasip2/release")
        .join(format!("{}.wasm", package.replace('-', "_")));
    built.insert(package.to_owned(), path.clone());
    path
}

/// Installs `package` as `<root>/<package>/` with its manifest, wasm and the given config.
pub fn install_extension(root: &Path, package: &str, config: &str) -> PathBuf {
    install_extension_as(root, package, package, config)
}

/// Like [`install_extension`] but under another id, to run several copies side by side.
pub fn install_extension_as(root: &Path, package: &str, id: &str, config: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    let manifest = workspace_root()
        .join("extensions")
        .join(package)
        .join("manifest.toml");
    let text = fs::read_to_string(manifest)
        .unwrap()
        .replace(&format!("id = \"{package}\""), &format!("id = \"{id}\""));
    fs::write(dir.join("manifest.toml"), text).unwrap();
    fs::copy(build_extension(package), dir.join(format!("{id}.wasm"))).unwrap();
    fs::write(dir.join("config.toml"), config).unwrap();
    dir
}

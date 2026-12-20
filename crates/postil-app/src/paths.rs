//! Where extensions, their data and the app configuration live.

use std::path::{Path, PathBuf};

const HOME_VAR: &str = "POSTIL_HOME";
const APP_DIR: &str = "postil";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub extensions: PathBuf,
    pub data: PathBuf,
    pub config: PathBuf,
}

impl Paths {
    /// `POSTIL_HOME` when set, otherwise the XDG data and config directories.
    pub fn resolve() -> Result<Paths, String> {
        match std::env::var_os(HOME_VAR).filter(|v| !v.is_empty()) {
            Some(home) => Ok(Self::under_home(Path::new(&home))),
            None => Self::from_xdg(),
        }
    }

    pub fn under_home(home: &Path) -> Paths {
        Paths {
            extensions: home.join("extensions"),
            data: home.join("data"),
            config: home.join("config"),
        }
    }

    fn from_xdg() -> Result<Paths, String> {
        let data = dirs::data_dir().ok_or("cannot determine the user data directory")?;
        let config = dirs::config_dir().ok_or("cannot determine the user config directory")?;
        let data = data.join(APP_DIR);
        Ok(Paths {
            extensions: data.join("extensions"),
            data: data.join("data"),
            config: config.join(APP_DIR),
        })
    }

    pub fn layout_file(&self) -> PathBuf {
        self.config.join("layout.toml")
    }

    /// The ids of the active extensions.
    pub fn extensions_file(&self) -> PathBuf {
        self.config.join("extensions.toml")
    }

    /// The app preferences.
    pub fn app_file(&self) -> PathBuf {
        self.config.join("app.toml")
    }
}

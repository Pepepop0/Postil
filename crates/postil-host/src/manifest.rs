//! `manifest.toml` parsing and validation.

use serde::Deserialize;

pub const SDK_VERSION: u32 = 4;
pub const MIN_REFRESH_SECS: u64 = 30;
pub const DEFAULT_ICON: &str = "puzzle";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Http,
    Storage,
    OpenUrl,
    Files,
    Notify,
}

/// How the host authenticates requests to an allowed host.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum AuthScheme {
    Basic,
    Bearer,
    Header(String),
}

impl TryFrom<String> for AuthScheme {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        match value.as_str() {
            "basic" => Ok(Self::Basic),
            "bearer" => Ok(Self::Bearer),
            _ => match value.strip_prefix("header:") {
                Some(name) if !name.is_empty() => Ok(Self::Header(name.to_owned())),
                _ => Err(format!("unknown auth scheme '{value}'")),
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HttpRule {
    pub host: Option<String>,
    pub host_config: Option<String>,
    pub auth: Option<AuthScheme>,
    pub secret: Option<String>,
    /// With `auth = "basic"`: config key holding the user name; the secret is then only the
    /// password. Without it the secret holds `user:password`.
    pub user_config: Option<String>,
    /// Paths `http-post` may reach on this host; `*` matches one segment. Empty: no writes.
    #[serde(default)]
    pub write_paths: Vec<String>,
}

/// Points the `files` capability at a root folder given by a key of the user's config.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilesRule {
    pub root_config: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub title: String,
    pub description: String,
    pub version: String,
    /// Name in the built-in icon set; the host only stores it.
    #[serde(default = "default_icon")]
    pub icon: String,
    pub sdk: u32,
    pub refresh_secs: Option<u64>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub http: Vec<HttpRule>,
    pub files: Option<FilesRule>,
}

fn default_icon() -> String {
    DEFAULT_ICON.to_owned()
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        check_sdk(text)?;
        let manifest: Self = toml::from_str(text).map_err(|e| format!("invalid manifest: {e}"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn has(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    fn validate(&self) -> Result<(), String> {
        if self.description.trim().is_empty() {
            return Err("description must not be empty".to_owned());
        }
        if self.version.trim().is_empty() {
            return Err("version must not be empty".to_owned());
        }
        let valid_id = !self.id.is_empty()
            && self
                .id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !valid_id {
            return Err(format!("invalid id '{}'", self.id));
        }
        if self
            .refresh_secs
            .is_some_and(|secs| secs < MIN_REFRESH_SECS)
        {
            return Err(format!("refresh_secs must be at least {MIN_REFRESH_SECS}"));
        }
        if !self.http.is_empty() && !self.has(Capability::Http) {
            return Err("[[http]] rules require the 'http' capability".to_owned());
        }
        if self.files.is_some() != self.has(Capability::Files) {
            return Err("the 'files' capability and the [files] table go together".to_owned());
        }
        self.http.iter().try_for_each(HttpRule::validate)
    }
}

/// Rejects another sdk before the rest is parsed: an old manifest lacks the new fields and
/// would otherwise fail with an unrelated message.
fn check_sdk(text: &str) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Probe {
        sdk: u32,
    }
    let probe: Probe = toml::from_str(text).map_err(|e| format!("invalid manifest: {e}"))?;
    if probe.sdk != SDK_VERSION {
        return Err(format!(
            "unsupported sdk {} (host speaks {SDK_VERSION})",
            probe.sdk
        ));
    }
    Ok(())
}

impl HttpRule {
    fn validate(&self) -> Result<(), String> {
        if self.user_config.is_some() && self.auth != Some(AuthScheme::Basic) {
            return Err("user_config only goes with auth = \"basic\"".to_owned());
        }
        if self.host.is_some() == self.host_config.is_some() {
            return Err("an [[http]] rule needs exactly one of host or host_config".to_owned());
        }
        if self.auth.is_some() != self.secret.is_some() {
            return Err("an [[http]] rule needs auth and secret together".to_owned());
        }
        for path in &self.write_paths {
            if !path.starts_with('/') || path.contains(['?', '#']) {
                return Err(format!("invalid write_paths entry '{path}'"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const META: &str = "description = \"d\"\nversion = \"1.0.0\"\n";

    fn manifest(body: &str) -> String {
        format!("id = \"a\"\ntitle = \"A\"\n{META}sdk = 4\n{body}")
    }

    #[test]
    fn parses_header_auth() {
        let text = manifest(
            "capabilities = [\"http\"]\n[[http]]\nhost = \"example.com\"\n\
             auth = \"header:PRIVATE-TOKEN\"\nsecret = \"token\"\n",
        );
        let manifest = Manifest::parse(&text).unwrap();
        assert_eq!(
            manifest.http[0].auth,
            Some(AuthScheme::Header("PRIVATE-TOKEN".into()))
        );
    }

    #[test]
    fn rejects_old_sdks_with_a_clear_message() {
        let error = Manifest::parse("id=\"a\"\ntitle=\"A\"\nsdk=2\n").unwrap_err();
        assert!(
            error.contains("unsupported sdk 2 (host speaks 4)"),
            "{error}"
        );
    }

    #[test]
    fn accepts_sdk_4_with_metadata() {
        let parsed = Manifest::parse(&manifest("")).unwrap();
        assert_eq!(
            (parsed.description.as_str(), parsed.version.as_str()),
            ("d", "1.0.0")
        );
        assert_eq!(parsed.icon, DEFAULT_ICON);
        let with_icon = Manifest::parse(&manifest("icon = \"clock\"\n")).unwrap();
        assert_eq!(with_icon.icon, "clock");
    }

    #[test]
    fn requires_non_empty_description_and_version() {
        let no_version = "id=\"a\"\ntitle=\"A\"\ndescription=\"d\"\nsdk=4\n";
        assert!(Manifest::parse(no_version).is_err());
        for (d, v) in [("", "1"), ("d", " ")] {
            let text =
                format!("id=\"a\"\ntitle=\"A\"\ndescription=\"{d}\"\nversion=\"{v}\"\nsdk=4\n");
            assert!(Manifest::parse(&text).is_err(), "{d:?} {v:?}");
        }
    }

    #[test]
    fn accepts_notify_and_write_paths() {
        let text = manifest(
            "capabilities=[\"http\",\"notify\"]\n[[http]]\nhost=\"x.com\"\n\
             write_paths=[\"/a/*/b\"]\n",
        );
        let manifest = Manifest::parse(&text).unwrap();
        assert!(manifest.has(Capability::Notify));
        assert_eq!(manifest.http[0].write_paths, ["/a/*/b"]);
    }

    #[test]
    fn rejects_bad_write_paths() {
        for bad in ["a/b", "/a?x=1", "/a#frag"] {
            let text = manifest(&format!(
                "capabilities=[\"http\"]\n[[http]]\nhost=\"x.com\"\nwrite_paths=[\"{bad}\"]\n"
            ));
            assert!(Manifest::parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_rule_without_capability_and_low_refresh() {
        assert!(Manifest::parse(&manifest("[[http]]\nhost = \"x.com\"\n")).is_err());
        assert!(Manifest::parse(&manifest("refresh_secs=5")).is_err());
    }

    #[test]
    fn user_config_only_goes_with_basic() {
        let rule = |auth: &str| {
            manifest(&format!(
                "capabilities=[\"http\"]\n[[http]]\nhost=\"x.com\"\nauth=\"{auth}\"\n\
                 secret=\"t\"\nuser_config=\"email\"\n"
            ))
        };
        let parsed = Manifest::parse(&rule("basic")).unwrap();
        assert_eq!(parsed.http[0].user_config.as_deref(), Some("email"));
        assert!(Manifest::parse(&rule("bearer")).is_err());
    }
}

//! `manifest.toml` parsing and validation.

use serde::Deserialize;

pub const SDK_VERSION: u32 = 3;
pub const MIN_REFRESH_SECS: u64 = 30;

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
    pub sdk: u32,
    pub refresh_secs: Option<u64>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
    #[serde(default)]
    pub http: Vec<HttpRule>,
    pub files: Option<FilesRule>,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Self, String> {
        let manifest: Self = toml::from_str(text).map_err(|e| format!("invalid manifest: {e}"))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn has(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    fn validate(&self) -> Result<(), String> {
        if self.sdk != SDK_VERSION {
            return Err(format!(
                "unsupported sdk {} (host speaks {SDK_VERSION})",
                self.sdk
            ));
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

impl HttpRule {
    fn validate(&self) -> Result<(), String> {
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

    #[test]
    fn parses_header_auth() {
        let text = r#"
            id = "a"
            title = "A"
            sdk = 3
            capabilities = ["http"]
            [[http]]
            host = "example.com"
            auth = "header:PRIVATE-TOKEN"
            secret = "token"
        "#;
        let manifest = Manifest::parse(text).unwrap();
        assert_eq!(
            manifest.http[0].auth,
            Some(AuthScheme::Header("PRIVATE-TOKEN".into()))
        );
    }

    #[test]
    fn rejects_sdk_2() {
        let error = Manifest::parse("id=\"a\"\ntitle=\"A\"\nsdk=2\n").unwrap_err();
        assert!(error.contains("unsupported sdk 2"), "{error}");
    }

    #[test]
    fn accepts_sdk_3_with_notify_and_write_paths() {
        let text = "id=\"a\"\ntitle=\"A\"\nsdk=3\ncapabilities=[\"http\",\"notify\"]\n\
                    [[http]]\nhost=\"x.com\"\nwrite_paths=[\"/a/*/b\"]\n";
        let manifest = Manifest::parse(text).unwrap();
        assert!(manifest.has(Capability::Notify));
        assert_eq!(manifest.http[0].write_paths, ["/a/*/b"]);
    }

    #[test]
    fn rejects_bad_write_paths() {
        for bad in ["a/b", "/a?x=1", "/a#frag"] {
            let text = format!(
                "id=\"a\"\ntitle=\"A\"\nsdk=3\ncapabilities=[\"http\"]\n\
                 [[http]]\nhost=\"x.com\"\nwrite_paths=[\"{bad}\"]\n"
            );
            assert!(Manifest::parse(&text).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_rule_without_capability_and_low_refresh() {
        let rule = "[[http]]\nhost = \"x.com\"\n";
        assert!(Manifest::parse(&format!("id=\"a\"\ntitle=\"A\"\nsdk=3\n{rule}")).is_err());
        assert!(Manifest::parse("id=\"a\"\ntitle=\"A\"\nsdk=3\nrefresh_secs=5").is_err());
    }
}

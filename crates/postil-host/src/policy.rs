//! Outbound HTTP policy: https only, exact host and port allowlist, host-side authentication.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use url::Url;

use crate::manifest::{AuthScheme, HttpRule};

const HTTPS_PORT: u16 = 443;
const ALLOWED_GUEST_HEADERS: [&str; 5] = [
    "accept",
    "accept-language",
    "content-type",
    "if-none-match",
    "user-agent",
];

#[derive(Debug, Clone)]
pub struct ResolvedRule {
    host: String,
    port: u16,
    write_paths: Vec<String>,
    pub auth: Option<AuthScheme>,
    pub secret: Option<String>,
    user_config: Option<String>,
    user: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct HttpPolicy {
    rules: Vec<ResolvedRule>,
}

impl HttpPolicy {
    /// Resolves `host_config` rules against the user's config. A rule whose config key is
    /// missing or is not an https URL never matches.
    pub fn resolve(rules: &[HttpRule], config: &[(String, String)]) -> Self {
        let resolved = rules
            .iter()
            .filter_map(|rule| resolve_rule(rule, config))
            .collect();
        Self { rules: resolved }
    }

    pub fn authorize(&self, raw_url: &str) -> Result<(Url, &ResolvedRule), String> {
        let url = Url::parse(raw_url).map_err(|e| format!("invalid url: {e}"))?;
        if url.scheme() != "https" {
            return Err("only https urls are allowed".to_owned());
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("credentials in urls are not allowed".to_owned());
        }
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default().unwrap_or(HTTPS_PORT);
        let rule = self
            .rules
            .iter()
            .find(|rule| rule.host.eq_ignore_ascii_case(host) && rule.port == port)
            .ok_or_else(|| format!("host '{host}' is not allowed by the manifest"))?;
        Ok((url, rule))
    }

    /// Like [`authorize`](Self::authorize), and the path must match one of `write_paths`.
    pub fn authorize_write(&self, raw_url: &str) -> Result<(Url, &ResolvedRule), String> {
        let (url, rule) = self.authorize(raw_url)?;
        if url.query().is_some() || url.fragment().is_some() {
            return Err("write urls cannot carry a query or fragment".to_owned());
        }
        if !rule
            .write_paths
            .iter()
            .any(|pattern| path_matches(pattern, url.path()))
        {
            return Err(format!("writes to '{}' are not allowed", url.path()));
        }
        Ok((url, rule))
    }
}

/// `*` matches exactly one non-empty path segment; everything else is literal.
fn path_matches(pattern: &str, path: &str) -> bool {
    let mut pattern = pattern.split('/');
    let mut path = path.split('/');
    loop {
        match (pattern.next(), path.next()) {
            (None, None) => return true,
            (Some("*"), Some(segment)) if !segment.is_empty() => {}
            (Some(expected), Some(segment)) if expected == segment => {}
            _ => return false,
        }
    }
}

fn resolve_rule(rule: &HttpRule, config: &[(String, String)]) -> Option<ResolvedRule> {
    let (host, port) = match (&rule.host, &rule.host_config) {
        (Some(host), _) => (host.clone(), HTTPS_PORT),
        (None, Some(key)) => {
            let value = config
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, v)| v)?;
            let url = Url::parse(value)
                .ok()
                .filter(|url| url.scheme() == "https")?;
            (url.host_str()?.to_owned(), url.port_or_known_default()?)
        }
        (None, None) => return None,
    };
    Some(ResolvedRule {
        host,
        port,
        write_paths: rule.write_paths.clone(),
        auth: rule.auth.clone(),
        secret: rule.secret.clone(),
        user_config: rule.user_config.clone(),
        user: rule.user_config.as_ref().and_then(|key| {
            config
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.clone())
        }),
    })
}

impl ResolvedRule {
    /// Guests may only send benign content-negotiation headers; routing and framing
    /// headers (Host, Content-Length, ...) and credentials stay under host control.
    pub fn check_guest_header(&self, name: &str) -> Result<(), String> {
        if ALLOWED_GUEST_HEADERS
            .iter()
            .any(|allowed| name.eq_ignore_ascii_case(allowed))
        {
            return Ok(());
        }
        Err(format!("header '{name}' is not allowed"))
    }

    /// Builds the authentication header for a secret value. A basic rule with `user_config`
    /// takes the user from the config and fails while that key is missing.
    pub fn auth_header(&self, secret_value: &str) -> Result<Option<(String, String)>, String> {
        let Some(auth) = self.auth.as_ref() else {
            return Ok(None);
        };
        let header = match auth {
            AuthScheme::Basic => {
                let credentials = match (&self.user_config, &self.user) {
                    (Some(_), Some(user)) => format!("{user}:{secret_value}"),
                    (Some(key), None) => return Err(format!("config key '{key}' is missing")),
                    (None, _) => secret_value.to_owned(),
                };
                (
                    "Authorization".into(),
                    format!("Basic {}", STANDARD.encode(credentials)),
                )
            }
            AuthScheme::Bearer => ("Authorization".into(), format!("Bearer {secret_value}")),
            AuthScheme::Header(name) => (name.clone(), secret_value.to_owned()),
        };
        Ok(Some(header))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> HttpPolicy {
        let rules = [HttpRule {
            host: None,
            host_config: Some("base_url".into()),
            auth: Some(AuthScheme::Bearer),
            secret: Some("token".into()),
            user_config: None,
            write_paths: vec!["/api/*/issue/*/worklog".into()],
        }];
        HttpPolicy::resolve(
            &rules,
            &[("base_url".into(), "https://git.example.com:8443/x".into())],
        )
    }

    #[test]
    fn matches_exact_host_and_port_only() {
        let policy = policy();
        assert!(policy.authorize("https://git.example.com:8443/api").is_ok());
        assert!(policy.authorize("https://git.example.com/api").is_err());
        assert!(
            policy
                .authorize("https://evil.git.example.com:8443/")
                .is_err()
        );
        assert!(policy.authorize("http://git.example.com:8443/").is_err());
        assert!(
            policy
                .authorize("https://user:pw@git.example.com:8443/")
                .is_err()
        );
    }

    #[test]
    fn guest_headers_are_allowlisted() {
        let policy = policy();
        let (_, rule) = policy.authorize("https://git.example.com:8443/").unwrap();
        for ok in ["Accept", "accept-language", "User-Agent"] {
            assert!(rule.check_guest_header(ok).is_ok(), "{ok}");
        }
        let bad = [
            "Host",
            "Authorization",
            "Cookie",
            "Content-Length",
            "Transfer-Encoding",
            "X-HTTP-Method-Override",
        ];
        for name in bad {
            assert!(rule.check_guest_header(name).is_err(), "{name}");
        }
    }

    #[test]
    fn write_paths_match_whole_segments_only() {
        let policy = policy();
        let ok = "https://git.example.com:8443/api/3/issue/ABC-1/worklog";
        assert!(policy.authorize_write(ok).is_ok());
        for bad in [
            "https://git.example.com:8443/api/3/issue/ABC-1/worklog/extra",
            "https://git.example.com:8443/api/3/issue/ABC-1",
            "https://git.example.com:8443/api/3/issue//worklog",
            "https://git.example.com:8443/api/3/issue/ABC-1/worklog?x=1",
            "https://git.example.com:8443/api/3/issue/ABC-1/worklogs",
            "https://git.example.com:8443/x/api/3/issue/ABC-1/worklog",
        ] {
            assert!(policy.authorize_write(bad).is_err(), "{bad}");
        }
    }

    fn basic_rule(user_config: Option<&str>) -> HttpRule {
        HttpRule {
            host: Some("a.com".into()),
            host_config: None,
            auth: Some(AuthScheme::Basic),
            secret: Some("t".into()),
            user_config: user_config.map(str::to_owned),
            write_paths: Vec::new(),
        }
    }

    #[test]
    fn basic_auth_encodes_secret() {
        let policy = HttpPolicy::resolve(&[basic_rule(None)], &[]);
        let (_, rule) = policy.authorize("https://a.com/").unwrap();
        assert_eq!(
            rule.auth_header("me@x.com:tok").unwrap().unwrap().1,
            "Basic bWVAeC5jb206dG9r"
        );
    }

    #[test]
    fn basic_auth_joins_configured_user_and_secret() {
        let config = [("email".to_owned(), "me@x.com".to_owned())];
        let policy = HttpPolicy::resolve(&[basic_rule(Some("email"))], &config);
        let (_, rule) = policy.authorize("https://a.com/").unwrap();
        assert_eq!(
            rule.auth_header("tok").unwrap().unwrap().1,
            "Basic bWVAeC5jb206dG9r"
        );

        let policy = HttpPolicy::resolve(&[basic_rule(Some("email"))], &[]);
        let (_, rule) = policy.authorize("https://a.com/").unwrap();
        assert!(rule.auth_header("tok").unwrap_err().contains("email"));
    }
}

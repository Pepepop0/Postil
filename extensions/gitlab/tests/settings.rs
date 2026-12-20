//! The settings page and its connection test.

const USER: &[u8] = include_bytes!("fixtures/user.json");

mod gitlab {
    use super::USER;
    use ::gitlab::settings::{Config, connection_notice, spec};
    use postil_sdk::{Field, SettingKind, StatusState};

    fn fields(url: &str) -> Vec<Field> {
        vec![Field {
            name: "base_url".to_owned(),
            value: url.to_owned(),
        }]
    }

    #[test]
    fn settings_schema_has_url_and_token() {
        let spec = spec(&Config::default());
        let status = spec.status.expect("status");
        assert!(matches!(status.state, StatusState::NeedsConfig));
        assert_eq!(spec.sections[0].label, "Conta");
        let kinds: Vec<_> = spec.sections[0]
            .settings
            .iter()
            .map(|s| (s.key.as_str(), &s.kind))
            .collect();
        assert!(matches!(
            kinds[0],
            ("base_url", SettingKind::Text(p)) if p == "https://gitlab.com"
        ));
        assert!(matches!(kinds[1], ("token", SettingKind::Secret)));
        let SettingKind::Action(action) = kinds[2].1 else {
            panic!("expected action");
        };
        assert_eq!(action.id, "test-connection");
        assert_eq!(action.label, "Testar conexao");
    }

    #[test]
    fn test_connection_notice() {
        assert_eq!(
            connection_notice(Ok(USER.to_vec())),
            "Conectado como Demo User"
        );
        let rejected = connection_notice(Err("user: 401: token rejected".to_owned()));
        assert_eq!(rejected, "user: 401: token rejected");
        assert!(connection_notice(Ok(b"nope".to_vec())).starts_with("user: "));
    }

    #[test]
    fn settings_changed_applies_without_restart() {
        let before = Config::from_fields(&fields("  "));
        assert!(matches!(
            spec(&before).status.expect("status").state,
            StatusState::NeedsConfig
        ));
        let after = Config::from_fields(&fields(" https://gitlab.example.com "));
        assert_eq!(
            after.base_url.as_deref(),
            Some("https://gitlab.example.com")
        );
        assert!(matches!(
            spec(&after).status.expect("status").state,
            StatusState::Ready
        ));
    }
}

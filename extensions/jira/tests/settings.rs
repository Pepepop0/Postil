mod common;

mod jira {
    use super::common::{BASE, Harness, field, items, notice};
    use postil_sdk::{Component, Event, SettingKind, StatusState};

    fn config(pairs: &[(&str, &str)]) -> Vec<postil_sdk::Field> {
        let mut fields = vec![field("base_url", BASE)];
        fields.extend(pairs.iter().map(|(name, value)| field(name, value)));
        fields
    }

    fn setting_kind(h: &Harness, section: &str, key: &str) -> (SettingKind, Option<String>) {
        let spec = h.app.settings_spec();
        let section = spec.sections.iter().find(|s| s.label == section).unwrap();
        let setting = section.settings.iter().find(|s| s.key == key).unwrap();
        (setting.kind.clone(), setting.default_value.clone())
    }

    #[test]
    fn settings_schema_has_secret_test_connection_and_round_minutes() {
        let mut h = Harness::new();
        h.init();
        let spec = h.app.settings_spec();
        let labels: Vec<&str> = spec.sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Conta", "Horas", "Filtros"]);
        assert_eq!(spec.status.unwrap().state, StatusState::NeedsConfig);

        assert!(matches!(
            setting_kind(&h, "Conta", "token").0,
            SettingKind::Secret
        ));
        let (kind, _) = setting_kind(&h, "Conta", "test-connection");
        let SettingKind::Action(action) = kind else {
            panic!("expected an action")
        };
        assert_eq!(action.id, "test-connection");
        let (kind, default) = setting_kind(&h, "Horas", "round_minutes");
        let SettingKind::Segmented(options) = kind else {
            panic!("expected a segmented control")
        };
        let values: Vec<&str> = options.iter().map(|o| o.value.as_str()).collect();
        assert_eq!(values, ["1", "5", "15", "30"]);
        assert_eq!(default.as_deref(), Some("5"));
        assert!(matches!(
            setting_kind(&h, "Horas", "timer").0,
            SettingKind::Toggle
        ));
        let (kind, _) = setting_kind(&h, "Filtros", "default_filter");
        let SettingKind::Select(filters) = kind else {
            panic!("expected a select")
        };
        assert_eq!(filters.len(), 9);

        h.init_with(&[("email", "me@example.net")]);
        assert_eq!(
            h.app.settings_spec().status.unwrap().state,
            StatusState::Ready
        );
    }

    #[test]
    fn settings_action_test_connection_notice() {
        let mut h = Harness::new();
        h.init();
        let card = h.send(Event::SettingsAction("test-connection".to_owned()));
        assert_eq!(notice(&card).as_deref(), Some("Conectado como Demo Me"));

        h.route("/myself", 401, "{}");
        let card = h.send(Event::SettingsAction("test-connection".to_owned()));
        assert_eq!(
            notice(&card).as_deref(),
            Some("Falha na conexão: 401: token rejected")
        );
        assert!(h.urls_containing("/myself").len() >= 2);
    }

    #[test]
    fn settings_changed_applies_without_restart() {
        let mut h = Harness::new();
        h.init();
        h.menu("DEMO-1", "timer-start");
        assert_eq!(h.action("refresh").refresh_secs, Some(1));
        h.click("DEMO-1");

        let before = h.request_count();
        let fields = config(&[("timer", "false"), ("daily_hours", "6")]);
        let card = h.send(Event::SettingsChanged(fields));
        assert_eq!(h.request_count(), before, "nothing it shows became invalid");
        assert_eq!(card.refresh_secs, None, "timer turned off");
        assert!(
            card.body
                .iter()
                .any(|c| matches!(c, Component::Markdown(_))),
            "the open issue stays open"
        );

        let fields = config(&[("max_results", "10")]);
        let card = h.send(Event::SettingsChanged(fields));
        assert!(h.last_url().contains("maxResults=10"), "list reloaded");
        assert!(
            card.body
                .iter()
                .any(|c| matches!(c, Component::Markdown(_))),
            "still on the issue"
        );
        let card = h.action("back");
        assert_eq!(items(&card, 0).len(), 3);
    }
}

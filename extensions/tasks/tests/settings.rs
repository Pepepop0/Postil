//! The settings page, live config changes, and the expanded two-column card.
//! Monday 2026-11-30 10:00 (UTC-3).

mod common;

use common::{Harness, field, items};
use postil_sdk::{Component, Event, SettingKind, SizeClass};

mod tasks {
    use super::*;

    fn add_task_at_1020(h: &mut Harness) -> String {
        h.add("Reunião hoje 10h20");
        h.task("Reunião").id
    }

    #[test]
    fn settings_schema_has_reminder_options() {
        let spec = ::tasks::settings::spec();
        let labels: Vec<_> = spec.sections.iter().map(|s| s.label.as_str()).collect();
        assert_eq!(labels, ["Lembretes", "Tarefas"]);
        let find = |key: &str| {
            spec.sections
                .iter()
                .flat_map(|s| &s.settings)
                .find(|s| s.key == key)
                .unwrap_or_else(|| panic!("no setting {key}"))
        };
        let lead = find("reminder_lead_minutes");
        let SettingKind::Segmented(choices) = &lead.kind else {
            panic!("lead must be segmented");
        };
        let values: Vec<_> = choices.iter().map(|c| c.value.as_str()).collect();
        assert_eq!(values, ["0", "5", "10", "15", "30", "60"]);
        assert_eq!(lead.default_value.as_deref(), Some("0"));
        for key in ["morning_summary", "completed_in_today"] {
            assert!(matches!(find(key).kind, SettingKind::Toggle));
            assert_eq!(find(key).default_value.as_deref(), Some("true"));
        }
        assert!(spec.status.is_some());
    }

    #[test]
    fn settings_changed_applies_without_restart() {
        let mut h = Harness::new();
        add_task_at_1020(&mut h);
        h.set_now("2026-11-30", "10:10");
        h.refresh();
        assert!(h.notifier.sent().is_empty());
        let card = h.send(Event::SettingsChanged(vec![
            field("reminder_lead_minutes", "15"),
            field("completed_in_today", "false"),
        ]));
        assert_eq!(h.notifier.sent().len(), 1, "lead applies at once");
        assert_eq!(h.task("Reunião").title, "Reunião", "tasks survive");
        assert_eq!(items(&card).len(), 1, "list kept, not reloaded");
    }

    #[test]
    fn expanded_has_list_and_detail_columns() {
        let mut h = Harness::new();
        let id = add_task_at_1020(&mut h);
        h.send(Event::Resized(SizeClass::Expanded));
        let card = h.send(Event::ItemClicked(id));
        assert_eq!(items(&card).len(), 1, "list stays visible");
        assert!(
            card.detail
                .iter()
                .any(|c| matches!(c, Component::Input(i) if i.id == "title"))
        );
        let card = h.type_in("capture", "Outra");
        assert!(!card.detail.is_empty(), "capture typing keeps the detail");
        h.submit("capture", "Outra");
        assert_eq!(h.task("Outra").title, "Outra");
    }

    #[test]
    fn compact_has_no_detail_column() {
        let mut h = Harness::new();
        let id = add_task_at_1020(&mut h);
        h.send(Event::Resized(SizeClass::Compact));
        let card = h.send(Event::ItemClicked(id));
        assert!(card.detail.is_empty());
        assert!(items(&card).is_empty(), "detail replaces the list");
    }
}

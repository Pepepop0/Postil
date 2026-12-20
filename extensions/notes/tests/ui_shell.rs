mod common;

use common::{Harness, field, ids, input, markdown};
use postil_sdk::{
    Card, ColorStyle, Component, Event, SettingKind, SettingsSpec, SizeClass, StatusState,
};

mod notes {
    use super::*;

    /// A folder `f1` ("Trabalho") with two red notes, plus one loose note.
    fn seeded(h: &mut Harness) {
        h.init_with(&[("notes_dir", "/tmp/notas")]);
        h.action("folder-new");
        h.submit("new-folder", "Trabalho");
        h.action("chip:all");
        for title in ["A", "B", "Solta"] {
            h.make_note(title, "texto");
        }
        for file in ["A.md", "B.md"] {
            h.menu(file, "move:f1");
            h.click(file);
            h.action("color:vermelho");
            h.action("back");
        }
    }

    fn expand(h: &mut Harness) -> Card {
        h.send(Event::Resized(SizeClass::Expanded))
    }

    fn setting_keys(spec: &SettingsSpec, section: usize) -> Vec<String> {
        let settings = &spec.sections[section].settings;
        settings.iter().map(|s| s.key.clone()).collect()
    }

    fn options(spec: &SettingsSpec, key: &str) -> Vec<(String, String)> {
        let all = spec.sections.iter().flat_map(|s| &s.settings);
        let setting = all.into_iter().find(|s| s.key == key).expect("setting");
        let SettingKind::Segmented(choices) = &setting.kind else {
            panic!("{key} is not segmented");
        };
        choices
            .iter()
            .map(|c| (c.value.clone(), c.label.clone()))
            .collect()
    }

    #[test]
    fn settings_schema_lists_dir_color_and_cleanup_options() {
        let mut h = Harness::new();
        h.init();
        let spec = h.app.settings_spec();
        assert!(matches!(
            spec.status.as_ref().unwrap().state,
            StatusState::NeedsConfig
        ));
        assert_eq!(spec.sections[0].label, "Notas");
        assert_eq!(
            setting_keys(&spec, 0),
            [
                "notes_dir",
                "delete_empty",
                "open_formatted",
                "archive_cleanup_days"
            ]
        );
        let cleanup = options(&spec, "archive_cleanup_days");
        let days: Vec<&str> = cleanup.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(days, ["Nunca", "7 dias", "30 dias", "90 dias", "1 ano"]);
        let styles = options(&spec, "color_style");
        assert_eq!(styles[0], ("bar".to_owned(), "Faixa".to_owned()));
        assert_eq!(styles[1], ("both".to_owned(), "Faixa e fundo".to_owned()));
        assert_eq!(styles[2], ("fill".to_owned(), "Fundo".to_owned()));
        let colors = setting_keys(&spec, 1);
        assert_eq!(spec.sections[1].label, "Cores");
        assert_eq!(colors[0], "color_style");
        assert_eq!(colors.len(), 9);
        let red = &spec.sections[1].settings[1];
        assert_eq!(red.key, "color_name_vermelho");
        assert!(matches!(&red.kind, SettingKind::Text(p) if p == "vermelho"));

        h.init_with(&[("notes_dir", "/tmp/notas")]);
        assert!(matches!(
            h.app.settings_spec().status.unwrap().state,
            StatusState::Ready
        ));
    }

    #[test]
    fn settings_changed_applies_without_restart() {
        let mut h = Harness::new();
        seeded(&mut h);
        h.click("Solta.md");
        let card = h.send(Event::SettingsChanged(vec![
            field("notes_dir", "/tmp/notas"),
            field("color_style", "fill"),
            field("color_name_vermelho", "Urgente"),
            field("delete_empty", "false"),
        ]));
        assert_eq!(markdown(&card).source, "texto", "the open note stays open");
        let card = h.action("back");
        let Some(Component::Items(spec)) =
            card.body.iter().find(|c| matches!(c, Component::Items(_)))
        else {
            panic!("no items");
        };
        assert_eq!(spec.color_style, ColorStyle::Fill);
        assert!(common::chip_labels(&card).contains(&"Urgente (2)".to_owned()));

        // `delete_empty = false` archives a blank note instead of removing it.
        h.action("new");
        h.edit("");
        h.action("delete");
        let card = h.action("chip:archive");
        assert_eq!(ids(&card).len(), 1);
    }

    #[test]
    fn side_panel_lists_folders_with_counts_when_expanded() {
        let mut h = Harness::new();
        seeded(&mut h);
        let panel = expand(&mut h).side_panel.expect("side panel");
        assert_eq!(panel.title, "Pastas");
        let rows: Vec<_> = panel
            .nodes
            .iter()
            .map(|n| {
                (
                    n.label.as_str(),
                    n.count,
                    n.dot.as_deref(),
                    n.selected,
                    n.depth,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Todas as notas", Some(3), None, true, 0),
                ("Sem pasta", Some(1), None, false, 0),
                ("Trabalho", Some(2), Some("vermelho"), false, 0),
            ]
        );
    }

    #[test]
    fn node_click_filters_by_folder() {
        let mut h = Harness::new();
        seeded(&mut h);
        expand(&mut h);
        let card = h.send(Event::NodeClicked("chip:folder:f1".into()));
        assert_eq!(ids(&card), ["A.md", "B.md"]);
        let panel = card.side_panel.unwrap();
        assert!(panel.nodes[2].selected && !panel.nodes[0].selected);
        let card = h.send(Event::NodeClicked("chip:none".into()));
        assert_eq!(ids(&card), ["Solta.md"]);
        let card = h.send(Event::NodeToggled("chip:folder:f1".into()));
        assert_eq!(ids(&card), ["Solta.md"]);
    }

    #[test]
    fn compact_has_no_side_panel_or_detail() {
        let mut h = Harness::new();
        seeded(&mut h);
        let card = h.send(Event::Resized(SizeClass::Compact));
        assert!(card.side_panel.is_none() && card.detail.is_empty());
        let card = h.click("A.md");
        assert!(card.side_panel.is_none() && card.detail.is_empty());
        assert_eq!(markdown(&card).source, "texto");
        assert!(ids(&card).is_empty(), "the note replaces the list");
        let card = h.action("back");
        assert!(common::chip_labels(&card).contains(&"Sem pasta (1)".to_owned()));
    }

    #[test]
    fn expanded_keeps_list_and_shows_note_in_detail() {
        let mut h = Harness::new();
        seeded(&mut h);
        expand(&mut h);
        let card = h.click("A.md");
        assert_eq!(ids(&card).len(), 3, "the list stays visible");
        assert!(card.side_panel.is_some());
        assert!(
            input(&card, "title").is_none(),
            "the title input lives in the detail"
        );
        let detail_input = card
            .detail
            .iter()
            .any(|c| matches!(c, Component::Input(i) if i.id == "title"));
        assert!(detail_input);
        // Another row switches the note without closing the list.
        let card = h.click("Solta.md");
        assert_eq!(ids(&card).len(), 3);
        assert!(
            card.detail
                .iter()
                .any(|c| matches!(c, Component::Markdown(_)))
        );
        // The filter works with a note open, and back closes only the note.
        let card = h.send(Event::NodeClicked("chip:none".into()));
        assert_eq!(ids(&card), ["Solta.md"]);
        assert!(!card.detail.is_empty());
        let card = h.action("back");
        assert!(card.detail.is_empty());
        assert_eq!(ids(&card), ["Solta.md"]);
    }
}

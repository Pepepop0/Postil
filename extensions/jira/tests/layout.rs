mod common;

mod jira {
    use super::common::{Harness, items};
    use postil_sdk::{Component, Event, SizeClass};

    fn week_harness() -> Harness {
        let mut h = Harness::new();
        h.file("worklogDate%20%3E%3D%20%22", "week_search.json");
        h
    }

    fn has_markdown(components: &[Component]) -> bool {
        components
            .iter()
            .any(|c| matches!(c, Component::Markdown(_)))
    }

    #[test]
    fn timesheet_uses_bars_with_goal() {
        let mut h = week_harness();
        h.init_with(&[("daily_hours", "2")]);
        let card = h.action("hours");
        let bars = card
            .body
            .iter()
            .find_map(|c| match c {
                Component::Bars(spec) => Some(spec.clone()),
                _ => None,
            })
            .expect("bars");
        assert_eq!(bars.goal, Some(2.0));
        let labels: Vec<&str> = bars.bars.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Seg", "Ter", "Qua", "Qui", "Sex"]);
        let monday = &bars.bars[0];
        assert_eq!(monday.value, 2.5);
        assert_eq!(monday.caption.as_deref(), Some("2h 30m"));
        assert_eq!(monday.color.as_deref(), Some("verde"), "goal met");
        assert!(monday.highlight, "the clock is on that Monday");
        assert!(
            bars.bars[1..]
                .iter()
                .all(|b| !b.highlight && b.color.is_none())
        );
    }

    #[test]
    fn timesheet_bar_is_not_green_below_the_goal() {
        let mut h = week_harness();
        h.init();
        let card = h.action("hours");
        let Some(Component::Bars(spec)) =
            card.body.iter().find(|c| matches!(c, Component::Bars(_)))
        else {
            panic!("bars")
        };
        assert_eq!(spec.bars[0].color, None);
    }

    #[test]
    fn expanded_has_list_and_detail_columns() {
        let mut h = Harness::new();
        h.init();
        let card = h.send(Event::Resized(SizeClass::Expanded));
        assert!(card.detail.is_empty(), "no issue open yet");
        assert_eq!(items(&card, 0).len(), 3);

        let card = h.click("DEMO-1");
        let rows = items(&card, 0);
        assert_eq!(rows.len(), 3, "the list stays visible");
        let selected: Vec<&str> = rows
            .iter()
            .filter(|r| r.selected)
            .map(|r| r.id.as_str())
            .collect();
        assert_eq!(selected, ["DEMO-1"]);
        assert!(has_markdown(&card.detail));
        assert!(!has_markdown(&card.body));
        assert!(
            card.detail
                .iter()
                .any(|c| matches!(c, Component::Input(spec) if spec.id == "wl-duration")),
            "worklog form is in the detail column"
        );
    }

    #[test]
    fn compact_has_no_detail_column() {
        let mut h = Harness::new();
        h.init();
        h.send(Event::Resized(SizeClass::Expanded));
        h.send(Event::Resized(SizeClass::Compact));
        let card = h.click("DEMO-1");
        assert!(card.detail.is_empty());
        assert!(has_markdown(&card.body), "the issue replaces the list");
    }
}

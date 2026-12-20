#[gpui::test]
fn nav_search_filters_pages(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let labels =
        |cx: &mut gpui::VisualTestContext| env.view.read_with(cx, |view, cx| view.nav_labels(cx));
    assert_eq!(labels(cx), ["Geral", "Extensões", "Fixture"]);

    let search = env
        .view
        .read_with(cx, |view, _| view.search_field().clone());
    let search_for = |cx: &mut gpui::VisualTestContext, text: &str| {
        search.update(cx, |_, cx| {
            cx.emit(TextFieldEvent::Changed(text.to_owned()))
        });
        cx.run_until_parked();
    };
    search_for(cx, "extensoes");
    assert_eq!(labels(cx), ["Extensões"], "case and accents do not matter");
    search_for(cx, "fix");
    assert_eq!(labels(cx), ["Fixture"]);
    search_for(cx, "nothing like this");
    assert!(labels(cx).is_empty());
    search_for(cx, "");
    assert_eq!(labels(cx).len(), 3);
}

#[gpui::test]
fn general_controls_apply_and_persist(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let general = env
        .view
        .read_with(cx, |view, _| view.general_page().clone());
    let (density, organize) = general.read_with(cx, |page, _| {
        (
            page.density_control().clone(),
            page.organize_control().clone(),
        )
    });

    density.update(cx, |_, cx| {
        cx.emit(SegmentedEvent::Selected("compacta".into()))
    });
    cx.run_until_parked();
    assert_eq!(
        env.hub.read_with(cx, |hub, _| hub.density),
        Density::Compact
    );
    let saved = env.home.read_config_file("app.toml").unwrap();
    assert!(saved.contains("density = \"compacta\""), "{saved}");

    organize.update(cx, |_, cx| cx.emit(SwitchEvent::Toggled(true)));
    cx.run_until_parked();
    assert!(env.hub.read_with(cx, |hub, _| hub.organize_mode()));
    let saved = env.home.read_config_file("app.toml").unwrap();
    assert!(
        !saved.contains("organize"),
        "organize is never saved: {saved}"
    );
}

#[gpui::test]
fn configure_jumps_to_the_extension_page(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let extensions = env
        .view
        .read_with(cx, |view, _| view.extensions_page().clone());
    extensions.update(cx, |page, cx| page.configure(FIXTURE, cx));
    cx.run_until_parked();

    let page = env.view.read_with(cx, |view, _| view.page().clone());
    assert_eq!(page, Page::Extension(FIXTURE.to_owned()));
    let shown = env.view.read_with(cx, |view, cx| {
        view.extension_page().map(|p| p.read(cx).id().to_owned())
    });
    assert_eq!(shown.as_deref(), Some(FIXTURE));
}

#[gpui::test]
fn ctrl_comma_and_the_action_open_settings_once(cx: &mut TestAppContext) {
    let home = crate::fakes::Home::new();
    cx.update(postil_app::settings::bind_keys);
    let (hub, cx) = crate::fakes::open_hub(cx, home.paths(), Arc::default());
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-,");
    assert!(hub.read_with(cx, |hub, _| hub.settings_open()));
    cx.dispatch_action(OpenSettings);
    assert!(hub.read_with(cx, |hub, _| hub.settings_open()));

    // Escape closes it again.
    cx.simulate_keystrokes("escape");
    assert!(!hub.read_with(cx, |hub, _| hub.settings_open()));
}

#[gpui::test]
fn escape_closes_settings_from_the_search_field(cx: &mut TestAppContext) {
    cx.update(postil_app::widgets::bind_keys);
    let (env, cx) = open_settings(cx, Arc::default());
    let search = env
        .view
        .read_with(cx, |view, _| view.search_field().clone());
    cx.focus(&search);

    cx.simulate_keystrokes("escape");
    assert!(!env.hub.read_with(cx, |hub, _| hub.settings_open()));
}

#[gpui::test]
fn escape_reverts_a_row_field_first_and_closes_on_the_second_press(cx: &mut TestAppContext) {
    cx.update(postil_app::widgets::bind_keys);
    let (env, cx) = open_settings(cx, Arc::default());
    let page = crate::support::show_fixture_page(&env, cx);
    let url = crate::support::row(&page, cx, "base_url");
    let field = crate::support::text_field(&url, cx);
    let before = field.read_with(cx, |field, _| field.text().to_owned());
    cx.focus(&field);

    cx.simulate_keystrokes("x");
    assert_ne!(field.read_with(cx, |field, _| field.text().to_owned()), before);
    cx.simulate_keystrokes("escape");
    assert_eq!(field.read_with(cx, |field, _| field.text().to_owned()), before);
    assert!(env.hub.read_with(cx, |hub, _| hub.settings_open()));

    cx.simulate_keystrokes("escape");
    assert!(!env.hub.read_with(cx, |hub, _| hub.settings_open()));
}

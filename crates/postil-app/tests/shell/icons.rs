use gpui::AssetSource;
use postil_app::icons::{Assets, Icon};

#[test]
fn every_icon_is_an_embedded_svg() {
    for icon in Icon::ALL {
        let bytes = Assets
            .load(icon.path())
            .unwrap()
            .unwrap_or_else(|| panic!("{:?}", icon));
        let text = std::str::from_utf8(&bytes).unwrap();
        assert!(
            text.starts_with("<svg") && text.contains("viewBox"),
            "{:?}",
            icon
        );
    }
    assert!(Assets.load("icons/missing.svg").unwrap().is_none());
    assert_eq!(Assets.list("icons/").unwrap().len(), Icon::ALL.len());
}

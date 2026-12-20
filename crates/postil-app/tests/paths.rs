use std::path::Path;

use postil_app::paths::Paths;

#[test]
fn postil_home_holds_everything() {
    let paths = Paths::under_home(Path::new("/tmp/h"));
    assert_eq!(paths.extensions, Path::new("/tmp/h/extensions"));
    assert_eq!(paths.data, Path::new("/tmp/h/data"));
    assert_eq!(paths.layout_file(), Path::new("/tmp/h/config/layout.toml"));
}

#[test]
fn state_files_sit_next_to_the_layout() {
    let paths = Paths::under_home(Path::new("/tmp/h"));
    assert_eq!(
        paths.extensions_file(),
        Path::new("/tmp/h/config/extensions.toml")
    );
    assert_eq!(paths.app_file(), Path::new("/tmp/h/config/app.toml"));
}

//! The image context menu and opening images from the files root.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, point, px};

use super::support::*;

/// A real 1x1 PNG, so the picture decodes and the image line has a body to point at.
const PIXEL: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0d, 0x0a, 0x2d, 0xb4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
    0x42, 0x60, 0x82,
];

type Launches = Rc<RefCell<Vec<PathBuf>>>;

/// A store whose "viewer" only records what it was asked to open.
fn recording_store(files: &[(&str, &[u8])], scratch: &tempfile::TempDir) -> (ImageStore, Launches) {
    let (store, _) = fake_store(files);
    let launched = Launches::default();
    let sink = launched.clone();
    let opener: postil_app::render::images::Opener = Rc::new(move |file| {
        sink.borrow_mut().push(file.to_path_buf());
        Ok(())
    });
    let store = store
        .with_scratch(scratch.path().to_path_buf())
        .with_opener(opener);
    (store, launched)
}

/// Right-clicks at `at`, then clicks down the menu until `done` says an entry took effect.
fn choose_entry(
    cx: &mut VisualTestContext,
    at: gpui::Point<gpui::Pixels>,
    done: impl Fn(&mut VisualTestContext) -> bool,
) {
    for dy in (6..110).step_by(3) {
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.simulate_click(
            point(at.x + px(20.0), at.y + px(dy as f32)),
            Modifiers::none(),
        );
        if done(cx) {
            return;
        }
    }
    panic!("no menu entry did the wanted thing");
}

#[gpui::test]
fn menu_delete_removes_line_keeps_file(cx: &mut TestAppContext) {
    let scratch = tempfile::tempdir().unwrap();
    let (store, launched) = recording_store(&[("anexos/a.png", PIXEL)], &scratch);
    let text = "antes é\n![alt](anexos/a.png)\ndepois";
    let (editor, cx) = image_window(cx, Some(store.clone()), text);
    let events = collect_events(&editor, cx);
    editor.update(cx, |e, cx| e.select(0..0, cx));
    cx.run_until_parked();

    let line = text.find("![").unwrap();
    let bounds = editor
        .read_with(cx, |e, _| e.position_of(line))
        .expect("the image line was painted");
    let at = point(bounds.origin.x + px(1.0), bounds.origin.y + px(0.5));
    choose_entry(cx, at, |cx| state(&editor, cx).0 != text);

    assert_eq!(state(&editor, cx).0, "antes é\ndepois");
    assert!(
        matches!(store.lookup("anexos/a.png"), Lookup::Ready(_)),
        "the file stays"
    );
    assert!(
        events
            .borrow()
            .iter()
            .any(|e| matches!(e, EditorEvent::Edited(t) if t == "antes é\ndepois"))
    );
    assert!(
        launched
            .borrow()
            .iter()
            .all(|file| file.starts_with(scratch.path())),
        "the viewer only ever gets a copy"
    );

    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(state(&editor, cx).0, text, "the deletion is one undo step");
    cx.executor().advance_clock(DEBOUNCE);
    cx.run_until_parked();
    assert_eq!(changed(&events).last().map(String::as_str), Some(text));
}

#[gpui::test]
fn menu_pastes_an_image_from_the_clipboard(cx: &mut TestAppContext) {
    let scratch = tempfile::tempdir().unwrap();
    let (store, _) = recording_store(&[], &scratch);
    let (editor, cx) = image_window(cx, Some(store), "só texto");
    let events = collect_events(&editor, cx);
    let png = Image::from_bytes(ImageFormat::Png, PIXEL.to_vec());
    cx.write_to_clipboard(ClipboardItem::new_image(&png));

    let bounds = editor.read_with(cx, |e, _| e.position_of(2)).unwrap();
    let at = point(bounds.origin.x, bounds.origin.y + bounds.size.height / 2.0);
    choose_entry(cx, at, |cx| state(&editor, cx).0 != "só texto");

    assert!(state(&editor, cx).0.contains("![](anexos/img-"));
    assert!(
        events
            .borrow()
            .iter()
            .any(|e| matches!(e, EditorEvent::AssetPasted(_)))
    );
}

/// A reader over the real confined root of the files capability.
struct RootReader(postil_host::files::FileRoot);

impl AssetReader for RootReader {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        self.0.read(path)
    }
}

#[test]
fn open_path_stays_inside_files_root() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, outside) = (tmp.path().join("root"), tmp.path().join("outside"));
    std::fs::create_dir_all(root.join("anexos")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(root.join("anexos/a.png"), PNG).unwrap();
    std::fs::write(outside.join("secret.png"), b"secret").unwrap();
    std::os::unix::fs::symlink(outside.join("secret.png"), root.join("anexos/evil.png")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();

    let reader = RootReader(postil_host::files::FileRoot::new(&root).unwrap());
    let scratch = tempfile::tempdir().unwrap();
    let launched = Launches::default();
    let sink = launched.clone();
    let store = ImageStore::new(Rc::new(reader))
        .with_scratch(scratch.path().to_path_buf())
        .with_opener(Rc::new(move |file| {
            sink.borrow_mut().push(file.to_path_buf());
            Ok(())
        }));

    store
        .open("anexos/a.png")
        .expect("a file of the root opens");
    let launches = launched.borrow().clone();
    assert_eq!(launches.len(), 1);
    assert!(launches[0].starts_with(scratch.path()));
    assert_eq!(std::fs::read(&launches[0]).unwrap(), PNG);

    for escape in [
        "../outside/secret.png",
        "anexos/../../outside/secret.png",
        "/etc/passwd",
        "anexos/evil.png",
        "link/secret.png",
        "file:///etc/passwd",
        "anexos/missing.png",
    ] {
        assert!(store.open(escape).is_err(), "{escape} must not open");
    }
    assert_eq!(
        launched.borrow().len(),
        1,
        "a refused path launches nothing"
    );
}

#[gpui::test]
fn menu_closes_when_the_text_changes_and_deletes_nothing_stale(cx: &mut TestAppContext) {
    let scratch = tempfile::tempdir().unwrap();
    let (store, _) = recording_store(&[("anexos/a.png", PIXEL)], &scratch);
    let text = "antes\n![alt](anexos/a.png)\ndepois";
    let (editor, cx) = image_window(cx, Some(store), text);
    editor.update(cx, |e, cx| e.select(0..0, cx));
    cx.run_until_parked();
    let line = text.find("![").unwrap();
    let bounds = editor.read_with(cx, |e, _| e.position_of(line)).unwrap();
    let at = point(bounds.origin.x + px(1.0), bounds.origin.y + px(0.5));
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());

    // The text changes under the open menu; the old line range now points into "é" and beyond.
    editor.update(cx, |e, cx| e.sync_external("é", cx));
    cx.run_until_parked();
    for dy in (6..110).step_by(3) {
        cx.simulate_click(
            point(at.x + px(20.0), at.y + px(dy as f32)),
            Modifiers::none(),
        );
    }
    assert_eq!(state(&editor, cx).0, "é", "the closed menu does nothing");
}

fn mode(path: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[test]
fn open_copy_is_private_unpredictable_and_image_only() {
    let base = tempfile::tempdir().unwrap();
    let (store, launched) = recording_store(
        &[
            ("anexos/a.png", PNG),
            ("anexos/b.png", PNG),
            ("notas.txt", b"x"),
            ("x.png.sh", b"x"),
        ],
        &base,
    );
    store.open("anexos/a.png").unwrap();
    store.open("anexos/a.png").unwrap();
    store.open("anexos/b.png").unwrap();
    let files = launched.borrow().clone();
    let folder = files[0].parent().unwrap().to_path_buf();
    assert_eq!(folder.parent().unwrap(), base.path());
    assert_eq!(mode(&folder), 0o700);
    assert!(
        files
            .iter()
            .all(|f| f.parent() == Some(folder.as_path()) && mode(f) == 0o600)
    );
    assert!(
        files
            .iter()
            .all(|f| f.extension().is_some_and(|e| e == "png"))
    );
    assert_ne!(
        files[0], files[1],
        "names are not derived from the image path"
    );
    assert_ne!(files[0].file_name(), files[2].file_name());

    for refused in ["notas.txt", "x.png.sh"] {
        assert!(store.open(refused).is_err(), "{refused}");
    }
    assert_eq!(launched.borrow().len(), 3);

    drop(store);
    assert!(!folder.exists(), "the copies go with the session");
}

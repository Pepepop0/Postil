//! Image paths, loading and pasting.

use super::support::*;

/// Anything that could leave the files root is refused without touching the reader.
fn refused_paths_are_never_read(store: &ImageStore, reader: &FakeReader) {
    let before = reader.reads.borrow().len();
    for bad in [
        "../x.png",
        "anexos/../../x.png",
        "..",
        "/etc/passwd",
        "http://example.com/a.png",
        "https://example.com/a.png",
        "HTTPS://example.com/a.png",
        "file:///etc/passwd",
        "data:image/png;base64,AAAA",
        "anexos\\a.png",
        "",
        "a\0.png",
    ] {
        assert!(matches!(store.lookup(bad), Lookup::Refused), "{bad:?}");
        assert!(!is_safe_path(bad), "{bad:?}");
    }
    assert_eq!(
        reader.reads.borrow().len(),
        before,
        "refused paths are never read"
    );
}

#[test]
fn image_loads_through_file_reader() {
    let (store, reader) = fake_store(&[("anexos/a.png", PNG), ("anexos/foto é.jpg", b"\xff\xd8x")]);

    let Lookup::Ready(image) = store.lookup("anexos/a.png") else {
        panic!("a.png should load")
    };
    assert_eq!(image.bytes, PNG);
    assert_eq!(image.format, ImageFormat::Png);
    let Lookup::Ready(jpeg) = store.lookup("anexos/foto é.jpg") else {
        panic!("multibyte path should load")
    };
    assert_eq!(jpeg.format, ImageFormat::Jpeg);

    // Decoded images are cached: asking again does not read the file again.
    assert!(matches!(store.lookup("anexos/a.png"), Lookup::Ready(_)));
    assert_eq!(
        *reader.reads.borrow(),
        ["anexos/a.png", "anexos/foto é.jpg"]
    );

    // A missing file is a placeholder, not an error, and is not hammered either.
    assert!(matches!(store.lookup("anexos/nope.png"), Lookup::Missing));
    assert!(matches!(store.lookup("anexos/nope.png"), Lookup::Missing));
    assert_eq!(reader.reads.borrow().len(), 3);

    refused_paths_are_never_read(&store, &reader);
    assert!(is_safe_path("anexos/..sombra.png"));
    assert!(is_safe_path("a/b/c.png"));
}

fn parse_reference(text: &str) -> (u128, u64, String) {
    let inner = text
        .strip_prefix("![](anexos/img-")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("not an image reference: {text:?}"));
    let (stamp, ext) = inner.split_once('.').expect("extension");
    let (millis, counter) = stamp.split_once('-').expect("millis-counter");
    (
        millis.parse().expect("ms"),
        counter.parse().expect("n"),
        ext.to_string(),
    )
}

#[gpui::test]
fn pasted_image_inserts_reference_and_emits_asset(cx: &mut TestAppContext) {
    let (store, _) = fake_store(&[]);
    let (editor, cx) = image_window(cx, Some(store), "antes é ");
    let events = collect_events(&editor, cx);

    let png = Image::from_bytes(ImageFormat::Png, PNG.to_vec());
    cx.write_to_clipboard(ClipboardItem::new_image(&png));
    cx.simulate_keystrokes("ctrl-v");

    let (text, cursor) = state(&editor, cx);
    let (millis, first, ext) = parse_reference(text.strip_prefix("antes é ").expect("kept"));
    assert!(millis > 1_600_000_000_000, "unix milliseconds");
    assert_eq!(ext, "png");
    assert_eq!(cursor, text.len(), "the caret follows the reference");
    let log = events.borrow();
    let asset = log
        .iter()
        .find_map(|e| match e {
            EditorEvent::AssetPasted(asset) => Some(asset.clone()),
            _ => None,
        })
        .expect("an asset event");
    assert_eq!(
        format!("![]({})", asset.path),
        text.strip_prefix("antes é ").unwrap()
    );
    assert_eq!(asset.data, PNG, "the bytes are the clipboard's, untouched");
    assert!(
        log.iter()
            .any(|e| matches!(e, EditorEvent::Edited(t) if *t == text))
    );
    drop(log);

    // The next one gets a new counter and keeps its own format; a selection is replaced.
    let jpeg = Image::from_bytes(ImageFormat::Jpeg, b"\xff\xd8jpeg".to_vec());
    cx.write_to_clipboard(ClipboardItem::new_image(&jpeg));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    let (text, _) = state(&editor, cx);
    let (_, second, ext) = parse_reference(&text);
    assert_eq!(ext, "jpg");
    assert_ne!(first, second);

    // Text on the clipboard is pasted as text.
    cx.write_to_clipboard(ClipboardItem::new_string("só texto".to_string()));
    cx.simulate_keystrokes("ctrl-a ctrl-v");
    assert_eq!(state(&editor, cx).0, "só texto");
}

#[gpui::test]
fn pasted_image_is_ignored_without_an_image_store(cx: &mut TestAppContext) {
    let (editor, cx) = image_window(cx, None, "x");
    let events = collect_events(&editor, cx);

    let png = Image::from_bytes(ImageFormat::Png, PNG.to_vec());
    cx.write_to_clipboard(ClipboardItem::new_image(&png));
    cx.simulate_keystrokes("ctrl-v");

    assert_eq!(state(&editor, cx).0, "x");
    assert!(events.borrow().is_empty());
}

#[gpui::test]
fn image_line_is_a_picture_off_the_caret_line(cx: &mut TestAppContext) {
    let (store, _) = fake_store(&[("anexos/a.png", PNG)]);
    let text = "![alt é](anexos/a.png)\ntexto";
    let (editor, cx) = image_window(cx, Some(store), text);
    let painted =
        |cx: &mut VisualTestContext, line: usize| editor.read_with(cx, |e, _| e.painted_text(line));

    // The reference text is hidden while the caret is elsewhere, and back under the caret.
    assert_eq!(painted(cx, 0).as_deref(), Some(" "));
    cx.simulate_keystrokes("up");
    assert_eq!(painted(cx, 0).as_deref(), Some("![alt é](anexos/a.png)"));
    cx.simulate_keystrokes("down");
    assert_eq!(painted(cx, 0).as_deref(), Some(" "));
}

#[gpui::test]
fn image_line_stays_text_without_an_image_store(cx: &mut TestAppContext) {
    let (editor, cx) = image_window(
        cx,
        None,
        "![alt é](anexos/a.png)
texto",
    );

    let first = editor.read_with(cx, |e, _| e.painted_text(0));
    assert_eq!(
        first.as_deref(),
        Some("alt é"),
        "markers hidden, alt shown as a link"
    );
}

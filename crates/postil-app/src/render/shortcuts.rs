//! Card shortcuts: the `keys` syntax of the extension contract matched against a keystroke.

use gpui::Keystroke;
use postil_host::Shortcut;

/// The action of the first shortcut whose `keys` ("ctrl+shift+n", "alt+up", "escape") match the
/// keystroke exactly: same key, same modifiers, no platform or function modifier.
pub fn matching_action<'a>(shortcuts: &'a [Shortcut], keystroke: &Keystroke) -> Option<&'a str> {
    let modifiers = keystroke.modifiers;
    if modifiers.platform || modifiers.function {
        return None;
    }
    shortcuts
        .iter()
        .find(|shortcut| matches_keys(&shortcut.keys, keystroke))
        .map(|shortcut| shortcut.action.as_str())
}

fn matches_keys(keys: &str, keystroke: &Keystroke) -> bool {
    let mut parts: Vec<&str> = keys.split('+').collect();
    let Some(key) = parts.pop() else {
        return false;
    };
    let has = |name: &str| parts.contains(&name);
    let modifiers = keystroke.modifiers;
    key == keystroke.key
        && has("ctrl") == modifiers.control
        && has("shift") == modifiers.shift
        && has("alt") == modifiers.alt
}

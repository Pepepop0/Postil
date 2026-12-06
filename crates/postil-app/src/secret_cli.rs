//! `postil secret set <extension> <name>`: stores a secret read from stdin.

use std::io::Read;

use postil_host::ports::SecretStore;

pub const USAGE: &str = "usage: postil secret set <extension> <name>   (secret is read from stdin)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invocation {
    Gui,
    SecretSet { extension: String, name: String },
    Usage,
}

/// Interprets the arguments after the program name. Only `secret ...` is a command line;
/// anything else starts the GUI.
pub fn parse(args: &[String]) -> Invocation {
    let Some((first, rest)) = args.split_first() else {
        return Invocation::Gui;
    };
    if first != "secret" {
        return Invocation::Gui;
    }
    match rest {
        [verb, extension, name] if verb == "set" => Invocation::SecretSet {
            extension: extension.clone(),
            name: name.clone(),
        },
        _ => Invocation::Usage,
    }
}

pub struct SecretTarget<'a> {
    pub extension: &'a str,
    pub name: &'a str,
}

/// Reads the secret from `input` (one trailing newline removed) and stores it.
/// Neither the value nor any prefix of it ever appears in an error.
pub fn set_secret(
    store: &dyn SecretStore,
    target: SecretTarget,
    mut input: impl Read,
) -> Result<(), String> {
    let mut value = String::new();
    input
        .read_to_string(&mut value)
        .map_err(|e| format!("cannot read secret from stdin: {e}"))?;
    let value = strip_newline(&value);
    if value.is_empty() {
        return Err("empty secret".to_string());
    }
    store.set(target.extension, target.name, value)
}

fn strip_newline(value: &str) -> &str {
    let value = value.strip_suffix('\n').unwrap_or(value);
    value.strip_suffix('\r').unwrap_or(value)
}

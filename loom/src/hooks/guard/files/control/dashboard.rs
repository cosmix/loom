//! A guard setting sent to loom's dashboard: an HTTP client given its name.

use super::super::sensitive::shell;
use crate::hooks::guard::registry::interest::normalized;
use crate::parser::shell_lex::{Command, Parsed};

const GUARD_KEYS: &[&str] = &["sensitive_files_allow", "sensitive_files_extra"];

const CLIENTS: &[&str] = &["curl", "http", "https", "wget", "xh"];

/// Whether `text` names a guard setting at all.
pub(super) fn mentioned(text: &str) -> bool {
    named(&normalized(text))
}

/// Whether one of the commands hands a guard setting's name to an HTTP client.
pub(super) fn written(parsed: &Parsed) -> bool {
    parsed.commands.iter().any(sends)
}

fn sends(command: &Command) -> bool {
    let client = command
        .program()
        .is_some_and(|name| CLIENTS.contains(&name));
    // A name in an address is a search for it.
    let words = command.args().iter().map(|word| word.value.as_str());
    let mut texts = words
        .filter(|word| !word.starts_with("http"))
        .chain(shell::fed(command));
    client && texts.any(named)
}

fn named(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    GUARD_KEYS.iter().any(|key| text.contains(key))
}

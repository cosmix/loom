//! Ownership and reconciliation of individual hook handlers.
//!
//! Loom owns scripts in the installed directory and in `~/.claude/hooks/loom/`,
//! including the `$HOME` and expanded home path spellings, and the commands
//! that run one of its built-in guards from an absolute binary path.

use serde_json::Value;
use std::borrow::Cow;
use std::path::Path;

use super::config::guard_names;
use crate::parser::shell_lex::{lex, simple_commands};

/// The command's first shell word. A single-quoted word may hold spaces and
/// the `'\X'` spelling `shell_escape` gives an apostrophe or `!`; anything else
/// ends at whitespace.
pub(in crate::fs::permissions) fn executable(command: &str) -> Cow<'_, str> {
    let command = command.trim_start();
    let Some(mut quoted) = command.strip_prefix('\'') else {
        return Cow::Borrowed(command.split_whitespace().next().unwrap_or(""));
    };
    let mut word = String::new();
    loop {
        let Some((part, rest)) = quoted.split_once('\'') else {
            word.push_str(quoted);
            return Cow::Owned(word);
        };
        word.push_str(part);
        let mut after_escape = rest.strip_prefix('\\').map(str::chars);
        let escaped = after_escape.as_mut().and_then(Iterator::next);
        let reopened = after_escape.and_then(|chars| chars.as_str().strip_prefix('\''));
        let (Some(escaped), Some(reopened)) = (escaped, reopened) else {
            return Cow::Owned(word);
        };
        word.push(escaped);
        quoted = reopened;
    }
}

/// A guard registration loom wrote: `<absolute binary> hook run <name>` and
/// nothing else, with `<name>` a registered guard. The binary's file name does
/// not matter. A bare `loom` is never one: loom writes none, so it is a user's.
pub(crate) fn is_loom_guard_command(command: &str) -> bool {
    let tokens = lex(command);
    let commands = simple_commands(&tokens);
    let [only] = commands.as_slice() else {
        return false;
    };
    let [program, hook, run, name] = only.words.as_slice() else {
        return false;
    };
    only.redirect_targets.is_empty()
        && Path::new(&program.value).is_absolute()
        && hook.value == "hook"
        && run.value == "run"
        && guard_names().any(|guard| guard == name.value)
}

/// Check whether the command runs a built-in guard, or an executable in the
/// installed directory or in `~/.claude/hooks/loom/` spelled with `~`, `$HOME`,
/// or the expanded home path.
pub(in crate::fs::permissions) fn is_owned(
    command: &str,
    installed: Option<&Path>,
    home: Option<&Path>,
) -> bool {
    if is_loom_guard_command(command) {
        return true;
    }
    let path = executable(command);
    let installed = installed.map(|dir| format!("{}/", dir.display()));
    let home_dir = home.map(|dir| format!("{}/.claude/hooks/loom/", dir.display()));
    let mut prefixes = [
        Some("~/.claude/hooks/loom/"),
        Some("$HOME/.claude/hooks/loom/"),
        installed.as_deref(),
        home_dir.as_deref(),
    ]
    .into_iter()
    .flatten();
    prefixes.any(|prefix| path.starts_with(prefix))
}

pub(in crate::fs::permissions) fn remove_owned(
    rules: &mut Vec<Value>,
    installed: Option<&Path>,
) -> bool {
    let mut changed = false;
    rules.retain_mut(|rule| {
        let Some(handlers) = rule.get_mut("hooks").and_then(Value::as_array_mut) else {
            return true;
        };
        let before = handlers.len();
        handlers.retain(|handler| {
            !handler
                .get("command")
                .and_then(Value::as_str)
                .is_some_and(|command| is_owned(command, installed, dirs::home_dir().as_deref()))
        });
        if before != handlers.len() {
            changed = true;
            !handlers.is_empty()
        } else {
            true
        }
    });
    changed
}

//! Classification of status commands and their optional display pipeline.

mod subagents;
#[cfg(test)]
mod tests;

pub(super) use subagents::{subagents_poll, Subagents};

use crate::parser::shell_lex::{Command, Parsed, Terminator};

pub(super) fn commands(parsed: &Parsed) -> impl Iterator<Item = &Command> {
    parsed
        .commands
        .iter()
        .filter(|command| command.program().is_some())
}

fn connectors_safe(parsed: &Parsed) -> bool {
    parsed.commands.iter().all(|command| {
        command.depth == 0
            && command.groups.is_empty()
            && command.redirects.is_empty()
            && command
                .words
                .iter()
                .all(|word| word.substitutions.is_empty())
            && !matches!(
                command.terminator,
                Terminator::Background | Terminator::PipeAmp
            )
    })
}

fn pipeline_only(parsed: &Parsed, raw: &str) -> bool {
    !raw.trim_end_matches('\n').contains('\n')
        && connectors_safe(parsed)
        && matches!(parsed.commands.split_last(), Some((last, rest))
            if matches!(last.terminator, Terminator::End | Terminator::Newline)
                && rest.iter().all(|command| command.terminator == Terminator::Pipe)
                && parsed.pipeline(0).len() == parsed.commands.len())
}

pub(super) fn countable(parsed: &Parsed, raw: &str) -> bool {
    let [command] = parsed.commands.as_slice() else {
        return false;
    };
    pipeline_only(parsed, raw)
        && match command.program() {
            Some("ls" | "wc" | "test" | "[" | "stat" | "sleep" | "date" | "pwd") => true,
            Some("git") => match command.args().split_first() {
                Some((op, _)) if op.value == "status" => true,
                Some((op, rest)) if op.value == "log" => {
                    rest.iter().all(|arg| arg.value.starts_with('-'))
                }
                _ => false,
            },
            Some("cat") => command.args().first().is_some_and(|arg| {
                arg.value.contains(".loom/work/") || arg.value.ends_with("/.loom/work")
            }),
            _ => false,
        }
}

pub(super) fn shell_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// Match Bash's `printf %q` spelling for advice and for keys shared with shell hooks.
pub(super) fn bash_quote(value: &str) -> String {
    if value.is_empty() {
        return "''".to_string();
    }
    if value.chars().any(char::is_control) {
        return format!("$'{}'", value.chars().map(ansi_escape).collect::<String>());
    }
    let mut quoted = String::new();
    let mut previous = None;
    for ch in value.chars() {
        if " \\'\"`$&;|<>(){}[]*?!^,".contains(ch)
            || (ch == '#' && previous.is_none())
            || (ch == '~' && matches!(previous, None | Some(':' | '=')))
        {
            quoted.push('\\');
        }
        quoted.push(ch);
        previous = Some(ch);
    }
    quoted
}

fn ansi_escape(ch: char) -> String {
    match ch {
        '\u{7}' => "\\a".into(),
        '\u{8}' => "\\b".into(),
        '\t' => "\\t".into(),
        '\n' => "\\n".into(),
        '\u{b}' => "\\v".into(),
        '\u{c}' => "\\f".into(),
        '\r' => "\\r".into(),
        '\u{1b}' => "\\E".into(),
        '\'' | '\\' => format!("\\{ch}"),
        ch if ch.is_control() => ch
            .encode_utf8(&mut [0; 4])
            .bytes()
            .map(|byte| format!("\\{byte:03o}"))
            .collect(),
        ch => ch.to_string(),
    }
}

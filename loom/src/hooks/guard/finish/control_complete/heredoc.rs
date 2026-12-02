use std::sync::LazyLock;

use regex::Regex;

use crate::parser::shell_lex::{parse, Command, Heredoc, Parsed};

use super::detect::{self, after_assignments, Attempt};

pub(super) fn completion(raw: &str, parsed: &Parsed) -> Option<Attempt> {
    let bodies = parsed
        .commands
        .iter()
        .flat_map(|command| command.heredocs.iter().map(move |doc| (command.depth, doc)));
    if bodies.clone().next().is_none()
        || (bodies.clone().all(|(depth, doc)| inert_body(depth, doc))
            && parsed.commands.iter().all(inert_reader))
    {
        return None;
    }
    for (_, doc) in bodies {
        if let Ok(body) = parse(&doc.body) {
            if let Some(mut attempt) = detect::completion(&body) {
                attempt.separator = true;
                return Some(attempt);
            }
        }
    }
    let lower = raw.to_ascii_lowercase();
    (["loom", "stage", "complete"]
        .iter()
        .all(|part| lower.contains(part))
        && feeds_interpreter(parsed))
    .then(Attempt::interpreter)
}

fn inert_body(depth: u8, doc: &Heredoc) -> bool {
    doc.quoted
        && (depth == 0
            || !doc.body.lines().any(|line| {
                line.strip_prefix(&doc.delimiter)
                    .is_some_and(|rest| rest == ")")
            }))
}

fn inert_reader(command: &Command) -> bool {
    let Some((first, rest)) = after_assignments(&command.words).split_first() else {
        return true;
    };
    let next = rest.first().map_or("", |word| word.value.as_str());
    matches!(
        (first.command_name(), next),
        (
            "cat"
                | "tee"
                | "wc"
                | "head"
                | "tail"
                | "cd"
                | "mkdir"
                | "touch"
                | "echo"
                | "printf"
                | "true"
                | ":",
            _
        ) | ("loom", "knowledge" | "memory")
            | ("git", "commit")
    )
}

fn feeds_interpreter(parsed: &Parsed) -> bool {
    static INTERPRETER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\A(.*/)?(bash|sh|zsh|dash|ksh|mksh|fish|csh|tcsh|busybox|eval|source|xargs|",
            r"python[0-9.]*|pypy[0-9.]*|perl[0-9.]*|ruby|node|nodejs|deno|bun|",
            r"php[0-9.]*|lua[0-9.]*|tclsh|pwsh|osascript|Rscript)\z"
        ))
        .expect("heredoc interpreter names")
    });
    parsed.commands.iter().any(|command| command.invokes("."))
        || parsed.has_plain_word(|word| INTERPRETER.is_match(word))
}

use std::collections::BTreeSet;

use crate::parser::shell_lex::{Command, Parsed, Word};

use super::{bash_quote, pipeline_only};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Subagents {
    List,
    Harvest,
    Watch,
    Wait,
}

pub(crate) fn subagents_poll(parsed: &Parsed, raw: &str) -> Option<(Subagents, String)> {
    if !pipeline_only(parsed, raw) {
        return None;
    }
    let command = match parsed.commands.as_slice() {
        [first] => first,
        [first, display] if display_is_countable(display) => first,
        _ => return None,
    };
    let (op, args) = operation(command)?;
    let workers = flags(op, args)?;
    let key = match op {
        Subagents::Wait => return None,
        Subagents::Watch => watch_key(workers)?,
        Subagents::List | Subagents::Harvest => ["loom".to_owned()]
            .into_iter()
            .chain(command.args().iter().map(|arg| bash_quote(&arg.value)))
            .collect::<Vec<_>>()
            .join(" "),
    };
    Some((op, key))
}

fn operation(command: &Command) -> Option<(Subagents, &[Word])> {
    let [subagents, op, args @ ..] = command.args() else {
        return None;
    };
    if !command.invokes("loom") || subagents.value != "subagents" {
        return None;
    }
    let op = match op.value.as_str() {
        "list" => Subagents::List,
        "harvest" => Subagents::Harvest,
        "watch" => Subagents::Watch,
        "wait" => Subagents::Wait,
        _ => return None,
    };
    Some((op, args))
}

fn flags(op: Subagents, args: &[Word]) -> Option<BTreeSet<&str>> {
    let valued: &[_] = match op {
        Subagents::List => &["--session", "--dir", "--debounce"],
        Subagents::Harvest => &["--id", "--session", "--dir", "--debounce"],
        Subagents::Watch => &["--timeout", "--session", "--dir", "--worker"],
        Subagents::Wait => return None,
    };
    let mut workers = BTreeSet::new();
    let mut args = args.iter().map(|arg| arg.value.as_str());
    while let Some(arg) = args.next() {
        if matches!(arg, "-h" | "--help") || (arg == "--json" && op != Subagents::Harvest) {
            continue;
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg, None), |(k, v)| (k, Some(v)));
        if !valued.contains(&flag) {
            return None;
        }
        let value = inline.or_else(|| args.next())?;
        if flag == "--worker" && !value.is_empty() {
            workers.insert(value);
        }
    }
    Some(workers)
}

fn watch_key(workers: BTreeSet<&str>) -> Option<String> {
    if !workers.iter().any(|worker| {
        worker
            .split_once(':')
            .is_some_and(|(kind, id)| matches!(kind, "claude" | "codex") && !id.is_empty())
    }) {
        return None;
    }
    let mut key = "loom subagents watch".to_owned();
    for worker in workers {
        key.push_str(" --worker ");
        key.push_str(&bash_quote(worker));
    }
    Some(key)
}

fn display_is_countable(command: &Command) -> bool {
    if command.effective().len() != command.words.len() {
        return false;
    }
    match (command.program(), command.args()) {
        (Some("head" | "tail"), [flag, count]) => {
            flag.value == "-n"
                && !count.value.is_empty()
                && count.value.bytes().all(|byte| byte.is_ascii_digit())
        }
        (Some("rg"), [_]) => true,
        _ => false,
    }
}

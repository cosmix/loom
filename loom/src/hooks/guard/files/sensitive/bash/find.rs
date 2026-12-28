//! `find` and `fd`: they print names, so only a reading `-exec` counts.

use super::super::judge::Rule;
use super::super::message::Hit;
use super::{command, Site, NAMES_ONLY};
use crate::fs::sensitive::is_plain_word;
use crate::parser::shell_lex::{Command, Terminator, Word};

const FIND_EXEC: &[&str] = &["-exec", "-execdir", "-ok", "-okdir"];
const FD_EXEC: &[&str] = &["-x", "-X", "--exec", "--exec-batch"];
const FIND_NAMES: &[&str] = &["-name", "-iname", "-path", "-ipath", "-wholename"];

pub(super) fn judge(site: Site, program: &str, args: &[Word]) -> Option<Hit> {
    let find = program == "find";
    let flags = if find { FIND_EXEC } else { FD_EXEC };
    let first = args.iter().position(|word| is_one_of(word, flags))?;
    let selected = if find {
        find_selection(site, &args[..first])
    } else {
        fd_selection(site, &args[..first])
    };
    args.iter()
        .enumerate()
        .skip(first)
        .filter(|(_, word)| is_one_of(word, flags))
        .find_map(|(at, _)| {
            let run = executed(&args[at + 1..]);
            let reads = run
                .program()
                .is_some_and(|name| !NAMES_ONLY.contains(&name));
            command(site, &run).or_else(|| selected.clone().filter(|_| reads))
        })
}

fn is_one_of(word: &Word, flags: &[&str]) -> bool {
    flags.contains(&word.value.as_str())
}

/// The command after an exec flag, up to its `;` or `+`.
fn executed(args: &[Word]) -> Command {
    let words = args
        .iter()
        .take_while(|word| !matches!(word.value.as_str(), ";" | "+"))
        .cloned()
        .collect();
    Command {
        words,
        redirects: Vec::new(),
        terminator: Terminator::End,
        depth: 0,
        heredocs: Vec::new(),
        groups: Vec::new(),
        nested: 0,
    }
}

/// A sensitive starting point, or a name test not negated by `!` or `-not`.
fn find_selection(site: Site, own: &[Word]) -> Option<Hit> {
    let starts = own
        .iter()
        .take_while(|word| !word.value.starts_with(['-', '!', '(']));
    let start = starts
        .filter_map(|word| site.open(word, &word.value, Rule::Exists))
        .next();
    let directories = own
        .windows(2)
        .any(|pair| pair[0].value == "-type" && pair[1].value == "d");
    if start.is_some() || directories {
        return start;
    }
    own.iter().enumerate().find_map(|(at, word)| {
        let negated = at > 0 && is_one_of(&own[at - 1], &["!", "-not"]);
        if negated || !is_one_of(word, FIND_NAMES) {
            return None;
        }
        let path = site.judge.filter(&own.get(at + 1)?.value)?;
        Some(Hit::File { path })
    })
}

/// fd takes a regular expression, whose anchors and escapes are dropped, and
/// extensions, each judged as the glob `*.<extension>`.
fn fd_selection(site: Site, own: &[Word]) -> Option<Hit> {
    let mut words = own.iter().map(|word| word.value.as_str());
    while let Some(value) = words.next() {
        let extension = match value {
            "-e" | "--extension" => words.next(),
            _ => value
                .strip_prefix("--extension=")
                .or_else(|| value.strip_prefix("-e").filter(|glued| !glued.is_empty())),
        };
        let glob = match extension {
            Some(extension) => format!("*.{extension}"),
            None if value.starts_with('-') => continue,
            // Unanchored, an ordinary word is found in any longer name.
            None if is_plain_word(value) => continue,
            None => value.replace(['^', '$', '\\'], ""),
        };
        if let Some(path) = site.judge.filter(&glob) {
            return Some(Hit::File { path });
        }
    }
    None
}

//! `git`: the subcommands that print file contents, from the work tree or the
//! object store. Every other one records, lists or moves files.

use super::super::judge::Rule;
use super::super::message::Hit;
use super::{search, Site};
use crate::parser::shell_lex::Word;

/// Global options that take the next word as their value.
const GLOBAL_VALUES: &[&str] = &["-C", "-c", "--git-dir", "--work-tree", "--namespace"];

const PRINTS: &[&str] = &[
    "annotate", "archive", "blame", "cat-file", "diff", "difftool", "show",
];

/// Subcommands that print contents only with a patch option.
const PRINTS_PATCHES: &[&str] = &["log", "stash", "reflog"];

/// Options whose value, in the next word or glued on, is text searched for or
/// a file of orderings.
const TEXT_SHORT: &[&str] = &["-S", "-G", "-O"];
const TEXT_LONG: &[&str] = &["--grep", "--author", "--committer"];

/// Options taking their text after `=` alone: the next word is an operand.
const TEXT_JOINED: &[&str] = &["--format=", "--pretty="];

/// Options that reduce a diff to names or counts.
const SUMMARIES: &[&str] = &[
    "--name-only",
    "--name-status",
    "--numstat",
    "--quiet",
    "--shortstat",
    "--stat",
];

pub(super) fn judge(site: Site, args: &[Word]) -> Option<Hit> {
    let (subcommand, rest) = split(args)?;
    let has = |flags: &[&str]| rest.iter().any(|word| flags.contains(&word.value.as_str()));
    match subcommand {
        "grep" => search::git_grep(site, rest),
        "config" => file_option(site, rest, &["-f", "--file"]),
        _ if PRINTS.contains(&subcommand) && !has(SUMMARIES) => printed(site, rest),
        _ if PRINTS_PATCHES.contains(&subcommand) => {
            let patch = has(&["-p", "-u", "--patch"])
                || rest.iter().any(|word| word.value.starts_with("-L"));
            patch.then(|| printed(site, rest)).flatten()
        }
        "commit" | "tag" | "notes" | "merge" => file_option(site, rest, &["-F", "--file"]),
        _ => None,
    }
}

/// The subcommand and the words after it.
fn split(args: &[Word]) -> Option<(&str, &[Word])> {
    let mut at = 0;
    while let Some(word) = args.get(at) {
        let value = word.value.as_str();
        if GLOBAL_VALUES.contains(&value) {
            at += 2;
        } else if value.starts_with('-') {
            at += 1;
        } else {
            return Some((value, &args[at + 1..]));
        }
    }
    None
}

/// A pathspec that leaves files out: `:!.env`, `:^.env`, `:(exclude).env`.
pub(super) fn excluding(value: &str) -> bool {
    let long = value
        .strip_prefix(":(")
        .and_then(|rest| rest.split_once(')'))
        .is_some_and(|(magic, _)| magic.split(',').any(|word| word == "exclude"));
    long || value.starts_with(":!") || value.starts_with(":^")
}

/// A path, or the path of `<revision>:<path>`.
fn printed(site: Site, args: &[Word]) -> Option<Hit> {
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let value = word.value.as_str();
        if TEXT_SHORT.contains(&value) || TEXT_LONG.contains(&value) {
            args.next();
            continue;
        }
        if holds_text(value) || excluding(value) {
            continue;
        }
        let path = value.rsplit_once(':').map_or(value, |(_, path)| path);
        let hit = site.open(word, path, Rule::Named);
        if hit.is_some() {
            return hit;
        }
    }
    None
}

/// Whether the one word `value` is an option together with its text.
fn holds_text(value: &str) -> bool {
    let long = value
        .split_once('=')
        .is_some_and(|(name, _)| TEXT_LONG.contains(&name));
    long || TEXT_SHORT
        .iter()
        .chain(TEXT_JOINED)
        .any(|option| value.starts_with(option))
}

/// The file an option of `flags` reads, as the next word or after `=`.
fn file_option(site: Site, args: &[Word], flags: &[&str]) -> Option<Hit> {
    args.iter().enumerate().find_map(|(at, word)| {
        if flags.contains(&word.value.as_str()) {
            let value = args.get(at + 1)?;
            return site.open(value, &value.value, Rule::Exists);
        }
        let (name, value) = word.value.split_once('=')?;
        flags
            .contains(&name)
            .then(|| site.open(word, value, Rule::Exists))
            .flatten()
    })
}

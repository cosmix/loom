//! `git`: the subcommands that print file contents, from the work tree or the
//! object store. Every other one records, lists or moves files.

use std::path::{Path, PathBuf};

use super::super::judge::Rule;
use super::super::message::Hit;
use super::{search, Site};
use crate::fs::sensitive::is_plain_word;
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
    let moved = moved_to(site, &args[..args.len() - rest.len()]);
    let site = Site {
        dir: moved.as_deref().or(site.dir),
        ..site
    };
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

/// The directory `-C` names among git's `own` words, when it exists.
fn moved_to(site: Site, own: &[Word]) -> Option<PathBuf> {
    let at = own.iter().position(|word| word.value == "-C")?;
    site.judge.directory(site.dir, own.get(at + 1)?)
}

/// A pathspec that leaves files out: `:!.env`, `:^.env`, `:(exclude).env`.
pub(super) fn excluding(value: &str) -> bool {
    let long = value
        .strip_prefix(":(")
        .and_then(|rest| rest.split_once(')'))
        .is_some_and(|(magic, _)| magic.split(',').any(|word| word == "exclude"));
    long || value.starts_with(":!") || value.starts_with(":^")
}

/// The first sensitive file among the words of a command that prints files.
fn printed(site: Site, args: &[Word]) -> Option<Hit> {
    let mut args = args.iter();
    let mut paths = false;
    while let Some(word) = args.next() {
        let value = word.value.as_str();
        paths |= value == "--";
        if TEXT_SHORT.contains(&value) || TEXT_LONG.contains(&value) {
            args.next();
            continue;
        }
        if holds_text(value) || excluding(value) {
            continue;
        }
        let hit = opened(site, word, paths);
        if hit.is_some() {
            return hit;
        }
    }
    None
}

/// The sensitive file `word` has git print: a path, or the path of
/// `<revision>:<path>`. Before `--`, where `is_path` is false, a word may as
/// well be a revision, which git too takes for a path only when the file exists.
pub(super) fn opened(site: Site, word: &Word, is_path: bool) -> Option<Hit> {
    let value = word.value.as_str();
    let Some((revision, path)) = value.rsplit_once(':') else {
        let name = value.rsplit('/').next().unwrap_or(value);
        let rule = match is_path {
            true => Rule::Named,
            // With the directory unknown, a branch of that name cannot be told
            // apart.
            false if is_plain_word(name) && site.dir.is_none() => Rule::Known,
            false => Rule::Exists,
        };
        return site.open(word, value, rule);
    };
    // `:(top)path` and `:/path` start at the top like `<revision>:path`; other
    // magic does not.
    let magic = path.strip_prefix('(').and_then(|rest| rest.split_once(')'));
    let (path, from_top) = match magic {
        Some((magic, path)) => (path, magic.split(',').any(|word| word == "top")),
        None if value.starts_with('-') || path.starts_with("./") || path.starts_with("../") => {
            (path, false)
        }
        None => (path, true),
    };
    let path = match revision {
        "" => path.trim_start_matches('/'),
        _ => path,
    };
    let top = site.dir.filter(|_| from_top).and_then(top_of);
    let site = Site {
        dir: top.or(site.dir),
        ..site
    };
    site.open(word, path, Rule::Named)
}

/// The top of the work tree `dir` lies in.
fn top_of(dir: &Path) -> Option<&Path> {
    dir.ancestors().find(|dir| dir.join(".git").exists())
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

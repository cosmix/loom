//! Shell commands: which of a command's words it writes.
//!
//! A command that names a protected path is refused unless its program is known
//! only to read it.

mod code;
mod copy;
mod find;
mod git;
mod tar;

use std::path::Path;

use super::super::sensitive::shell;
use super::surfaces::{Found, Surfaces, Touch};
use super::{dashboard, files, refuse, After, Refusal};
use crate::parser::shell_lex::{parse, Command, Parsed, Word};

/// Programs that only read the files they name, beside `shell::NAMES_ONLY`.
const READERS: &[&str] = &[
    ".",
    "ack",
    "ag",
    "b2sum",
    "bat",
    "batcat",
    "cat",
    "cksum",
    "cmp",
    "colordiff",
    "column",
    "comm",
    "cut",
    "delta",
    "diff",
    "egrep",
    "fgrep",
    "fold",
    "grep",
    "head",
    "hexdump",
    "jq",
    "ldd",
    "less",
    "md5sum",
    "more",
    "nl",
    "nm",
    "objdump",
    "od",
    "pgrep",
    "pkill",
    "otool",
    "readelf",
    "rg",
    "sha1sum",
    "sha256sum",
    "shasum",
    "shellcheck",
    "source",
    "strings",
    "tac",
    "tail",
    "tr",
    "wc",
];

/// The members of `shell::NAMES_ONLY` that remove a file or change its metadata.
const CHANGERS: &[&str] = &[
    "chattr", "chgrp", "chmod", "chown", "rm", "rmdir", "touch", "unlink",
];

/// Programs that read their operands unless told to edit them in place.
const IN_PLACE: &[&str] = &["awk", "gawk", "perl", "ruby", "sed", "gsed", "yq"];

/// Programs that write a file named among their words, whatever its name.
const WRITERS: &[&str] = &[
    "cp", "dd", "gsed", "install", "ln", "mv", "perl", "rsync", "sed", "tee", "truncate",
];

/// Where a command runs.
#[derive(Clone, Copy)]
struct Site<'a> {
    surfaces: &'a Surfaces,
    dir: Option<&'a Path>,
    /// The whole command text.
    said: &'a str,
    depth: u8,
}

impl Site<'_> {
    fn reached(&self, word: &Word, text: &str, touch: Touch) -> Vec<Found> {
        let partial = !word.substitutions.is_empty();
        shell::braces(text)
            .iter()
            .flat_map(|text| self.surfaces.reached(self.dir, text, partial, touch))
            .collect()
    }

    /// The refusal of a command that does `touch` to `text`, a part of `word`,
    /// and leaves `after` in it.
    fn judge(&self, word: &Word, text: &str, touch: Touch, after: &After) -> Option<Refusal> {
        self.reached(word, text, touch)
            .into_iter()
            .find_map(|found| refuse(found, after, self.said))
    }
}

pub(super) fn judge<'d>(
    surfaces: &Surfaces,
    said: &str,
    parsed: &Parsed,
    dir: impl Fn(usize) -> Option<&'d Path>,
) -> Option<Refusal> {
    let site = Site {
        surfaces,
        dir: None,
        said,
        depth: 0,
    };
    scan(site, parsed, dir)
}

/// Whether a command names a file it certainly writes, which may be a link.
pub(super) fn writes_a_file(parsed: &Parsed) -> bool {
    parsed.commands.iter().any(|command| {
        let written = |target: &Word| {
            target.value != "/dev/null" && !target.value.bytes().all(|b| b.is_ascii_digit())
        };
        command
            .redirects
            .iter()
            .any(|r| r.op.contains('>') && r.target.as_ref().is_some_and(written))
            || command
                .program()
                .is_some_and(|name| WRITERS.contains(&name))
    })
}

fn scan<'d>(
    base: Site,
    parsed: &Parsed,
    dir: impl Fn(usize) -> Option<&'d Path>,
) -> Option<Refusal> {
    if dashboard::written(parsed) {
        return Some(Refusal::Dashboard);
    }
    parsed
        .commands
        .iter()
        .enumerate()
        .find_map(|(at, command)| {
            let site = Site {
                dir: dir(at),
                ..base
            };
            redirected(site, command).or_else(|| program(site, command))
        })
}

fn redirected(site: Site, command: &Command) -> Option<Refusal> {
    command
        .redirects
        .iter()
        .filter(|redirect| redirect.op.contains('>'))
        .find_map(|redirect| {
            let target = redirect.target.as_ref()?;
            let after = match (redirect.op, redirect.fd) {
                (">" | ">|", None | Some(1)) => printed(site, command),
                // What is there goes, whatever replaces it.
                (">" | ">|", _) => After::Text(String::new()),
                _ => After::Unknown,
            };
            site.judge(target, &target.value, Touch::WRITTEN, &after)
        })
}

/// What a command prints, when its text says so.
fn printed(site: Site, command: &Command) -> After {
    let args = command.args();
    match command.program() {
        None | Some(":" | "true") => After::Text(String::new()),
        Some("cat") => match args {
            [] => given(command),
            [file] => copy::copy_of(site, file),
            _ => After::Unknown,
        },
        Some("echo" | "printf") => match args {
            [text] if !text.expands => After::Text(text.value.clone()),
            _ => After::Unknown,
        },
        _ => After::Unknown,
    }
}

/// The one heredoc or here-string `command` reads.
fn given(command: &Command) -> After {
    let mut texts = shell::fed(command);
    match (texts.next(), texts.next()) {
        (Some(text), None) => After::Text(text.to_owned()),
        _ => After::Unknown,
    }
}

fn program(site: Site, command: &Command) -> Option<Refusal> {
    let name = command.program()?;
    let args = command.args();
    let reads = shell::NAMES_ONLY.contains(&name) && !CHANGERS.contains(&name);
    match name {
        // loom's own commands maintain these files.
        "loom" => None,
        _ if reads || READERS.contains(&name) || only_checks(name, args) => None,
        "rm" | "unlink" | "rmdir" | "shred" | "trash" => {
            let touch =
                Touch::ENTRY.holding(name == "trash" || has_flag(args, &['r', 'R'], "--recursive"));
            each(site, args, touch, &After::Text(String::new()))
        }
        "chattr" | "chgrp" | "chmod" | "chown" | "touch" => {
            let touch = Touch::NAMED.holding(has_flag(args, &['R'], "--recursive"));
            each(site, args, touch, &After::Unknown)
        }
        "cp" | "install" | "ln" | "mv" | "rsync" | "scp" => copy::judge(site, name, args),
        "tee" => {
            let appends = has_flag(args, &['a'], "--append");
            let after = if appends {
                After::Unknown
            } else {
                given(command)
            };
            each(site, args, Touch::WRITTEN, &after)
        }
        "truncate" => each(site, args, Touch::WRITTEN, &After::Text(String::new())),
        "find" | "fd" | "fdfind" => find::judge(site, name, command),
        "git" => git::judge(site, args),
        "tar" => tar::judge(site, args),
        "eval" => script(site, &shell::joined(args)),
        "apply_patch" | "applypatch" => args
            .iter()
            .map(|word| word.value.as_str())
            .chain(shell::fed(command))
            .find_map(|text| files::patch(site.surfaces, text, site.dir)),
        _ if shell::SHELLS.contains(&name) => {
            shell::fed(command).find_map(|text| script(site, text))
        }
        _ => other(site, name, command),
    }
}

/// `prettier --check`, and `python -m json.tool` without a second file to write.
fn only_checks(name: &str, args: &[Word]) -> bool {
    let given = |options: &[&str]| args.iter().any(|w| options.contains(&w.value.as_str()));
    match name {
        "prettier" => given(&["--check", "-c"]) && !given(&["--write", "-w"]),
        _ if name.starts_with("python") => match args {
            [module, tool, files @ ..] => {
                let operands = files.iter().filter(|word| !word.value.starts_with('-'));
                module.value == "-m" && tool.value == "json.tool" && operands.count() <= 1
            }
            _ => false,
        },
        _ => false,
    }
}

/// A program that edits in place, an interpreter, or one unknown here.
fn other(site: Site, name: &str, command: &Command) -> Option<Refusal> {
    let args = command.args();
    if IN_PLACE.contains(&name) {
        let edits = edits_in_place(name, args);
        let touched = || each(site, args, Touch::WRITTEN, &After::Unknown);
        return edits
            .then(touched)
            .flatten()
            .or_else(|| code::judge(site, name, command));
    }
    if shell::is_interpreter(name) {
        return code::judge(site, name, command);
    }
    // `uv run python ..`, `docker exec app sh ..`: judged as a command of its own.
    let inner = args.iter().position(|word| {
        let name = word.command_name();
        shell::is_interpreter(name) || shell::SHELLS.contains(&name)
    });
    let (own, launched) = args.split_at(inner.unwrap_or(args.len()));
    each(site, own, Touch::NAMED, &After::Unknown).or_else(|| {
        let inner = Command {
            words: launched.to_vec(),
            ..command.clone()
        };
        program(site, &inner).or_else(|| inline_script(site, &inner))
    })
}

/// The `-c` script of a launched shell. The parser reads the script of the
/// shell a command line itself names.
fn inline_script(site: Site, command: &Command) -> Option<Refusal> {
    let args = command.args();
    let shell = shell::SHELLS.contains(&command.program()?);
    let flag = args
        .iter()
        .position(|word| word.value.starts_with('-') && word.value.ends_with('c'))?;
    script(site, &args.get(flag + 1).filter(|_| shell)?.value)
}

/// The first of `args` whose path the command may not touch.
fn each(site: Site, args: &[Word], touch: Touch, after: &After) -> Option<Refusal> {
    args.iter().find_map(|word| {
        candidates(&word.value)
            .into_iter()
            .find_map(|text| site.judge(word, text, touch, after))
    })
}

/// The texts in one word that can be a path: the word, the value after `=`
/// (`of=FILE`), and the one glued to a short option (`-oFILE`).
fn candidates(value: &str) -> Vec<&str> {
    let glued = value
        .strip_prefix('-')
        .filter(|rest| !rest.starts_with('-'))
        .and_then(|rest| rest.char_indices().nth(1).map(|(at, _)| &rest[at..]));
    let assigned = value.split_once('=').map(|(_, tail)| tail);
    [Some(value), glued, assigned]
        .into_iter()
        .flatten()
        .filter(|text| !text.is_empty())
        .collect()
}

/// Whether a short option of `letters`, alone or in a cluster, or `long` is given.
fn has_flag(args: &[Word], letters: &[char], long: &str) -> bool {
    args.iter().any(|word| {
        let cluster = word
            .value
            .strip_prefix('-')
            .filter(|rest| !rest.starts_with('-'));
        word.value == long || cluster.is_some_and(|cluster| cluster.contains(letters))
    })
}

fn edits_in_place(name: &str, args: &[Word]) -> bool {
    args.iter().any(|word| {
        let value = word.value.as_str();
        if value.starts_with("--in-place") || value == "--inplace" {
            return true;
        }
        match name {
            "awk" | "gawk" => value == "inplace" || value == "-iinplace",
            // The letters before a script or a module name: `-pi`, `-i.bak`.
            _ => value.strip_prefix('-').is_some_and(|cluster| {
                let valued = match name {
                    "perl" => "eEfMmI",
                    "ruby" => "eErI",
                    _ => "ef",
                };
                cluster
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() && !valued.contains(*c))
                    .any(|c| c == 'i')
            }),
        }
    })
}

/// Judge `text` as a shell script; one that changes directory leaves its
/// relative paths unknown.
fn script(site: Site, text: &str) -> Option<Refusal> {
    if site.depth >= shell::MAX_SCRIPT_DEPTH {
        return None;
    }
    let parsed = parse(text).ok()?;
    let moves = parsed.has_plain_word(|word| matches!(word, "cd" | "pushd" | "popd"));
    let dir = site.dir.filter(|_| !moves);
    let inner = Site {
        depth: site.depth + 1,
        ..site
    };
    scan(inner, &parsed, |_| dir)
}

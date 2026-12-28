//! Shell commands: which of a command's words it opens.

mod clients;
mod code;
mod find;
mod git;
mod operands;
mod search;
mod walks;

use std::path::Path;

use super::judge::{Judge, Rule};
use super::message::Hit;
use super::tools;
use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::{parse, Command, Parsed, Redirect, Word};

/// Commands that see a file's name or metadata, print their own words, or
/// remove a file: none of them delivers its contents.
pub(in crate::hooks::guard::files) const NAMES_ONLY: &[&str] = &[
    ":", "[", "[[", "alias", "basename", "break", "case", "cd", "chattr", "chgrp", "chmod",
    "chown", "continue", "declare", "dirname", "du", "echo", "exa", "exit", "export", "eza",
    "false", "file", "for", "function", "kill", "let", "ll", "local", "ls", "mkdir", "popd",
    "printf", "pushd", "pwd", "readlink", "readonly", "realpath", "return", "rm", "rmdir",
    "select", "set", "shift", "sleep", "stat", "test", "touch", "trap", "tree", "true", "type",
    "typeset", "unlink", "unset", "wait", "which",
];

const COPIERS: &[&str] = &["cp", "mv", "ln", "install", "rsync", "scp"];
pub(in crate::hooks::guard::files) const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh"];

/// Programs whose `run`/`exec` subcommand runs the rest of their words.
const RUNNERS: &[&str] = &["uv", "poetry", "pipenv", "pdm", "bundle"];

/// How deep scripts fed to a shell inside one another are followed.
pub(in crate::hooks::guard::files) const MAX_SCRIPT_DEPTH: u8 = 4;

/// Where a command runs.
#[derive(Clone, Copy)]
struct Site<'a> {
    judge: &'a Judge,
    ctx: &'a Context<'a>,
    dir: Option<&'a Path>,
    /// The command reads another one's output or a file on its standard input.
    piped: bool,
    depth: u8,
}

impl Site<'_> {
    fn open(&self, word: &Word, text: &str, rule: Rule) -> Option<Hit> {
        self.judge
            .word(self.dir, word, text, rule)
            .map(|path| Hit::File { path })
    }
}

/// The first refusal among the parsed commands; `dir` gives the directory of
/// each, `None` where it is unknown.
pub(super) fn judge<'d>(
    judge: &Judge,
    ctx: &Context,
    parsed: &Parsed,
    dir: impl Fn(usize) -> Option<&'d Path>,
) -> Option<Hit> {
    let site = Site {
        judge,
        ctx,
        dir: None,
        piped: false,
        depth: 0,
    };
    scan(site, parsed, dir)
}

/// Judge `parsed` run from `base`, each command in the directory `dir` gives it.
fn scan<'d>(base: Site, parsed: &Parsed, dir: impl Fn(usize) -> Option<&'d Path>) -> Option<Hit> {
    let mut piped = false;
    parsed
        .commands
        .iter()
        .enumerate()
        .find_map(|(at, command)| {
            let site = Site {
                dir: dir(at),
                piped: piped || reads_file(command),
                ..base
            };
            piped = command.terminator.is_pipe();
            self::command(site, command)
        })
}

/// Whether a redirect gives `command` its input.
fn reads_file(command: &Command) -> bool {
    let mut redirects = command.redirects.iter();
    redirects.any(|redirect| redirect.op.starts_with('<'))
}

fn command(site: Site, command: &Command) -> Option<Hit> {
    if changes_guard_settings(site, command) {
        return Some(Hit::AllowList);
    }
    command
        .redirects
        .iter()
        .find_map(|redirect| redirected(site, redirect))
        .or_else(|| program(site, command))
}

/// Programs that run a command line in a terminal of its own.
const TERMINALS: &[&str] = &["expect", "screen", "script", "tmux", "unbuffer"];

/// Whether `command` names one of the user's guard settings to `loom config`,
/// or opens that command's editor, which reaches them all.
fn changes_guard_settings(site: Site, command: &Command) -> bool {
    let args = command.args();
    let loom = command.invokes("loom")
        || command
            .effective()
            .first()
            .is_some_and(|word| word.value.contains("LOOM_BIN"));
    if command
        .program()
        .is_some_and(|name| TERMINALS.contains(&name))
    {
        let line = joined(args).to_lowercase();
        return line
            .split_once("loom config")
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with('-') || names_guards(rest));
    }
    let mut operands = args.iter().filter(|word| !word.value.starts_with('-'));
    if !loom || operands.next().is_none_or(|word| word.value != "config") {
        return false;
    }
    let hidden = |word: &Word| word.expands && word.value.contains('$');
    let prints = command.terminator.is_pipe() || command.redirects.iter().any(|r| r.op == ">");
    args.iter().any(|word| names_guards(&word.value))
        || (args.iter().any(hidden) && names_guards(site.ctx.command().unwrap_or("")))
        || (args.len() == 1 && !prints)
}

fn names_guards(text: &str) -> bool {
    let text = text.to_lowercase();
    text.contains("sensitive_files")
        || text
            .split(|c: char| c.is_whitespace() || "='\";".contains(c))
            .any(|word| word.trim_start_matches("-k").starts_with("guard."))
}

/// A heredoc's marker and a here-string's text name no file.
fn redirected(site: Site, redirect: &Redirect) -> Option<Hit> {
    let target = redirect.target.as_ref()?;
    if redirect.op.starts_with("<<") {
        return None;
    }
    site.open(target, &target.value, Rule::Exists)
}

fn program(site: Site, command: &Command) -> Option<Hit> {
    let name = command.program()?;
    let args = command.args();
    let clients::Handed { kept, launched } = clients::handed(name, args);
    if !launched.is_empty() {
        let inner = Command {
            words: launched,
            ..command.clone()
        };
        return operands::opened(site, &kept).or_else(|| launched_command(site, &inner));
    }
    match name {
        _ if NAMES_ONLY.contains(&name) => None,
        "find" | "fd" | "fdfind" => find::judge(site, name, args),
        "git" => git::judge(site, args),
        "eval" => script(site, &joined(args)),
        "apply_patch" | "applypatch" => args
            .iter()
            .map(|word| word.value.as_str())
            .chain(fed(command))
            .find_map(|text| tools::patch(site.judge, text, site.dir)),
        _ if COPIERS.contains(&name) => operands::copied(site, &kept),
        _ if search::handles(name) => search::judge(site, name, args),
        _ if RUNNERS.contains(&name) && runs_command(args) => {
            launched_command(site, &tail(command, 1))
        }
        _ => operands::opened(site, &kept).or_else(|| read_as_code(site, name, command)),
    }
}

/// A command another program runs. The parser splices the `-c` script of the
/// shell the command line names, so a launched shell's is read here.
fn launched_command(site: Site, command: &Command) -> Option<Hit> {
    let inline = || {
        let args = command.args();
        let shell = SHELLS.contains(&command.program()?);
        let flag = args
            .iter()
            .position(|word| word.value.starts_with('-') && word.value.ends_with('c'))?;
        script(site, &args.get(flag + 1).filter(|_| shell)?.value)
    };
    self::command(site, command).or_else(inline)
}

/// A script or program text a shell or interpreter takes from its own words or
/// from its standard input.
fn read_as_code(site: Site, name: &str, command: &Command) -> Option<Hit> {
    let args = command.args();
    let shell = SHELLS.contains(&name);
    if !shell && !code::is_interpreter(name) {
        return None;
    }
    // With a script file or code among its words, the input is that program's data.
    let from_stdin = args
        .iter()
        .all(|word| word.value.starts_with('-') || word.value == "run");
    if from_stdin {
        return fed(command).find_map(|text| {
            if shell {
                script(site, text)
            } else {
                code::judge(site, text)
            }
        });
    }
    (!shell).then(|| code::arguments(site, args)).flatten()
}

/// The heredoc bodies and here-strings of `command`.
pub(in crate::hooks::guard::files) fn fed(command: &Command) -> impl Iterator<Item = &str> {
    let strings = command
        .redirects
        .iter()
        .filter(|redirect| redirect.op == "<<<")
        .filter_map(|redirect| Some(redirect.target.as_ref()?.value.as_str()));
    command
        .heredocs
        .iter()
        .map(|heredoc| heredoc.body.as_str())
        .chain(strings)
}

/// Judge `text` as a shell script. One that changes directory is judged by
/// names alone, and one that does not parse is let through: the call's own
/// command did parse.
fn script(site: Site, text: &str) -> Option<Hit> {
    if site.depth >= MAX_SCRIPT_DEPTH {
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

pub(in crate::hooks::guard::files) fn joined(args: &[Word]) -> String {
    let words: Vec<&str> = args.iter().map(|word| word.value.as_str()).collect();
    words.join(" ")
}

pub(in crate::hooks::guard::files) fn is_interpreter(program: &str) -> bool {
    code::is_interpreter(program)
}

fn runs_command(args: &[Word]) -> bool {
    args.first()
        .is_some_and(|word| matches!(word.value.as_str(), "run" | "exec"))
}

/// The command `command` runs from its arguments after the first `skip` and
/// the options that follow them, with the same input.
fn tail(command: &Command, skip: usize) -> Command {
    let words = command
        .args()
        .iter()
        .skip(skip)
        .skip_while(|word| word.value.starts_with('-'))
        .cloned()
        .collect();
    Command {
        words,
        ..command.clone()
    }
}

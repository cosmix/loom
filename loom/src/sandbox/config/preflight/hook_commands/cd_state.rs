//! Which shell state leaves a later `cd` leading somewhere no literal names:
//! `HOME` and `CDPATH`, aliases, disabled builtins, `DEBUG` traps, the options
//! that change how `cd` reads its operand, and sourced files a session wrote.

use super::paths::{expand, known_path_expansion};
use super::session_cwd::HookCwd;
use super::{resolved, HookScan, WritableRoots};
use crate::parser::shell_lex::Word;

/// Builtins that set or remove the variables named in their arguments.
const VARIABLE_BUILTINS: [&str; 11] = [
    "export",
    "declare",
    "typeset",
    "readonly",
    "local",
    "read",
    "unset",
    "getopts",
    "let",
    "mapfile",
    "readarray",
];

/// `shopt` options that change where `cd` goes or what its name runs.
const CD_OPTIONS: [&str; 6] = [
    "cdable_vars",
    "cdspell",
    "autocd",
    "expand_aliases",
    "lastpipe",
    "physical",
];

/// Whether this command changes what a later `cd` does. `assignments` are the
/// words in front of the program, `words` the program and its arguments.
pub(super) fn redirects_cd(
    assignments: &[&Word],
    words: &[&Word],
    cwd: &HookCwd,
    scan: &HookScan<'_>,
    roots: &WritableRoots,
) -> bool {
    let assigned = assignments
        .iter()
        .any(|word| matches!(word.assignment_name(), Some("HOME" | "CDPATH")));
    let written = assignments.iter().chain(words).any(|w| defaults_one(w));
    assigned || written || command_redirects(words, cwd, scan, roots)
}

fn command_redirects(
    words: &[&Word],
    cwd: &HookCwd,
    scan: &HookScan<'_>,
    roots: &WritableRoots,
) -> bool {
    let Some((program, mut args)) = words.split_first() else {
        return false;
    };
    let mut name = program.value.as_str();
    // `HOME+=x` and `HOME[0]=x` lex as programs.
    if name.contains('=') && names_variable(name) {
        return true;
    }
    while matches!(name, "command" | "builtin") {
        let Some(at) = args.iter().position(|w| !w.value.starts_with('-')) else {
            return false;
        };
        (name, args) = (args[at].value.as_str(), &args[at + 1..]);
    }
    match name {
        "alias" | "enable" => true,
        "trap" => mentions(args) || args.iter().skip(1).any(|w| w.expands),
        "eval" => mentions(args),
        "source" | "." => args
            .iter()
            .find(|w| w.value != "--")
            .is_some_and(|file| is_session_code(file, cwd, scan, roots)),
        "shopt" => args
            .iter()
            .any(|w| w.expands || CD_OPTIONS.contains(&w.value.as_str())),
        // `-P` makes `cd` follow a link before it applies `..`.
        "set" => args.iter().any(|w| {
            let value = w.value.as_str();
            value == "physical" || (value.starts_with('-') && value.contains('P'))
        }),
        "printf" => {
            args.iter()
                .enumerate()
                .any(|(index, word)| match word.value.strip_prefix("-v") {
                    Some("") => args.get(index + 1).is_some_and(|w| sets_variable(w)),
                    Some(attached) => names_variable(attached),
                    None => false,
                })
        }
        // Only `-p` names a variable; its other operands are process ids.
        "wait" => args.iter().any(|w| names_variable(&w.value)),
        _ => VARIABLE_BUILTINS.contains(&name) && args.iter().any(|w| sets_variable(w)),
    }
}

/// Whether `word` may name `HOME` or `CDPATH` to a builtin that sets variables:
/// literally, or through a name only the shell can work out. A computed value
/// under a literal name (`A=$(date)`) names nothing.
fn sets_variable(word: &Word) -> bool {
    let value = word.value.as_str();
    let substituted = !word.substitutions.is_empty();
    let split = value.split_once('=');
    let name = split.map_or(value, |(name, _)| name);
    let unnamed = word.assignment_name().is_none()
        && (word.expands || substituted)
        && (name.contains(['$', '`']) || (substituted && split.is_none()));
    let attached = value.strip_prefix('-').and_then(|rest| rest.get(1..));
    unnamed || names_variable(value) || attached.is_some_and(names_variable)
}

fn names_variable(text: &str) -> bool {
    text.split(['=', '+', '['])
        .any(|part| matches!(part, "HOME" | "CDPATH"))
}

/// `${HOME:=x}` and its like assign as they expand, whatever the program.
fn defaults_one(word: &Word) -> bool {
    ["{HOME=", "{HOME:=", "{CDPATH=", "{CDPATH:="]
        .iter()
        .any(|form| word.expands && word.value.contains(form))
}

/// Whether shell code held in an `eval` or `trap` argument names such state.
fn mentions(args: &[&Word]) -> bool {
    args.iter()
        .flat_map(|w| {
            w.value
                .split(|c: char| c.is_whitespace() || ";&|".contains(c))
        })
        .any(|token| {
            matches!(token, "alias" | "enable")
                || token.eq_ignore_ascii_case("DEBUG")
                || token.starts_with("HOME=")
                || token.starts_with("CDPATH=")
        })
}

/// Whether `source file` runs a file a session could have written, which can
/// redefine `cd`. A file only the shell can name is left to the warning.
fn is_session_code(file: &Word, cwd: &HookCwd, scan: &HookScan<'_>, roots: &WritableRoots) -> bool {
    let value = file.value.as_str();
    let under_pwd = value
        .strip_prefix("$PWD/")
        .or_else(|| value.strip_prefix("${PWD}/"));
    let dynamic = !file.substitutions.is_empty() || (file.expands && !known_path_expansion(file));
    if dynamic && under_pwd.is_none() {
        return false;
    }
    let mut path = expand(under_pwd.unwrap_or(value), scan);
    if !path.is_absolute() {
        let Some(directory) = cwd.directory(scan.repo_root) else {
            return true;
        };
        path = directory.join(path);
    }
    roots.containing(&resolved(&path)).is_some()
}

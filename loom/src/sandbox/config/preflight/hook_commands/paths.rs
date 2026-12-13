//! Where a hook command's words point, and the one rule over what it passes: no
//! argument or environment value may resolve inside a writable root, whatever
//! the program, because the program can run or load what it is given.

use std::path::{Path, PathBuf};

use super::super::exec_wrappers::{is_shell, runs_inline_code, Reason};
use super::super::{find_executable, resolved, WritableRoots};
use super::session_cwd::HookCwd;
use super::{HookScan, PATH_ADVICE};
use crate::parser::shell_lex::Word;

pub(super) fn locate_word(
    word: &Word,
    scan: &HookScan<'_>,
    cwd: &HookCwd,
    program: bool,
) -> Result<PathBuf, Reason> {
    if !word.substitutions.is_empty() || (word.expands && !known_path_expansion(word)) {
        return Err("dynamic executable or script path".into());
    }
    if !word.expands && word.value.starts_with('$') {
        return Err("literal dollar-prefixed path cannot be verified".into());
    }
    if word.quoted && word.value.starts_with('~') {
        return Err("quoted tilde path cannot be verified".into());
    }
    if has_unquoted_pattern(&word.raw) {
        return Err("shell pattern in executable or script path".into());
    }
    if matches!(path_parts(&word.value).0, "~" | "$HOME" | "${HOME}") && scan.home.is_none() {
        return Err("home directory is unavailable".into());
    }
    locate(&word.value, scan, cwd, program)
}

/// Whether `raw`, as written, holds a character the shell expands as a pattern.
/// A quoted or escaped one is literal, which is how Loom's own registrations
/// spell a hooks directory that holds one.
pub(super) fn has_unquoted_pattern(raw: &str) -> bool {
    let mut chars = raw.chars();
    let mut quote = None;
    let mut previous = ' ';
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('"'), '\\') | (None, '\\') => {
                chars.next();
            }
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '*' | '?' | '[') => return true,
            (None, '{') if previous != '$' => return true,
            (None, _) => {}
        }
        previous = c;
    }
    false
}

pub(super) fn known_path_expansion(word: &Word) -> bool {
    matches!(
        path_parts(&word.value).0,
        "$HOME" | "${HOME}" | "$CLAUDE_PROJECT_DIR" | "${CLAUDE_PROJECT_DIR}"
    ) && word.value.matches('$').count() == 1
}

fn path_parts(word: &str) -> (&str, &str) {
    word.split_once('/').unwrap_or((word, ""))
}

/// Where `word` points: expanded against the home directory and the project,
/// a relative path read from the tracked directory, and a bare program name
/// found on PATH.
fn locate(
    word: &str,
    scan: &HookScan<'_>,
    cwd: &HookCwd,
    program: bool,
) -> Result<PathBuf, Reason> {
    let path = expand(word, scan);
    if path.is_absolute() {
        Ok(path)
    } else if program && !word.contains('/') {
        find_executable(word, scan.path).ok_or_else(|| "executable was not found on PATH".into())
    } else {
        match cwd.directory(scan.repo_root) {
            Some(directory) => Ok(directory.join(path)),
            None => Err(unfollowed(word, &path, scan)),
        }
    }
}

/// The reason for a relative program or script in a directory loom cannot
/// follow. That directory may be the session's: a file the word names there is
/// refused when a session could replace it.
fn unfollowed(word: &str, path: &Path, scan: &HookScan<'_>) -> Reason {
    let local = scan.repo_root.join(path);
    if local.is_file() {
        let target = resolved(&local);
        let roots = WritableRoots::new(scan.writable_roots);
        let parent = local.parent().map(resolved);
        let root = roots
            .containing(&target)
            .or_else(|| roots.containing(&parent?));
        if let Some(root) = root {
            let what = format!("relative path `{word}`, read from the session directory,");
            return under_root(&what, &target, root);
        }
    }
    unknown_directory(word)
}

fn unknown_directory(word: &str) -> Reason {
    format!("relative path `{word}` is read from a directory loom cannot follow").into()
}

/// Expand a home or project directory on its own or as a path prefix.
pub(super) fn expand(word: &str, scan: &HookScan<'_>) -> PathBuf {
    let (prefix, rest) = path_parts(word);
    let base = match prefix {
        "~" | "$HOME" | "${HOME}" => scan.home,
        "$CLAUDE_PROJECT_DIR" | "${CLAUDE_PROJECT_DIR}" => Some(scan.repo_root),
        _ => None,
    };
    match base {
        Some(base) if rest.is_empty() => base.to_path_buf(),
        // A repeated slash must not make join discard the base.
        Some(base) => base.join(rest.trim_start_matches('/')),
        None => PathBuf::from(word),
    }
}

/// Refuse a program's own arguments when one resolves inside a writable root.
/// `targets` are already judged as what the command runs, with their own
/// wording. Inline shell code after `-c` is judged as the commands it holds.
/// A word that cannot be placed does not end the search for one that can; a
/// proven reason ends it, so an earlier unverified one cannot hide it.
pub(super) fn check_argument_paths(
    args: &[&Word],
    family: Option<&str>,
    targets: &[PathBuf],
    scan: &HookScan<'_>,
    cwd: &HookCwd,
) -> Result<(), Reason> {
    let roots = WritableRoots::new(scan.writable_roots);
    let shell = family.filter(|family| is_shell(family));
    let is_code = |index: usize| {
        index > 0 && shell.is_some_and(|shell| runs_inline_code(shell, &args[index - 1].value))
    };
    let mut unplaced = None;
    for (_, word) in args
        .iter()
        .enumerate()
        .filter(|(index, _)| !is_code(*index))
    {
        for segment in argument_segments(&word.value) {
            let path = match named_path(segment, false, scan, cwd) {
                Ok(Some(path)) => resolved(&path),
                Ok(None) => continue,
                Err(reason) if reason.is_proven() => return Err(reason),
                Err(reason) => {
                    unplaced.get_or_insert(reason);
                    continue;
                }
            };
            let Some(root) = roots.containing(&path) else {
                continue;
            };
            if !targets.iter().any(|target| resolved(target) == path) {
                return Err(under_root(
                    &format!("argument `{}`", word.value),
                    &path,
                    root,
                ));
            }
        }
    }
    unplaced.map_or(Ok(()), Err)
}

/// Refuse an environment assignment whose value resolves inside a writable
/// root: `BASH_ENV`, `LD_PRELOAD`, `PYTHONPATH` and their like load from it.
pub(super) fn check_assignment_path(
    word: &Word,
    scan: &HookScan<'_>,
    cwd: &HookCwd,
) -> Result<(), Reason> {
    let roots = WritableRoots::new(scan.writable_roots);
    let value = word.value.split_once('=').map_or("", |(_, value)| value);
    // `NODE_ENV=test` is a word even where `test/` exists.
    let path_bearing = word.assignment_name().is_some_and(names_directories);
    let mut unplaced = None;
    for segment in value.split(SEPARATORS).filter(|part| !part.is_empty()) {
        let directories = path_bearing || segment.starts_with('.');
        let path = match named_path(segment, directories, scan, cwd) {
            Ok(Some(path)) => resolved(&path),
            Ok(None) => continue,
            Err(reason) if reason.is_proven() => return Err(reason),
            Err(reason) => {
                unplaced.get_or_insert(reason);
                continue;
            }
        };
        if let Some(root) = roots.containing(&path) {
            return Err(under_root(
                &format!("assignment `{}`", word.value),
                &path,
                root,
            ));
        }
    }
    unplaced.map_or(Ok(()), Err)
}

fn under_root(what: &str, path: &Path, root: &Path) -> Reason {
    Reason::writable(format!(
        "{what} resolves to {}, under the session-writable root {}, and a session could replace \
         what it loads. Move it outside every writable root. {PATH_ADVICE}",
        path.display(),
        root.display()
    ))
}

/// The endings of variable names whose value is a directory something loads
/// from: `PATH`, `PYTHONHOME`, `PERL5LIB`, `ZDOTDIR` and their like.
const DIRECTORY_NAMES: [&str; 8] = [
    "PATH", "DIR", "DIRS", "HOME", "LIB", "PREFIX", "CONFIG", "USERBASE",
];

fn names_directories(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    DIRECTORY_NAMES.iter().any(|end| name.ends_with(end))
}

/// What separates the paths of a search list or a list-valued option.
const SEPARATORS: [char; 2] = [':', ','];

/// The parts of an argument that can name a path: an option's value (`--x=v`,
/// `-Xv`), and for any other word the whole of it and what follows an `=`
/// (`if=/path`), each split as a list.
fn argument_segments(value: &str) -> impl Iterator<Item = &str> {
    let after_equals = value.split_once('=').map(|(_, rest)| rest);
    let (whole, part) = match value.strip_prefix('-') {
        Some(rest) if rest.starts_with('-') => (None, after_equals),
        Some(_) => (None, after_equals.or_else(|| value.get(2..))),
        None => (Some(value), after_equals),
    };
    [whole, part]
        .into_iter()
        .flatten()
        .flat_map(|text| text.split(SEPARATORS))
        .filter(|segment| !segment.is_empty())
}

/// The path `segment` names, if it names one. Absolute, home- or project-rooted
/// and `./`-style words always do. Any other word is ordinary text (`5`,
/// `America/New_York`, a subcommand) unless the tracked directory holds it, or
/// PATH finds it as a program. A bare word may name a directory only with
/// `directories`; otherwise it must name a file, so a subcommand or a value
/// that shares a directory's name stays text.
fn named_path(
    segment: &str,
    directories: bool,
    scan: &HookScan<'_>,
    cwd: &HookCwd,
) -> Result<Option<PathBuf>, Reason> {
    let path = expand(segment, scan);
    if path.is_absolute() {
        return Ok(Some(path));
    }
    let dotted =
        matches!(segment, "." | "..") || segment.starts_with("./") || segment.starts_with("../");
    let bare = !segment.contains('/');
    let on_path = || bare.then(|| find_executable(segment, scan.path)).flatten();
    let Some(directory) = cwd.directory(scan.repo_root) else {
        return if dotted || !bare || scan.repo_root.join(&path).is_file() {
            Err(unfollowed(segment, &path, scan))
        } else {
            Ok(on_path())
        };
    };
    let joined = directory.join(&path);
    if dotted {
        return Ok(Some(joined));
    }
    let metadata = std::fs::symlink_metadata(&joined).ok();
    if metadata.is_some_and(|meta| directories || !bare || !meta.is_dir()) {
        return Ok(Some(joined));
    }
    Ok(on_path())
}

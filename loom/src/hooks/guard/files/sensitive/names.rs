//! What a glob or a brace list can name, judged from its text.

use glob::{MatchOptions, Pattern};

use crate::fs::sensitive::{in_env_family, is_sensitive_name};

/// Sensitive names a glob is tried against.
const PROBES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.development",
    ".env.production",
    ".env.staging",
    ".env.test",
    ".envrc",
    ".dev.vars",
    "id_rsa",
    "id_ed25519",
];

/// Everyday names. A glob matching one of them is a general one (`*`, `.*`,
/// `id_*`), so its text says nothing about a sensitive file.
const ORDINARY: &[&str] = &[
    "main.rs",
    "README.md",
    ".gitignore",
    ".eslintrc",
    "id_map.rs",
    "environment.ts",
];

/// The most words one brace list expands to; the rest stays unexpanded.
const MAX_ALTERNATIVES: usize = 64;

/// Whose glob it is: a shell's `*` skips a leading dot, a search tool's does not.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    Shell,
    Search,
}

impl Dialect {
    fn options(self) -> MatchOptions {
        MatchOptions {
            case_sensitive: true,
            require_literal_separator: true,
            require_literal_leading_dot: self == Dialect::Shell,
        }
    }
}

pub(super) fn has_glob(text: &str) -> bool {
    text.contains(['*', '?', '['])
}

/// `text` split into its directory part, with the trailing slash, and its name.
pub(super) fn split_name(text: &str) -> (&str, &str) {
    text.rfind('/')
        .map_or(("", text), |slash| text.split_at(slash + 1))
}

/// The sensitive names the glob `name` is written for; empty for a general
/// glob. A glob ending in a sensitive extension (`*.pem`) names itself.
pub(super) fn targets(name: &str, dialect: Dialect) -> Vec<&str> {
    // Under the name rule `.env.example*` is an env file, its suffix being no
    // template's, so a glob of that family is judged by the probes alone.
    if is_sensitive_name(name) && !in_env_family(name) {
        return vec![name];
    }
    let Ok(pattern) = Pattern::new(name) else {
        return Vec::new();
    };
    let options = dialect.options();
    if ORDINARY.iter().any(|n| pattern.matches_with(n, options)) {
        return Vec::new();
    }
    PROBES
        .iter()
        .copied()
        .filter(|probe| pattern.matches_with(probe, options))
        .collect()
}

/// The shell glob `name`, one path component or several, as a pattern. Without
/// `globstar` a shell reads `**` as `*`, which `glob` would recurse on or refuse.
pub(super) fn shell_pattern(glob: &str) -> Option<Pattern> {
    let mut glob = glob.to_owned();
    while glob.contains("**") {
        glob = glob.replace("**", "*");
    }
    Pattern::new(&glob).ok()
}

/// Whether the shell pattern `pattern` matches `text`.
pub(super) fn shell_matches(pattern: &Pattern, text: &str) -> bool {
    pattern.matches_with(text, Dialect::Shell.options())
}

/// Which part of a file's path a search glob is held against.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// The file's name alone, as `grep --include` and `--exclude`.
    Name,
    /// A directory above the file, as `grep --exclude-dir`.
    Directory,
    /// Either, or the whole path below the root when the glob holds a slash, as
    /// a ripgrep glob.
    Any,
}

/// Whether the search glob `glob` selects the file at `relative`, a path below
/// the searched root.
pub(super) fn selects_path(glob: &str, relative: &str, scope: Scope) -> bool {
    braces(glob).iter().any(|glob| {
        // Before one name `**/` says nothing; before a path it frees it from
        // the root.
        let bare = glob.trim_start_matches("**/");
        let path = bare.trim_end_matches("/**").trim_end_matches('/');
        let glob = if path.contains('/') { glob } else { bare };
        let below = glob.strip_suffix("/**").or_else(|| glob.strip_suffix('/'));
        let scope = match (below, scope) {
            (Some(_), Scope::Any) => Scope::Directory,
            _ => scope,
        };
        let Ok(pattern) = Pattern::new(below.unwrap_or(glob).trim_start_matches('/')) else {
            return false;
        };
        let matches = |text: &str| pattern.matches_with(text, Dialect::Search.options());
        let anchored = pattern.as_str().contains('/');
        let (parents, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        let file = || matches(if anchored { relative } else { name });
        let directory = || {
            let mut prefix = String::new();
            parents
                .split('/')
                .filter(|part| !part.is_empty())
                .any(|part| {
                    prefix = format!("{prefix}{}{part}", if prefix.is_empty() { "" } else { "/" });
                    matches(if anchored { &prefix } else { part })
                })
        };
        match scope {
            Scope::Name => file(),
            Scope::Directory => directory(),
            Scope::Any => file() || directory(),
        }
    })
}

/// The single globs of a search filter, a list separated by blanks or commas
/// whose brace lists are expanded.
pub(super) fn split_globs(globs: &str) -> impl Iterator<Item = String> + '_ {
    globs
        .split_whitespace()
        .flat_map(braces)
        .flat_map(|glob| glob.split(',').map(str::to_owned).collect::<Vec<_>>())
        .filter(|glob| !glob.is_empty())
}

/// The words the brace lists in `text` expand to, innermost list first.
pub(super) fn braces(text: &str) -> Vec<String> {
    let mut done = Vec::new();
    let mut open = vec![text.to_owned()];
    while let Some(next) = open.pop() {
        // Counted before the list is expanded: each item copies the word.
        let room = MAX_ALTERNATIVES.saturating_sub(done.len() + open.len());
        match brace_list(&next) {
            Some((start, end)) if next[start + 1..end].split(',').count() <= room => {
                let (before, after) = (&next[..start], &next[end + 1..]);
                open.extend(
                    next[start + 1..end]
                        .split(',')
                        .map(|item| format!("{before}{item}{after}")),
                );
            }
            _ => done.push(next),
        }
    }
    done
}

/// The byte positions of the braces around the first innermost list. Braces
/// without a comma (`{}`) and those of `${NAME}` are no list.
fn brace_list(text: &str) -> Option<(usize, usize)> {
    text.match_indices('}').find_map(|(end, _)| {
        let start = text[..end].rfind('{')?;
        let list = text[start + 1..end].contains(',') && !text[..start].ends_with('$');
        list.then_some((start, end))
    })
}

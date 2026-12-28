//! The options that leave the files a search was refused over out of it.

use std::path::Path;

use super::super::judge::Judge;
use super::super::names::{selects_path, Scope};

/// The most files a refusal lists by name.
const SHOWN: usize = 8;

/// One thing to leave out of a search.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) enum Left {
    /// Every file whose name matches this glob.
    Name(String),
    /// The directory at this path below the searched root, as a glob.
    Directory(String),
}

impl Left {
    /// As a ripgrep glob, without its `!`.
    pub(in super::super) fn glob(&self) -> String {
        match self {
            Left::Name(name) => name.clone(),
            Left::Directory(path) => format!("**/{path}/**"),
        }
    }

    /// The option of `program`, for a shell.
    pub(in super::super) fn option(&self, program: &str) -> String {
        let quoted = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
        let last = |path: &str| quoted(path.rsplit('/').next().unwrap_or(path));
        match (program, self) {
            ("rg", _) => format!("-g {}", quoted(&format!("!{}", self.glob()))),
            ("ag", Left::Name(text) | Left::Directory(text)) => format!("--ignore {}", last(text)),
            (_, Left::Name(name)) => format!("--exclude={}", quoted(name)),
            (_, Left::Directory(path)) => format!("--exclude-dir={}", last(path)),
        }
    }
}

/// What a search of `root` leaves out to read none of `names`: a closed
/// directory as a whole, the files of one extra glob by that glob, any other
/// file by its name.
pub(in super::super) fn exclusions(judge: &Judge, root: &Path, names: &[String]) -> Vec<Left> {
    let mut found: Vec<Left> = Vec::new();
    for name in names {
        let left = match closed_directory(judge, root, name) {
            Some(directory) => Left::Directory(literal(directory)),
            None => Left::Name(name_glob(judge, root, name)),
        };
        if !found.contains(&left) {
            found.push(left);
        }
    }
    found
}

/// The topmost closed directory above the file `name`, by its path below `root`.
fn closed_directory<'n>(judge: &Judge, root: &Path, name: &'n str) -> Option<&'n str> {
    name.match_indices('/')
        .map(|(at, _)| &name[..at])
        .find(|above| !above.is_empty() && judge.closes_directory(&root.join(above)))
}

fn name_glob(judge: &Judge, root: &Path, name: &str) -> String {
    // The lists ignore case and a search does not.
    judge
        .policy()
        .extra_name_glob(&root.join(name))
        .filter(|glob| selects_path(glob, name, Scope::Name))
        .map_or_else(
            || literal(name.rsplit('/').next().unwrap_or(name)),
            str::to_owned,
        )
}

/// `text` as a glob for itself. What would split or expand a list of globs
/// becomes `?`.
fn literal(text: &str) -> String {
    let mut glob = String::new();
    for c in text.chars() {
        match c {
            '*' | '?' | '[' => glob.extend(['[', c, ']']),
            '{' | '}' | ',' => glob.push('?'),
            c if c.is_whitespace() => glob.push('?'),
            c => glob.push(c),
        }
    }
    glob
}

/// The files a refusal names: a closed directory in place of its own.
pub(in super::super) fn shown(judge: &Judge, root: &Path, names: &[String]) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for name in names {
        let text =
            closed_directory(judge, root, name).map_or(name.clone(), |dir| format!("{dir}/"));
        if !shown.contains(&text) {
            shown.push(text);
        }
    }
    if shown.len() > SHOWN {
        let more = shown.len() - SHOWN;
        shown.truncate(SHOWN);
        shown.push(format!("{more} more"));
    }
    shown
}

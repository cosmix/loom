//! Whether one path, word or glob reaches a sensitive file.

use std::cell::OnceCell;
use std::fs;
use std::path::{Path, PathBuf};

use super::names::{self, Dialect};
use crate::fs::lexical::normalize_lexically;
use crate::fs::sensitive::{is_plain_word, is_system_target, SensitiveFiles};
use crate::parser::shell_lex::Word;

/// What makes a word that names a sensitive file a refusal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// The file exists. A word whose path cannot be resolved counts by its name.
    Exists,
    /// The file certainly exists: a copy's destination may be a new file.
    Known,
    /// The name is enough: git reads its own object store.
    Named,
}

/// Which part of the policy closes a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closed {
    BuiltIn,
    /// The user listed it, under a built-in name or not.
    Extra,
}

/// The policy, with what turns a word into a path.
pub(super) struct Judge {
    load: fn() -> SensitiveFiles,
    /// Loaded once a word is judged as a path, since only the user's lists tell
    /// which names count. A call that opens nothing reads no config.
    policy: OnceCell<SensitiveFiles>,
    home: Option<String>,
    /// The project: a link leading out of it to a system file opens no secret.
    project: Option<PathBuf>,
}

impl Judge {
    pub(super) fn new(load: fn() -> SensitiveFiles, home: Option<String>) -> Self {
        Judge {
            load,
            policy: OnceCell::new(),
            home,
            project: None,
        }
    }

    pub(super) fn within(mut self, project: Option<&Path>) -> Self {
        self.project = project.map(Path::to_path_buf);
        self
    }

    pub(super) fn policy(&self) -> &SensitiveFiles {
        self.policy.get_or_init(self.load)
    }

    /// What closes the file `path`, by the walk's rule (`crate::fs::sensitive`):
    /// a link to a sensitive file is judged by its target, so that an allowed
    /// file stays readable by any name, and any other path by its own. A
    /// directory is none: `.env` is also a common name for a Python environment.
    fn sensitive(&self, path: &Path) -> Option<Closed> {
        let policy = self.policy();
        let target = target(path);
        let judged = match &target {
            Some(target) if policy.names(target) => target,
            _ => path,
        };
        let closed = policy.matches(judged)
            && !path.is_dir()
            && !target
                .as_deref()
                .is_some_and(|target| self.leaves_for_system(path, target));
        closed.then(|| match policy.names_extra(judged) {
            true => Closed::Extra,
            false => Closed::BuiltIn,
        })
    }

    /// Whether `path` is a directory whose files the user closed.
    pub(super) fn closes_directory(&self, path: &Path) -> bool {
        let policy = self.policy();
        if !policy.has_extras() || !path.is_dir() {
            return false;
        }
        match target(path).filter(|target| policy.names_dir(target)) {
            Some(target) => policy.closes_dir(&target),
            None => policy.closes_dir(path),
        }
    }

    /// Whether `path` is a link out of the project to a system file.
    fn leaves_for_system(&self, path: &Path, target: &Path) -> bool {
        let inside = || {
            let project = self.project.as_ref()?.canonicalize().ok()?;
            Some(target.starts_with(project))
        };
        fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
            && inside() != Some(true)
            && is_system_target(target)
    }

    /// Whether the unresolvable `text` names a sensitive file. An ordinary word
    /// may be anything.
    fn sensitive_text(&self, text: &str) -> bool {
        !is_plain_word(text) && self.policy().matches(Path::new(text))
    }

    /// Whether `path` is a sensitive file that exists, a dangling link included.
    pub(super) fn closes(&self, path: &Path) -> bool {
        self.closed(path).is_some()
    }

    /// What closes the existing file `path`.
    pub(super) fn closed(&self, path: &Path) -> Option<Closed> {
        // Asked of every entry of a listing: only a sensitive name or a link is
        // worth resolving. An extra entry may name a directory above, which a
        // link anywhere in the path can reach.
        let meta = fs::symlink_metadata(path).ok()?;
        let policy = self.policy();
        if !(meta.is_symlink() || policy.has_extras() || policy.names(path)) {
            return None;
        }
        self.sensitive(path)
    }

    /// The sensitive file, or closed directory, `text` names from `dir`.
    pub(super) fn path(&self, dir: Option<&Path>, text: &str, rule: Rule) -> Option<String> {
        let text = self.expand_home(text);
        let forms = absolute_forms(dir, &text);
        if forms.is_empty() {
            return (rule != Rule::Known && self.sensitive_text(&text)).then_some(text);
        }
        forms
            .into_iter()
            .find(|path| match rule {
                Rule::Named => self.sensitive(path).is_some() || self.closes_directory(path),
                Rule::Exists => self.closes(path) || self.closes_directory(path),
                // Copying a new file into a closed directory reads none of it.
                Rule::Known => self.closes(path),
            })
            .map(|path| path.display().to_string())
    }

    /// The sensitive file `text`, a part of the shell word `word`, names.
    pub(super) fn word(
        &self,
        dir: Option<&Path>,
        word: &Word,
        text: &str,
        rule: Rule,
    ) -> Option<String> {
        if text.is_empty() {
            return None;
        }
        let text = expand_pwd(&self.expand_home(text), dir);
        let dynamic = !word.substitutions.is_empty() || (word.expands && text.contains('$'));
        if fully_quoted(&word.raw) {
            return self.alternative(dir, &text, dynamic, false, rule);
        }
        names::braces(&text)
            .iter()
            .find_map(|text| self.alternative(dir, text, dynamic, true, rule))
    }

    fn alternative(
        &self,
        dir: Option<&Path>,
        text: &str,
        dynamic: bool,
        globs: bool,
        rule: Rule,
    ) -> Option<String> {
        if globs && names::has_glob(text) {
            return self.shell_glob(dir.filter(|_| !dynamic), text, rule);
        }
        let resolved = !dynamic && (dir.is_some() || text.starts_with('/'));
        if resolved {
            return self.path(dir, text, rule);
        }
        (rule != Rule::Known && !is_prose(text) && self.sensitive_text(text))
            .then(|| text.to_owned())
    }

    fn shell_glob(&self, dir: Option<&Path>, text: &str, rule: Rule) -> Option<String> {
        let (parent, name) = names::split_name(text);
        if rule == Rule::Known || is_prose(text) {
            return None;
        }
        if self.targets_closed(parent, name, Dialect::Shell) {
            return Some(text.to_owned());
        }
        if parent.contains('$') {
            return None;
        }
        // A general glob is judged by what it reaches, as the shell lists it.
        let reached = if names::has_glob(parent) {
            self.walked_glob(dir, text)
        } else {
            self.listed_glob(dir, parent, name)
        };
        reached.map(|path| path.display().to_string())
    }

    /// Whether the glob `name` below `parent` is written for a sensitive file: it
    /// spells an extra entry, or matches a built-in name.
    fn targets_closed(&self, parent: &str, name: &str, dialect: Dialect) -> bool {
        let policy = self.policy();
        let glob = format!("{parent}{name}");
        let glob = Path::new(&glob);
        (policy.names_extra(glob) && policy.matches(glob))
            || names::targets(name, dialect)
                .iter()
                .any(|target| policy.matches(Path::new(&format!("{parent}{target}"))))
    }

    /// The first sensitive name in the search filter `globs`, a list separated
    /// by blanks or commas. A `!` glob excludes and is skipped.
    pub(super) fn filter(&self, globs: &str) -> Option<String> {
        names::split_globs(globs).find(|glob| {
            let (parent, name) = names::split_name(glob);
            !glob.starts_with('!')
                && !name.starts_with('!')
                && self.targets_closed(parent, name, Dialect::Search)
        })
    }

    /// The directory `word` names, when its path is known.
    pub(super) fn directory(&self, dir: Option<&Path>, word: &Word) -> Option<PathBuf> {
        let text = expand_pwd(&self.expand_home(&word.value), dir);
        if !word.substitutions.is_empty() || (word.expands && text.contains('$')) {
            return None;
        }
        self.directory_at(dir, &text)
    }

    /// The directory the path `text` names from `dir`.
    pub(super) fn directory_at(&self, dir: Option<&Path>, text: &str) -> Option<PathBuf> {
        absolute_forms(dir, text)
            .into_iter()
            .find(|path| path.is_dir())
    }

    fn expand_home(&self, text: &str) -> String {
        let tail = ["~", "$HOME", "${HOME}"]
            .iter()
            .find_map(|home| text.strip_prefix(home))
            .filter(|tail| tail.is_empty() || tail.starts_with('/'));
        match (&self.home, tail) {
            (Some(home), Some(tail)) => format!("{home}{tail}"),
            _ => text.to_owned(),
        }
    }
}

fn expand_pwd(text: &str, dir: Option<&Path>) -> String {
    let tail = ["$PWD/", "${PWD}/"]
        .iter()
        .find_map(|pwd| text.strip_prefix(pwd));
    match (dir, tail) {
        (Some(dir), Some(tail)) => dir.join(tail).display().to_string(),
        _ => text.to_owned(),
    }
}

/// `text` as absolute paths: folded as the file tools fold it, and as written,
/// which the kernel reads differently when a `..` follows a link. Empty when
/// `text` is relative and `dir` unknown.
pub(super) fn absolute_forms(dir: Option<&Path>, text: &str) -> Vec<PathBuf> {
    let path = Path::new(text);
    let joined = match dir {
        Some(dir) => dir.join(path),
        None if path.is_absolute() => path.to_path_buf(),
        None => return Vec::new(),
    };
    let folded = normalize_lexically(&joined).filter(|folded| *folded != joined);
    folded.into_iter().chain([joined]).collect()
}

/// What `path` resolves to, when that is another path.
fn target(path: &Path) -> Option<PathBuf> {
    let resolved = path.canonicalize().ok();
    resolved
        .or_else(|| dangling_target(path))
        .filter(|target| target != path)
}

/// Where a link that does not resolve points: a write through it creates that file.
fn dangling_target(path: &Path) -> Option<PathBuf> {
    let link = fs::read_link(path).ok()?;
    Some(path.parent()?.join(link))
}

/// Text that merely ends in a file name: a message or a script in one argument.
fn is_prose(text: &str) -> bool {
    text.contains(char::is_whitespace) && !text.starts_with(['/', '~', '.', '$'])
}

/// Whether `raw` is one quoted string, in which the shell expands no glob.
fn fully_quoted(raw: &str) -> bool {
    ['\'', '"'].iter().any(|quote| {
        raw.strip_prefix(*quote)
            .and_then(|rest| rest.strip_suffix(*quote))
            .is_some_and(|inner| !inner.contains(*quote))
    })
}

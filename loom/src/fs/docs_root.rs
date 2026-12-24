//! The project's docs root: the one first-level directory holding loom's plans,
//! product docs and knowledge tree (`<root>/plans`, `<root>/product`,
//! `<root>/loom/knowledge`). `doc` unless the tree, a preference or an existing
//! `docs/` directory says otherwise.
//!
//! Resolution runs per call with no process-wide cache: one readdir of the repo
//! root is cheap, and a cache would go stale after `loom docs move` in the
//! long-lived daemon and planner server.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::Context;

/// The docs root a project gets when nothing names another one.
pub const DEFAULT_DOCS_ROOT: &str = "doc";

/// Names a docs root may not take: loom's own state and tool directories, and the
/// shelf names under a root (`plans/x.md` relative to the root would be
/// indistinguishable from a repo-relative path under a root named `plans`).
const RESERVED: [&str; 8] = [
    ".git",
    ".loom",
    ".worktrees",
    ".claude",
    ".codex",
    "plans",
    "product",
    "loom",
];

const MAX_NAME_BYTES: usize = 255;

/// A validated docs root: one path component of 1-255 bytes drawn from ASCII
/// `A-Z a-z 0-9 . _ -`. Consumers splice it unescaped into sandbox globs,
/// `.gitignore` patterns, git pathspecs, regexes and shell `case` patterns, so
/// the charset excludes every glob, pathspec-magic and whitespace character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsRoot(String);

impl Default for DocsRoot {
    fn default() -> Self {
        Self(DEFAULT_DOCS_ROOT.to_owned())
    }
}

impl DocsRoot {
    /// Validate `name` as a docs root.
    pub fn parse(name: &str) -> Result<DocsRoot, DocsRootError> {
        match name_violation(name) {
            Some(reason) => Err(DocsRootError::Invalid {
                value: name.to_owned(),
                reason: reason.to_owned(),
            }),
            None => Ok(Self(name.to_owned())),
        }
    }

    /// The root's directory name, e.g. `doc`.
    pub fn name(&self) -> &str {
        &self.0
    }

    /// The root as a repo-relative path.
    pub fn path(&self) -> &Path {
        Path::new(&self.0)
    }

    /// `<root>/plans`.
    pub fn plans(&self) -> PathBuf {
        self.path().join("plans")
    }

    /// `<root>/loom/knowledge`.
    pub fn knowledge(&self) -> PathBuf {
        self.path().join("loom").join("knowledge")
    }

    /// `<root>/loom/summaries`.
    pub fn summaries(&self) -> PathBuf {
        self.path().join("loom").join("summaries")
    }

    /// `<root>/product`.
    pub fn product(&self) -> PathBuf {
        self.path().join("product")
    }

    /// `<root>/`, the prefix of every repo-relative path under the root.
    pub fn prefix(&self) -> String {
        format!("{}/", self.0)
    }

    /// `<root>/loom/knowledge/`.
    pub fn knowledge_prefix(&self) -> String {
        format!("{}/loom/knowledge/", self.0)
    }
}

/// Why `name` is not a valid docs root, or `None` when it is.
fn name_violation(name: &str) -> Option<&'static str> {
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return Some("a docs root is 1-255 bytes long");
    }
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-');
    if !name.bytes().all(allowed) {
        return Some("a docs root holds only ASCII letters, digits, '.', '_' and '-'");
    }
    if name.starts_with('-') {
        return Some("a docs root may not start with '-'");
    }
    // `..` anywhere (`doc..`) puts a `../` into `<root>/loom/knowledge/**`, which the sandbox
    // drops as a path escape; a trailing `.` is not part of a name on every file system.
    if name == "." || name.contains("..") || name.ends_with('.') {
        return Some("a docs root may not be '.', contain '..' or end with '.'");
    }
    if RESERVED
        .iter()
        .any(|reserved| reserved.eq_ignore_ascii_case(name))
    {
        return Some("the name is reserved");
    }
    None
}

/// Which resolution step picked the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsRootSource {
    /// An existing `<root>/loom/knowledge` tree that holds something.
    Tree,
    /// The configured `docs.root` preference.
    Preference,
    /// The single existing `doc/` or `docs/` directory, with no preference set.
    Adopted,
    /// Nothing named a root: `doc`.
    Default,
}

/// The outcome of [`resolve_docs_root`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsRootResolution {
    /// The root in force.
    pub root: DocsRoot,
    /// The step that picked it.
    pub source: DocsRootSource,
    /// The preference resolution ran with.
    pub preference: Option<DocsRoot>,
    /// An existing tree names a root other than the explicit preference.
    pub mismatch: bool,
}

/// Why the docs root could not be resolved.
#[derive(Debug)]
pub enum DocsRootError {
    /// A name failed [`DocsRoot::parse`].
    Invalid { value: String, reason: String },
    /// More than one first-level directory holds a loom tree.
    Conflict { roots: Vec<String> },
    /// The chosen root, or a directory on the way to its knowledge tree, exists
    /// and is not a real directory (a symlink, a file).
    Unsafe { path: PathBuf },
    /// Reading the repo root or stat'ing a root component failed.
    Io(io::Error),
}

impl fmt::Display for DocsRootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid { value, reason } => {
                write!(f, "invalid docs root {value:?}: {reason}")
            }
            Self::Conflict { roots } => write!(
                f,
                "more than one loom docs root: {}; keep one <root>/loom/knowledge tree",
                roots.join(", ")
            ),
            Self::Unsafe { path } => write!(
                f,
                "docs root path {} is not a real directory; loom refuses to write through it",
                path.display()
            ),
            Self::Io(error) => write!(f, "failed to inspect the docs root: {error}"),
        }
    }
}

impl std::error::Error for DocsRootError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for DocsRootError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// lstat `path`: `Some(true)` for a real directory, `Some(false)` for anything
/// else that exists (a symlink is never followed), `None` when absent.
fn real_dir(path: &Path) -> Result<Option<bool>, DocsRootError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta.file_type().is_dir())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(DocsRootError::Io(error)),
    }
}

fn is_real_dir(path: &Path) -> Result<bool, DocsRootError> {
    Ok(real_dir(path)? == Some(true))
}

/// Whether `<repo_root>/<name>` holds a loom tree: real directories down to a
/// knowledge directory that is not empty, as loom creates it for a denied session.
fn is_tree(repo_root: &Path, name: &str) -> Result<bool, DocsRootError> {
    let dir = repo_root.join(name);
    let knowledge = dir.join("loom").join("knowledge");
    Ok(is_real_dir(&dir)?
        && is_real_dir(&dir.join("loom"))?
        && is_real_dir(&knowledge)?
        && fs::read_dir(&knowledge)?.next().is_some())
}

/// Every first-level directory of `repo_root` holding a loom tree, sorted; none for
/// a missing repo root. A directory loom may not read is no tree: one unreadable
/// unrelated directory must not break every resolution.
fn scan_trees(repo_root: &Path) -> Result<Vec<String>, DocsRootError> {
    let entries = match fs::read_dir(repo_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(DocsRootError::Io(error)),
    };
    let mut trees = Vec::new();
    for entry in entries {
        let Ok(name) = entry?.file_name().into_string() else {
            continue;
        };
        if DocsRoot::parse(&name).is_ok() && matches!(is_tree(repo_root, &name), Ok(true)) {
            trees.push(name);
        }
    }
    trees.sort();
    Ok(trees)
}

/// The single existing `doc/` or `docs/` real directory, if exactly one exists.
fn adoptable(repo_root: &Path) -> Result<Option<DocsRoot>, DocsRootError> {
    let mut found = Vec::new();
    for name in [DEFAULT_DOCS_ROOT, "docs"] {
        if is_real_dir(&repo_root.join(name))? {
            found.push(DocsRoot::parse(name)?);
        }
    }
    Ok(match found.len() {
        1 => found.pop(),
        _ => None,
    })
}

/// Pick the root and the step that picked it (resolution steps 1-4).
fn choose(
    repo_root: &Path,
    preference: Option<&DocsRoot>,
) -> Result<(DocsRoot, DocsRootSource), DocsRootError> {
    let mut trees = scan_trees(repo_root)?;
    if trees.len() > 1 {
        return Err(DocsRootError::Conflict { roots: trees });
    }
    if let Some(tree) = trees.pop() {
        return Ok((DocsRoot::parse(&tree)?, DocsRootSource::Tree));
    }
    if let Some(preferred) = preference {
        // An explicit preference is never overridden by an unrelated `doc/` or `docs/`.
        return Ok((preferred.clone(), DocsRootSource::Preference));
    }
    if let Some(adopted) = adoptable(repo_root)? {
        return Ok((adopted, DocsRootSource::Adopted));
    }
    Ok((DocsRoot::default(), DocsRootSource::Default))
}

/// Refuse a chosen root whose `<r>`, `<r>/loom` or `<r>/loom/knowledge` exists
/// and is not a real directory: a writer creating the knowledge tree would follow
/// it outside the repository.
fn ensure_safe(repo_root: &Path, root: &DocsRoot) -> Result<(), DocsRootError> {
    let dir = repo_root.join(root.path());
    for path in [
        dir.clone(),
        dir.join("loom"),
        dir.join("loom").join("knowledge"),
    ] {
        if real_dir(&path)? == Some(false) {
            return Err(DocsRootError::Unsafe { path });
        }
    }
    Ok(())
}

/// Resolve the docs root of `repo_root`: an existing tree, then the preference, then
/// a single existing `doc/` or `docs/`, then `doc`. Never follows a symlink.
pub fn resolve_docs_root(
    repo_root: &Path,
    preference: Option<&DocsRoot>,
) -> Result<DocsRootResolution, DocsRootError> {
    let (root, source) = choose(repo_root, preference)?;
    ensure_safe(repo_root, &root)?;
    let mismatch =
        source == DocsRootSource::Tree && preference.is_some_and(|preferred| *preferred != root);
    Ok(DocsRootResolution {
        root,
        source,
        preference: preference.cloned(),
        mismatch,
    })
}

/// The `docs.root` preference in force: the project tier (`[docs] root` in
/// `<repo_root>/.loom/work/config.toml`), else the user tier. An unparseable
/// project file counts as unset with a warning, so a broken config cannot take
/// down every knowledge read; an invalid root name in either tier is an error.
pub fn docs_root_preference(repo_root: &Path) -> anyhow::Result<Option<DocsRoot>> {
    let work_dir = repo_root.join(".loom").join("work");
    let project = match crate::fs::work_dir::config_sections::read_config(&work_dir) {
        Ok(doc) => doc
            .get("docs")
            .and_then(|table| table.get("root"))
            .and_then(|item| item.as_str())
            .filter(|value| !value.is_empty())
            .map(str::to_owned),
        Err(error) => {
            tracing::warn!(
                error = %format!("{error:#}"),
                "project config is unreadable; ignoring its docs.root"
            );
            None
        }
    };
    if let Some(value) = project {
        return DocsRoot::parse(&value)
            .map(Some)
            .context("docs.root in the project config");
    }
    let user = crate::user_config::UserConfig::load();
    user.docs_root()
        .map(|value| DocsRoot::parse(value).context("docs.root in the user config"))
        .transpose()
}

/// The docs root of `repo_root`: [`docs_root_preference`], then [`resolve_docs_root`].
pub fn docs_root_for(repo_root: &Path) -> anyhow::Result<DocsRoot> {
    let preference = docs_root_preference(repo_root)?;
    Ok(resolve_docs_root(repo_root, preference.as_ref())?.root)
}

/// Whether `path` names a knowledge directory under any docs root: after an
/// optional leading `/` or `./`, one valid root component followed by
/// `/loom/knowledge` at the end or before a `/`. Root-agnostic, for filters that
/// must not read config (the read guard) or must also match an old root.
pub fn names_knowledge_dir(path: &str) -> bool {
    let rest = path
        .strip_prefix("./")
        .or_else(|| path.strip_prefix('/'))
        .unwrap_or(path);
    let Some((component, tail)) = rest.split_once('/') else {
        return false;
    };
    if DocsRoot::parse(component).is_err() {
        return false;
    }
    match tail.strip_prefix("loom/knowledge") {
        Some(after) => after.is_empty() || after.starts_with('/'),
        None => false,
    }
}

/// The one-line remap agents read when the root is not `doc`: static text
/// (skills, agents, CLAUDE.md) spells `doc/`. `None` for `doc`. The shell copy in
/// `loom-hooks` must match this byte for byte.
pub fn docs_root_remap_line(root: &DocsRoot) -> Option<String> {
    if root.name() == DEFAULT_DOCS_ROOT {
        return None;
    }
    let name = root.name();
    Some(format!(
        "Docs root: this project keeps loom's docs under {name}/. Read every doc/ path in loom \
         skills, agents and CLAUDE.md as {name}/."
    ))
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod shell_parity_tests;
#[cfg(test)]
mod tests;

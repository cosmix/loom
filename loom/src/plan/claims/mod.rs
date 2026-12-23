//! Claim checks of a plan's units: the paths and symbols a plan names resolve
//! against the tree and the units' `owns`, and changed symbols have owned consumers.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::plan::schema::{UnitSpec, WaivedPath};

mod consumers;
mod git_tree;
mod paths;
mod symbol_refs;
mod symbols;

#[cfg(test)]
mod git_tree_tests;
#[cfg(test)]
mod paths_tests;
#[cfg(test)]
mod tests;

/// Text of a tree the claim checks read: tracked files at one commit.
pub trait TreeView {
    /// Every tracked file, repository-relative, `/` separated, sorted.
    fn tracked_files(&self) -> Result<Vec<String>>;
    /// Tracked files holding `word` as a whole word (ASCII word boundaries, case sensitive), sorted, each once.
    fn files_holding_word(&self, word: &str) -> Result<Vec<String>>;
    /// Whether `path` is a tracked file or a directory holding a tracked file.
    fn exists(&self, path: &str) -> Result<bool>;
}

/// The tree view over a repository root at HEAD: the plan's checks use it, and so does the daemon
/// with the root of a stage worktree (its HEAD is the stage branch tip).
pub struct GitTree {
    root: PathBuf,
    /// Tracked files at HEAD, listed once. `OnceLock` keeps the tree `Send + Sync`.
    files: std::sync::OnceLock<Vec<String>>,
    /// The files holding each word already searched.
    words: std::sync::Mutex<std::collections::HashMap<String, Vec<String>>>,
}

impl GitTree {
    /// Construct a tree view at HEAD for `root` without spawning any command.
    pub fn at_head(root: &Path) -> Result<GitTree> {
        Ok(GitTree {
            root: root.to_path_buf(),
            files: std::sync::OnceLock::new(),
            words: std::sync::Mutex::default(),
        })
    }
}

/// One stage's units as the checks read them.
#[derive(Debug, Clone, Copy)]
pub struct StageUnits<'a> {
    /// Stage identifier.
    pub stage_id: &'a str,
    /// Units of the stage, with `owns` entries already mapped to the repository root by the caller.
    pub units: &'a [UnitSpec],
    /// Paths waived from consumer ownership warnings for this stage.
    pub waive: &'a [WaivedPath],
    /// Paths written outside units (contract files, harness globs, regenerated globs) so path claims under them resolve.
    pub exempt_paths: &'a [String],
}

/// Text a path claim is read from: the plan file or a brief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimText {
    /// Repository-relative path of the file.
    pub source: String,
    /// Contents of the file.
    pub text: String,
}

/// Classification of a claim finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimKind {
    /// A path claim in prose.
    Path,
    /// A unit's brief path.
    Brief,
    /// A symbol listed in `changes`.
    ChangesSymbol,
    /// A symbol listed in `creates`.
    CreatesSymbol,
    /// An unowned consumer of a changed symbol.
    Consumer,
}

/// A claim that does not resolve (D3.3); an error in `loom plan verify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimFailure {
    /// Category of the claim.
    pub kind: ClaimKind,
    /// Stage identifier owning the claim.
    pub stage_id: String,
    /// Unit identifier, or empty for a path claim read from the plan file.
    pub unit_id: String,
    /// The unresolved claim text.
    pub claim: String,
    /// Explanation of why the claim failed.
    pub reason: String,
}

/// A changed symbol's consumer no unit owns and no `waive` lists (D3.4); a warning of its own bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimWarning {
    /// Category of the warning.
    pub kind: ClaimKind,
    /// Stage identifier owning the changed symbol.
    pub stage_id: String,
    /// Unit identifier owning the changed symbol.
    pub unit_id: String,
    /// The changed symbol or consumer claim.
    pub claim: String,
    /// Explanation of the unowned consumer.
    pub reason: String,
}

/// Output of `unowned_consumers`: warnings and qualification notes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConsumerReport {
    /// Unowned consumer warnings.
    pub warnings: Vec<ClaimWarning>,
    /// Notes asking for qualified symbol forms.
    pub notes: Vec<String>,
}

/// D3.3 (P2, P3): `plan` is every stage of the plan with units, the claims of
/// `only_stage` are checked (`None`: every stage). The `source` of every text is left out of the symbol hits, so the
/// caller passes the plan file and all its inputs. `unit_id` is empty for a path claim read from the plan file.
pub fn resolve_claims(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let mut failures = paths::resolve_paths(tree, plan, only_stage, texts)?;
    let excluded: Vec<String> = texts.iter().map(|text| text.source.clone()).collect();
    failures.extend(symbols::resolve_symbols(tree, plan, only_stage, &excluded)?);
    Ok(failures)
}

/// D3.4 (P4, P5): for each `changes` symbol of the checked stages, the tracked files that hold it and are
/// owned by no unit of `plan` and waived by no `waive`; `excluded` lists files that are never consumers
/// (the plan file and its briefs). `notes` holds the P5 "ask for the qualified form" lines.
pub fn unowned_consumers(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    excluded: &[String],
) -> Result<ConsumerReport> {
    consumers::consumers(tree, plan, only_stage, excluded)
}

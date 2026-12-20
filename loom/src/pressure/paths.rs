//! Plan and report path resolution for the pressure pipeline.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

use crate::fs::docs_root::{docs_root_for, DocsRoot};

/// A plan path resolved both for local filesystem use and for handing to the
/// slash commands / codex skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPlan {
    /// Absolute, canonicalized path on disk — used for existence checks, the
    /// codex report path, and deletion.
    pub fs_path: PathBuf,
    /// The string handed to the slash commands and codex skill. Repo-relative
    /// when the plan lives under the repo root, else absolute. NEVER
    /// cwd-relative: children run with `current_dir(repo_root)`, not the user's
    /// shell cwd.
    pub invocation: String,
}

/// Whether a relative path already begins with `<root>/plans/`.
pub fn starts_with_plans_dir(arg: &str, docs: &DocsRoot) -> bool {
    arg.starts_with(&format!("{}/", docs.plans().display()))
}

/// Resolve a user-supplied plan argument into both a filesystem path and the
/// invocation string handed to the slash commands / codex skill.
///
/// `repo_root` MUST be canonicalized by the caller so the repo-relative
/// invocation can be derived via `strip_prefix`. The raw argument (absolute, or
/// relative to `repo_root`) is tried first; only when it is absent do we fall
/// back to `<root>/plans/<arg>`, and never when `<arg>` already starts with
/// `<root>/plans/` (guards against `doc/plans/doc/plans/...`). The root is
/// resolved from `repo_root`.
pub fn resolve_plan_path(arg: &str, repo_root: &Path) -> Result<ResolvedPlan> {
    let raw = Path::new(arg);
    let docs = docs_root_for(repo_root)?;

    let primary = if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        repo_root.join(raw)
    };

    // `is_file()` (not `exists()`) so a directory argument fails cleanly here
    // rather than canonicalizing and spawning the agents against a non-file.
    let chosen = if primary.is_file() {
        primary
    } else if !raw.is_absolute() && !starts_with_plans_dir(arg, &docs) {
        let fallback = repo_root.join(docs.plans()).join(raw);
        if fallback.is_file() {
            fallback
        } else {
            bail!(
                "plan file not found: tried {} and {}",
                primary.display(),
                fallback.display()
            );
        }
    } else {
        bail!("plan file not found: {}", primary.display());
    };

    let fs_path = chosen
        .canonicalize()
        .with_context(|| format!("failed to canonicalize plan path {}", chosen.display()))?;

    let invocation = match fs_path.strip_prefix(repo_root) {
        Ok(rel) => rel.to_string_lossy().into_owned(),
        Err(_) => fs_path.to_string_lossy().into_owned(),
    };

    Ok(ResolvedPlan {
        fs_path,
        invocation,
    })
}

/// Sibling report path for a plan: `codex-<basename>` next to the plan.
pub fn codex_report_path(fs_path: &Path) -> PathBuf {
    prefixed_sibling(fs_path, "codex-")
}

/// Sibling report path for a plan: `agy-<basename>` next to the plan. Loom
/// writes it from agy's answer; agy never writes a file.
pub fn agy_report_path(fs_path: &Path) -> PathBuf {
    prefixed_sibling(fs_path, "agy-")
}

fn prefixed_sibling(fs_path: &Path, prefix: &str) -> PathBuf {
    let file_name = fs_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let report_name = format!("{prefix}{file_name}");
    match fs_path.parent() {
        Some(dir) => dir.join(report_name),
        None => PathBuf::from(report_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docs_repo() -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("docs/plans")).unwrap();
        std::fs::write(temp.path().join("docs/plans/PLAN-x.md"), "# plan").unwrap();
        temp
    }

    #[test]
    fn a_bare_plan_name_falls_back_under_the_docs_root() {
        let temp = docs_repo();
        let root = temp.path().canonicalize().unwrap();
        let resolved = resolve_plan_path("PLAN-x.md", &root).unwrap();
        assert_eq!(resolved.invocation, "docs/plans/PLAN-x.md");
    }

    #[test]
    fn an_argument_already_under_the_plans_dir_never_double_prefixes() {
        let temp = docs_repo();
        let root = temp.path().canonicalize().unwrap();
        let err = resolve_plan_path("docs/plans/missing.md", &root).unwrap_err();
        assert!(!err.to_string().contains("docs/plans/docs/plans"), "{err}");
        let docs = DocsRoot::parse("docs").unwrap();
        assert!(starts_with_plans_dir("docs/plans/a.md", &docs));
        assert!(!starts_with_plans_dir("doc/plans/a.md", &docs));
    }
}

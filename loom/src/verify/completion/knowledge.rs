//! Validate persisted knowledge invariants when a stage changes the tree.

use std::path::Path;

use anyhow::{bail, Context, Result};

use super::knowledge_scope::knowledge_scope_refusal;
use crate::fs::knowledge::{catalog, index, INDEX_FILENAME};
use crate::git::changes::{changed_names, changes_since, merge_base, untracked_names, DiffNames};
use crate::models::stage::{Stage, StageType};
use crate::verify::impact_tests::base::BaseCheckout;
use crate::verify::review::fingerprint::checkout_git;

/// The repo-relative knowledge directory of the checkout at `repo`, under its
/// resolved docs root.
fn knowledge_dir(repo: &Path) -> Result<String> {
    let prefix = crate::fs::docs_root::docs_root_for(repo)?.knowledge_prefix();
    Ok(prefix.trim_end_matches('/').to_owned())
}

/// Refuses a knowledge diff from a `standard` or `integration-verify` stage,
/// and validates the structure of one from any other stage type. The stage's
/// declared `files` never widen this: a plan cannot opt a stage in. The
/// refusal also covers the knowledge directory `repo_root` (the main checkout)
/// resolves to, since a branch that deletes its own tree can re-resolve to
/// another docs root.
pub(super) fn check(worktree: &Path, repo_root: &Path, target: &str, stage: &Stage) -> Result<()> {
    let git = checkout_git(worktree)?;
    let base = merge_base(&git, "HEAD", target)
        .with_context(|| format!("finding merge base with {target}"))?;
    let knowledge = knowledge_dir(worktree)?;
    let barred = matches!(
        stage.stage_type,
        StageType::Standard | StageType::IntegrationVerify
    );
    let mut guarded = vec![knowledge.clone()];
    if barred {
        guarded.push(knowledge_dir(repo_root)?);
    }
    let changed: Vec<String> = changes_since(&git, &base, None)?
        .into_iter()
        .filter(|path| guarded.iter().any(|dir| Path::new(path).starts_with(dir)))
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    if barred {
        return Err(knowledge_scope_refusal(stage, target, &changed));
    }
    let checkout = BaseCheckout::create(worktree, &base)
        .context("checking knowledge against the stage's merge base")?;
    validate(
        &checkout.root().join(&knowledge),
        &worktree.join(&knowledge),
    )
}

/// Verification compares the stage against its session's starting commit, so
/// without a session the operator picks how to go on.
pub(crate) fn no_session_recovery(stage_id: &str) -> String {
    format!(
        "knowledge stage '{stage_id}' has no session, so its completion cannot be verified. \
         Recover with one of: `loom stage retry {stage_id}` for a Blocked stage, which keeps \
         verification; `loom stage complete {stage_id} --no-verify` from a status that may go \
         to Completed; `loom stage complete {stage_id} --force-unsafe` from any status"
    )
}

/// Checkout-rooted knowledge sessions retain their initial commit across retries.
pub(crate) fn check_session(repo: &Path, work_dir: &Path, session: &str) -> Result<()> {
    let base = super::knowledge_baseline::read(work_dir, session)
        .context("knowledge session has no trusted starting commit")?;
    let git = checkout_git(repo)?;
    let knowledge = knowledge_dir(repo)?;
    git.run_checked(&["merge-base", "--is-ancestor", &base, "HEAD"])
        .context("knowledge starting commit is no longer an ancestor of HEAD")?;
    let query = DiffNames {
        from: &base,
        to: None,
        filter: None,
        all_submodules: false,
        pathspecs: &[knowledge.as_str()],
    };
    if changed_names(&git, &query)?.is_empty()
        && untracked_names(&git, &[knowledge.as_str()])?.is_empty()
    {
        return Ok(());
    }
    check_against(repo, &base)
}

pub(super) fn check_against(repo: &Path, base: &str) -> Result<()> {
    let checkout = BaseCheckout::create(repo, base)?;
    let knowledge = knowledge_dir(repo)?;
    validate(&checkout.root().join(&knowledge), &repo.join(&knowledge))
}

fn validate(base: &Path, current: &Path) -> Result<()> {
    let base_issues = if base.exists() {
        catalog::structural_issues(base)?
    } else {
        Vec::new()
    };
    let baseline = catalog::CheckBaseline::parse(&catalog::render_baseline(&base_issues)).map_err(
        |errors| {
            anyhow::anyhow!(
                "invalid generated knowledge baseline: {}",
                errors.join(", ")
            )
        },
    )?;
    let current_issues = if current.exists() {
        catalog::structural_issues(current)?
    } else {
        Vec::new()
    };
    let new = baseline.compare(&current_issues).new;
    if !new.is_empty() {
        bail!("knowledge check found {} new structural issue(s); run loom knowledge check for details", new.len());
    }
    for issue in &current_issues {
        if let catalog::CatalogIssue::DuplicateHeading {
            file,
            heading,
            occurrences,
        } = issue
        {
            if base_issues.iter().any(|previous| matches!(previous,
                catalog::CatalogIssue::DuplicateHeading { file: old_file, heading: old_heading, occurrences: old_count }
                    if old_file == file && old_heading == heading && occurrences > old_count
            )) {
                bail!("knowledge check found an increased duplicate heading; run loom knowledge check for details");
            }
        }
    }
    let has_index = current.join(INDEX_FILENAME).exists() || base.join(INDEX_FILENAME).exists();
    if has_index && index::index_is_stale(current)? {
        bail!("knowledge INDEX.md is stale; run loom knowledge sync");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::knowledge_baseline as baseline;
    use super::*;
    use crate::test_git::{git, TestRepo};
    use std::fs;
    use std::path::PathBuf;

    const KNOWLEDGE: &str = "doc/loom/knowledge";

    fn seed(root: &Path, text: &str) {
        fs::create_dir_all(root).unwrap();
        fs::write(root.join("patterns.md"), text).unwrap();
        sync(root);
    }

    fn sync(root: &Path) {
        fs::write(
            root.join(INDEX_FILENAME),
            index::generate_index(root).unwrap(),
        )
        .unwrap();
    }

    #[test]
    fn validates_index_and_new_issues_against_base() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("base");
        let current = temp.path().join("current");
        let original = "# Patterns\n\n> Patterns.\n\n## One\n\nText.\n";
        seed(&base, original);
        seed(&current, original);
        assert!(validate(&base, &current).is_ok());
        fs::write(current.join("patterns.md"), format!("{original}\nMore.\n")).unwrap();
        assert!(validate(&base, &current)
            .unwrap_err()
            .to_string()
            .contains("stale"));
        sync(&current);
        assert!(validate(&base, &current).is_ok());
        fs::write(
            current.join("patterns.md"),
            format!("{original}\n## One\n\nAgain.\n"),
        )
        .unwrap();
        sync(&current);
        assert!(validate(&base, &current)
            .unwrap_err()
            .to_string()
            .contains("structural"));
        fs::write(
            base.join("patterns.md"),
            format!("{original}\n## One\n\nAgain.\n"),
        )
        .unwrap();
        assert!(validate(&base, &current).is_ok());
        fs::remove_file(current.join(INDEX_FILENAME)).unwrap();
        assert!(validate(&base, &current).is_err());
    }

    const ORIGINAL: &str = "# Patterns\n\n> Patterns.\n\n## One\n\nText.\n";

    /// A committed knowledge tree, returning the repo, work dir and knowledge root.
    fn seeded_repo(temp: &Path) -> (PathBuf, PathBuf, PathBuf) {
        let repo = temp.join("repo");
        let work = temp.join("work");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&work).unwrap();
        TestRepo::builder().no_seed().init_in(&repo);
        let root = repo.join(KNOWLEDGE);
        seed(&root, ORIGINAL);
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "base"]);
        (repo, work, root)
    }

    #[test]
    fn deleting_the_knowledge_tree_on_a_standard_stage_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        fs::create_dir_all(&repo).unwrap();
        TestRepo::builder().no_seed().init_in(&repo);
        for file in ["doc/a.md", "docs/b.md", "docs/loom/knowledge/patterns.md"] {
            let path = repo.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, ORIGINAL).unwrap();
        }
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "base"]);
        git(&repo, &["tag", "target"]);
        let worktree = temp.path().join("worktree");
        let path = worktree.to_str().unwrap();
        git(&repo, &["worktree", "add", "-q", "-b", "stage", path]);
        git(&worktree, &["rm", "-qr", "docs/loom/knowledge"]);
        git(&worktree, &["commit", "-qm", "delete knowledge"]);
        let stage = Stage {
            stage_type: StageType::Standard,
            ..Stage::default()
        };

        let refusal = check(&worktree, &repo, "target", &stage)
            .unwrap_err()
            .to_string();

        assert!(refusal.contains("docs/loom/knowledge/patterns.md"));
    }

    #[test]
    fn session_baseline_survives_commits_and_retry() {
        let temp = tempfile::tempdir().unwrap();
        let (repo, work, root) = seeded_repo(temp.path());
        baseline::capture(&work, &repo, "first", None).unwrap();
        fs::write(root.join("patterns.md"), format!("{ORIGINAL}\nMore.\n")).unwrap();
        git(&repo, &["commit", "-qam", "stale"]);
        assert!(check_session(&repo, &work, "first")
            .unwrap_err()
            .to_string()
            .contains("stale"));
        baseline::capture(&work, &repo, "retry", Some("first")).unwrap();
        assert!(check_session(&repo, &work, "retry").is_err());
        sync(&root);
        assert!(check_session(&repo, &work, "retry").is_ok());
        fs::write(
            root.join("patterns.md"),
            format!("{ORIGINAL}\n## One\n\nAgain.\n"),
        )
        .unwrap();
        sync(&root);
        assert!(check_session(&repo, &work, "retry")
            .unwrap_err()
            .to_string()
            .contains("structural"));
        fs::write(root.join("patterns.md"), ORIGINAL).unwrap();
        fs::remove_file(root.join(INDEX_FILENAME)).unwrap();
        assert!(check_session(&repo, &work, "retry")
            .unwrap_err()
            .to_string()
            .contains("INDEX.md"));
    }
}

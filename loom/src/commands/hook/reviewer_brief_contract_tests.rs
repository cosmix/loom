//! Contracts for what a `loom-code-reviewer` spawn is handed. The reviewer has
//! no shell, so its Knowledge Brief carries no "Pull more with:" command while
//! every other agent type keeps it; and the reviewer brief of a standard stage
//! names the files the stage changed against its merge base.
//!
//! Seams the implementation provides:
//! - `worker_brief::render_brief(pack, stage, skills, nonce, subagent_type)`
//!   renders the worker brief for the spawn's `subagent_type`.
//! - `reviewer_brief::brief_for_stage(work_dir, stage)` is the brief text
//!   `loom hook reviewer-brief` prints for that stage, or `None`.

use super::reviewer_brief::brief_for_stage;
use super::worker_brief::render_brief;
use crate::context::schema::{Channel, ContextPack, Coverage, Freshness, OmissionSummary};
use crate::fs::work_dir::WorkDir;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::test_git::{git, TestRepo};
use serial_test::serial;
use std::path::{Path, PathBuf};

const NONCE: &str = "0123456789abcdef0123456789abcdef";
const STAGE_ID: &str = "review-target";
const PULL_FOOTER: &str = "Pull more with:";

fn empty_pack() -> ContextPack {
    ContextPack {
        query: "reviewer contract".to_string(),
        scope: vec![Channel::Knowledge],
        budget_tokens: 1_000,
        estimated_tokens: 0,
        structural_freshness: Freshness::default(),
        semantic_freshness: Freshness::default(),
        items: Vec::new(),
        unmet_required: Vec::new(),
        omitted: OmissionSummary {
            omitted: 3,
            weakest_included_score: 1.0,
            coverage: Coverage::default(),
        },
        dropped_terms: Vec::new(),
        degraded: None,
        text_search: None,
    }
}

#[test]
fn reviewer_worker_brief_has_no_pull_footer_and_other_types_keep_it() {
    let pack = empty_pack();
    let stage = Stage {
        id: STAGE_ID.to_string(),
        ..Stage::default()
    };
    let skills: Vec<String> = Vec::new();
    let reviewer = render_brief(&pack, &stage, &skills, NONCE, "loom-code-reviewer")
        .expect("a reviewer brief");
    let engineer = render_brief(&pack, &stage, &skills, NONCE, "loom-software-engineer")
        .expect("an engineer brief");

    assert!(
        !reviewer.contains(PULL_FOOTER),
        "the reviewer has no shell, yet its brief tells it to run a command:\n{reviewer}"
    );
    assert!(
        !reviewer.contains("loom knowledge context"),
        "the reviewer brief names a loom knowledge context command:\n{reviewer}"
    );
    assert!(
        reviewer.contains("## Knowledge Brief"),
        "the reviewer brief lost its body:\n{reviewer}"
    );
    assert!(
        engineer.contains(PULL_FOOTER),
        "the footer was dropped for every agent type:\n{engineer}"
    );
}

/// Enters `dir` and returns to the previous directory on drop.
struct CwdGuard(PathBuf);

impl CwdGuard {
    fn enter(dir: &Path) -> Self {
        let original = std::env::current_dir().expect("current dir");
        std::env::set_current_dir(dir).expect("enter repository");
        Self(original)
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

/// A repository on `main` with `src/base.rs`, and the stage's worktree at
/// `.worktrees/<id>` on `loom/<id>` holding one committed new file
/// (`src/committed.rs`) and one uncommitted edit of `src/base.rs`.
fn stage_repo() -> (TestRepo, PathBuf) {
    let repo = TestRepo::new();
    repo.commit_file("src/base.rs", "pub fn base() {}\n", "base");
    let branch = format!("loom/{STAGE_ID}");
    let worktree = repo.path().join(".worktrees").join(STAGE_ID);
    let worktree_arg = worktree.to_string_lossy().into_owned();
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        &branch,
        &worktree_arg,
        "main",
    ]);
    std::fs::create_dir_all(worktree.join("src")).expect("worktree src");
    std::fs::write(worktree.join("src/committed.rs"), "pub fn added() {}\n").expect("write");
    git(&worktree, &["add", "--", "src/committed.rs"]);
    git(&worktree, &["commit", "-q", "-m", "stage change"]);
    std::fs::write(worktree.join("src/base.rs"), "pub fn base() { todo() }\n").expect("edit");
    let work_dir = WorkDir::new(repo.path()).expect("work dir");
    work_dir.initialize().expect("initialize work dir");
    let root = work_dir.root().to_path_buf();
    (repo, root)
}

/// The `## Changed files` section: from its heading to the next `## ` heading.
fn changed_files_section(brief: &str) -> &str {
    let start = brief
        .find("## Changed files")
        .unwrap_or_else(|| panic!("the brief has no `## Changed files` section:\n{brief}"));
    let rest = &brief[start..];
    let end = rest[1..].find("\n## ").map_or(rest.len(), |at| at + 1);
    &rest[..end]
}

fn lists_path(section: &str, path: &str) -> bool {
    section.lines().any(|line| {
        line.trim()
            .trim_start_matches(['-', '*', ' ', '`'])
            .starts_with(path)
    })
}

#[test]
#[serial]
fn standard_stage_reviewer_brief_lists_committed_and_uncommitted_changes() {
    let (repo, work_dir) = stage_repo();
    let _cwd = CwdGuard::enter(repo.path());
    let stage = Stage {
        id: STAGE_ID.to_string(),
        stage_type: StageType::Standard,
        status: StageStatus::Executing,
        worktree: Some(STAGE_ID.to_string()),
        ..Stage::default()
    };

    let brief = brief_for_stage(&work_dir, &stage)
        .expect("a standard stage with changes gets a reviewer brief");
    let section = changed_files_section(&brief);

    for path in ["src/committed.rs", "src/base.rs"] {
        assert!(
            lists_path(section, path),
            "`## Changed files` does not list {path}:\n{section}"
        );
    }
    let absolute = repo.path().to_string_lossy().into_owned();
    assert!(
        !section.contains(&absolute),
        "paths must be repository-relative:\n{section}"
    );
}

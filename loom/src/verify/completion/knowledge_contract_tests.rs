//! Contract: a stage that may not write knowledge fails completion when its
//! diff touches the knowledge directory of the project's docs root, on the
//! full completion checks and on the static gates alike, while a
//! knowledge-distill stage with the same diff passes.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use tempfile::TempDir;

use super::static_gates::run_static;
use super::{run_checks_with, VerificationChecks};
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::test_git::{git, TestRepo};

const PATTERNS: &str = "docs/loom/knowledge/patterns.md";
const KNOWLEDGE_LABEL: &str = "knowledge";

/// A repository whose docs root is `docs`, with a stage worktree whose branch
/// edits one knowledge file and leaves its structure valid.
struct Fixture {
    _temp: TempDir,
    work_dir: PathBuf,
    worktree: PathBuf,
}

fn fixture() -> Fixture {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap().join("repo");
    let work_dir = root.join(".loom/work");
    fs::create_dir_all(work_dir.join("stages")).unwrap();
    TestRepo::builder().no_seed().init_in(&root);
    crate::git::worktree::capture_main_identity(&root, &work_dir).unwrap();
    fs::write(root.join(".gitignore"), ".loom/\n.worktrees/\n").unwrap();
    fs::create_dir_all(root.join("docs/loom/knowledge")).unwrap();
    let section = |body: &str| format!("# Patterns\n\n## Retries\n\n{body}\n");
    fs::write(root.join(PATTERNS), section("Retry with backoff.")).unwrap();
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "base"]);
    let worktree = root.join(".worktrees").join("knowledge-edit");
    let path = worktree.to_str().unwrap();
    git(
        &root,
        &["worktree", "add", "-q", "-b", "loom/knowledge-edit", path],
    );
    let edited = section("Retry with capped exponential backoff.");
    fs::write(worktree.join(PATTERNS), edited).unwrap();
    git(&worktree, &["commit", "-q", "-am", "edit a knowledge file"]);
    Fixture {
        _temp: temp,
        work_dir,
        worktree,
    }
}

fn stage(id: &str, stage_type: StageType, files: &[&str]) -> Stage {
    Stage {
        id: id.to_string(),
        name: id.to_string(),
        status: StageStatus::Executing,
        stage_type,
        files: files.iter().map(|file| (*file).to_string()).collect(),
        ..Stage::default()
    }
}

/// The knowledge check's outcome on the full completion checks and on the
/// static gates. Only that check is under test: every other outcome is ignored.
fn knowledge_outcomes(fixture: &Fixture, stage: &Stage) -> [Result<()>; 2] {
    let worktree: &Path = &fixture.worktree;
    let checks = VerificationChecks {
        stage,
        stage_id: &stage.id,
        acceptance_dir: Some(worktree),
        worktree_root: Some(worktree),
        daemon_gates: true,
        fail_closed: false,
        cache: None,
        expected_policy: None,
        emit: |_, _| {},
        work_dir: &fixture.work_dir,
    };
    let mut full = None;
    let ran = run_checks_with(
        &checks,
        &mut |label, checked| {
            if label == KNOWLEDGE_LABEL {
                full = Some(checked);
            }
            Ok(())
        },
        None,
    );
    ran.expect("the completion checks run");
    let mut gates = None;
    let ran = run_static(&checks, &mut |label, checked| {
        if label == KNOWLEDGE_LABEL {
            gates = Some(checked);
        }
        Ok(())
    });
    ran.expect("the static gates run");
    let full = full.expect("the completion checks ran the knowledge check");
    [
        full,
        gates.expect("the static gates ran the knowledge check"),
    ]
}

#[test]
fn a_knowledge_diff_is_rejected_on_every_completion_path() {
    let fixture = fixture();
    for refused in [
        stage("knowledge-std", StageType::Standard, &[]),
        stage("knowledge-iv", StageType::IntegrationVerify, &[]),
    ] {
        let [full, gates] = knowledge_outcomes(&fixture, &refused);
        for (path, outcome) in [("completion checks", full), ("static gates", gates)] {
            let error = outcome.expect_err("a knowledge diff must fail this stage type");
            let message = format!("{error:#}");
            let case = format!("{:?} on the {path}", refused.stage_type);
            assert!(message.contains(&refused.id), "{case}: {message}");
            assert!(message.contains(PATTERNS), "{case}: {message}");
        }
    }
    let distill = stage(
        "knowledge-distill",
        StageType::KnowledgeDistill,
        &["docs/loom/knowledge/**"],
    );
    let [full, gates] = knowledge_outcomes(&fixture, &distill);
    full.expect("a distill stage passes the completion checks");
    gates.expect("a distill stage passes the static gates");
}

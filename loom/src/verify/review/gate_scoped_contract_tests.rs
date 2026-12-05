//! Contract (D5): a scoped review round never satisfies the review gate,
//! however clean it is; an unscoped round at the same fingerprint does.

use std::path::PathBuf;

use tempfile::TempDir;

use crate::models::stage::{Stage, StageType};
use crate::verify::contracts::test_support::{contract_worktree, CONTRACT_FILE};
use crate::verify::review::fingerprint::{self, ChangeFingerprint};
use crate::verify::review::gate::check;
use crate::verify::review::store::{next_round, write_round, ReviewRound, RECORD_VERSION};

const STAGE: &str = "s1";

struct Fixture {
    _tmp: TempDir,
    work_dir: PathBuf,
    worktree: PathBuf,
    stage: Stage,
}

fn fixture() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let work_dir = tmp.path().join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), STAGE);
    let stage = Stage {
        id: STAGE.to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    Fixture {
        _tmp: tmp,
        work_dir,
        worktree,
        stage,
    }
}

/// A round with no findings at `at`, covering `scope` when it is set.
fn round(number: u32, at: &ChangeFingerprint, scope: Option<Vec<String>>) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("agent-{number}"),
        harvested_at: chrono::Utc::now(),
        fingerprint: at.value.clone(),
        base: at.base.clone(),
        behaviour: at.behaviour.clone(),
        files: at.files.clone(),
        malformed: None,
        scope,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

#[test]
fn a_clean_scoped_round_does_not_satisfy_the_gate() {
    let fx = fixture();
    let current = fingerprint::compute(&fx.worktree, "main").unwrap();
    let first = next_round(&fx.work_dir, STAGE).unwrap();
    let scoped = round(first, &current, Some(vec![CONTRACT_FILE.to_string()]));
    write_round(&fx.work_dir, STAGE, &scoped).unwrap();

    let error =
        check(&fx.stage, &fx.work_dir, &current).expect_err("a scoped round satisfied the gate");
    let text = format!("{error:#}");
    assert!(
        text.contains("no well-formed review round is recorded"),
        "{text}"
    );
    assert!(text.contains("scoped"), "{text}");

    let second = next_round(&fx.work_dir, STAGE).unwrap();
    write_round(&fx.work_dir, STAGE, &round(second, &current, None)).unwrap();
    check(&fx.stage, &fx.work_dir, &current)
        .unwrap_or_else(|error| panic!("an unscoped clean round was refused: {error:#}"));
}

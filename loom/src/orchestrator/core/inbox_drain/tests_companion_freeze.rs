//! The freeze of a companion contract writer through the whole relay.
//!
//! The stage's `session` is its implementation session and the writer is named
//! only in `unit_record.contract_session`, so the inbox's owner check and the
//! freeze's submission check must both accept the second pointer.

use std::path::Path;

use chrono::Utc;
use serde_json::{json, Value};

use crate::fs::stage_store::save_stage;
use crate::host_verify::store::load_current;
use crate::host_verify::JobKind;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::relay::RequestKind;
use crate::test_git::git;
use crate::verify::contracts::test_support::{contract_stage, contract_worktree, write_files};

use super::test_support::{fixture, Fixture, STAGE};
use super::{run_pass, Settle};

/// An executing stage whose `session` is a Stage session and whose contract
/// writer is a second session, over a worktree holding the contract file.
struct Companion {
    fx: Fixture,
    implementer: Session,
    writer: Session,
    /// The stage's merge base, behind the worktree's HEAD.
    base: String,
    /// The writer's freeze request against `base`.
    payload: Value,
}

fn companion() -> Companion {
    let fx = fixture();
    let worktree = contract_worktree(&fx.repo_root, STAGE);
    let base = git(&worktree, &["rev-parse", "HEAD"]);
    commit_outside_the_contracts(&worktree);
    assert_ne!(git(&worktree, &["rev-parse", "HEAD"]), base);

    let implementer = fx.record(SessionType::Stage, SessionStatus::Running);
    let writer = fx.record(SessionType::Contract, SessionStatus::Running);
    let mut stage = contract_stage(STAGE, &implementer.id);
    stage.unit_record.contract_session = Some(writer.id.clone());
    save_stage(&stage, &fx.work_dir).unwrap();

    let tree_digest =
        crate::host_verify::digest::freeze_digest(&fx.work_dir, STAGE, &worktree).unwrap();
    let payload = json!({
        "request": "freeze_contracts",
        "head": base,
        "tree_digest": tree_digest,
    });
    Companion {
        fx,
        implementer,
        writer,
        base,
        payload,
    }
}

fn commit_outside_the_contracts(worktree: &Path) {
    write_files(worktree, &[("src/lib.rs", "pub fn x() {}\n")]);
    git(worktree, &["add", "src/lib.rs"]);
    let commit = ["-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", "x"];
    git(worktree, &commit);
}

/// Relay the freeze request as `record`, drain once, and return its outcome.
fn relay_freeze(case: &Companion, record: &Session) -> Settle {
    let entry = case
        .fx
        .relay(record, RequestKind::FreezeContracts, case.payload.clone());
    let mut host = case.fx.host(true);
    let report = run_pass(&mut host, &case.fx.tick(Utc::now()));
    let found = report.settled.into_iter().find(|(id, _)| *id == entry.id);
    found.expect("the request is settled").1
}

#[test]
fn a_companion_writers_freeze_passes_the_whole_relay() {
    let case = companion();
    let unnamed = case
        .fx
        .record(SessionType::Contract, SessionStatus::Running);
    let not_a_writer = format!(
        "a {} session may not relay a '{}' request",
        SessionType::Stage,
        RequestKind::FreezeContracts
    );
    let not_named = format!(
        "session '{}' is not the active session of stage '{STAGE}' or its contract writer",
        unnamed.id
    );
    for (record, refusal) in [(&case.implementer, not_a_writer), (&unnamed, not_named)] {
        assert_eq!(relay_freeze(&case, record), Settle::Refused(refusal));
        assert_eq!(load_current(&case.fx.work_dir, STAGE).unwrap(), None);
    }

    let settled = relay_freeze(&case, &case.writer);

    assert!(matches!(settled, Settle::Applied(Some(_))), "{settled:?}");
    let job = load_current(&case.fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(job.kind, JobKind::Freeze);
    assert_eq!(job.session_id, case.writer.id);
    assert_eq!(job.head, case.base);
    assert_eq!(json!(job.tree_digest), case.payload["tree_digest"]);
}

/// A freeze binds the writer's files and runs in the base checkout, so the
/// implementation session's native workers do not hold it.
#[test]
fn a_companion_writers_freeze_passes_while_the_implementer_runs_a_native_worker() {
    let case = companion();
    crate::host_verify::submit::native_hold_tests::seed_owned(
        &case.fx.work_dir,
        STAGE,
        &case.implementer.id,
    );

    let settled = relay_freeze(&case, &case.writer);

    assert!(matches!(settled, Settle::Applied(Some(_))), "{settled:?}");
    let job = load_current(&case.fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(job.kind, JobKind::Freeze);
}

use super::park_tests::{assert_ownership_unknown, block, fixture};
use crate::fs::session_files::load_session_exact;
use crate::models::session::SessionStatus;
use crate::models::stage::StageStatus;
use crate::orchestrator::core::Orchestrator;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::subagent_lifecycle::claude_running::tests::write_start;
use crate::subagent_lifecycle::store::{replay, ChildDisposition};
use crate::subagent_lifecycle::tests::append_idle_teammate;
use crate::test_stand_in::{orphan, require_orphan_signals};
use std::path::Path;

pub(super) fn corrupt_child_journal(work: &Path) {
    let dir = work.join("subagents/test-stage");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lifecycle.jsonl"), "{bad}\n").unwrap();
}

#[test]
fn active_child_forbids_takedown() {
    require_orphan_signals!();
    let mut fixture = fixture(2);
    let stand_in = orphan();
    let pid = stand_in.pid();
    write_test_pid_identity(&fixture.work, &fixture.session, pid).unwrap();
    append_idle_teammate(&fixture.work, "test-stage", &fixture.session.id).unwrap();
    block(&mut fixture);

    assert!(crate::process::is_process_alive(pid));
    assert_eq!(
        (
            crate::fs::stage_store::load_stage("test-stage", &fixture.work)
                .unwrap()
                .status,
            load_session_exact(&fixture.work, &fixture.session.id)
                .unwrap()
                .unwrap()
                .status
        ),
        (StageStatus::Executing, SessionStatus::Running)
    );
    assert_eq!(
        load_session_exact(&fixture.work, &fixture.session.id)
            .unwrap()
            .unwrap()
            .status,
        SessionStatus::Running
    );
}

#[test]
fn unknown_child_escalates_without_kill() {
    require_orphan_signals!();
    let mut fixture = fixture(2);
    let stand_in = orphan();
    let pid = stand_in.pid();
    write_test_pid_identity(&fixture.work, &fixture.session, pid).unwrap();
    corrupt_child_journal(&fixture.work);
    block(&mut fixture);

    assert!(crate::process::is_process_alive(pid));
    assert_ownership_unknown(&fixture);
}

#[test]
fn lifecycle_disposition_covers_no_children_active_and_unknown_journals() {
    let fixture = fixture(1);
    let disposition = || {
        replay(&fixture.work)
            .unwrap()
            .session_child_disposition("test-stage", &fixture.session.id)
    };
    assert_eq!(disposition(), ChildDisposition::NoChildren);
    append_idle_teammate(&fixture.work, "test-stage", &fixture.session.id).unwrap();
    assert_eq!(disposition(), ChildDisposition::Active);
    corrupt_child_journal(&fixture.work);
    assert!(matches!(disposition(), ChildDisposition::Unknown(_)));
}

#[test]
fn an_unpaired_subagent_start_is_an_active_child_until_it_is_too_old() {
    let fixture = fixture(1);
    let disposition = || {
        Orchestrator::session_child_disposition_in(&fixture.work, "test-stage", &fixture.session.id)
    };
    assert_eq!(disposition(), ChildDisposition::NoChildren);

    let old = chrono::Utc::now() - chrono::Duration::hours(6);
    write_start(
        &fixture.work,
        "test-stage",
        &fixture.session.id,
        "parent-a",
        "agent-old",
        old,
    )
    .unwrap();
    assert_eq!(disposition(), ChildDisposition::NoChildren);

    write_start(
        &fixture.work,
        "test-stage",
        &fixture.session.id,
        "parent-a",
        "agent-new",
        chrono::Utc::now(),
    )
    .unwrap();
    assert_eq!(disposition(), ChildDisposition::Active);
}

#[test]
#[serial_test::serial]
fn park_native_active_worker_forbids_takedown() {
    require_orphan_signals!();
    let mut fixture = fixture(2);
    let stand_in = orphan();
    let pid = stand_in.pid();
    write_test_pid_identity(&fixture.work, &fixture.session, pid).unwrap();
    crate::host_verify::submit::native_hold_tests::seed(&fixture.work, "test-stage");
    block(&mut fixture);
    assert!(crate::process::is_process_alive(pid));
    assert_eq!(
        load_session_exact(&fixture.work, &fixture.session.id)
            .unwrap()
            .unwrap()
            .status,
        SessionStatus::Running
    );
    assert_eq!(
        crate::fs::stage_store::load_stage("test-stage", &fixture.work)
            .unwrap()
            .status,
        StageStatus::Executing
    );
}

#[test]
#[serial_test::serial]
fn park_native_unverified_worker_escalates_ownership() {
    require_orphan_signals!();
    let mut fixture = fixture(2);
    let stand_in = orphan();
    let pid = stand_in.pid();
    write_test_pid_identity(&fixture.work, &fixture.session, pid).unwrap();
    let dir = crate::host_verify::submit::native_hold_tests::seed(&fixture.work, "test-stage");
    crate::native_worker::store::EventLog::open(&dir)
        .unwrap()
        .append(
            crate::native_worker::model::NativeEvent::OwnershipUnverified {
                detail: "unknown".into(),
            },
        )
        .unwrap();
    block(&mut fixture);
    assert!(crate::process::is_process_alive(pid));
    assert_ownership_unknown(&fixture);
}

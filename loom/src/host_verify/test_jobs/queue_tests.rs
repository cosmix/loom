//! Admission of a test job: what is queued, what is refused and as what.

use std::os::unix::fs::symlink;

use serial_test::serial;

use super::refusals::allow_unconfined;
use super::tests::request;
use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::update_stage;
use crate::host_verify::new_job_id;
use crate::host_verify::tests_complete_support::{Fixture, SESSION, STAGE};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{CommandConfinement, Stage, StageStatus, StageType};

const SCOPED: &str = "go test ./orders/... -run TestPrice";

#[test]
#[serial]
fn a_chosen_job_id_is_queued_once_for_a_host_caller() {
    let fx = standard();
    let id = new_job_id();
    let expected = TestSubmission::Queued { job_id: id.clone() };
    assert_eq!(
        submit_as(&fx.work_dir, &request("true"), &id).unwrap(),
        expected
    );
    assert_eq!(
        submit_as(&fx.work_dir, &request("true"), &id).unwrap(),
        expected
    );
    assert_eq!(job_ids(&fx.work_dir, STAGE).unwrap(), [id.as_str()]);
    assert!(load_record(&fx.work_dir, STAGE, &id)
        .unwrap()
        .unwrap()
        .requests
        .is_empty());
}

#[test]
#[serial]
fn a_chosen_id_is_validated() {
    let fx = standard();
    assert!(submit_as(&fx.work_dir, &request("true"), "../x").is_err());
    assert!(!fx.work_dir.join(VERIFICATION_DIR).exists());
}

fn standard() -> Fixture {
    Fixture::new(StageType::Standard, 2)
}

fn edit_stage(fx: &Fixture, edit: impl FnOnce(&mut Stage)) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        edit(stage);
        Ok(())
    })
    .expect("update the stage");
}

fn queued(fx: &Fixture, request: &TestRequest) -> String {
    match submit(&fx.work_dir, request).expect("submit") {
        TestSubmission::Queued { job_id } => job_id,
        TestSubmission::Refused(refusal) => panic!("expected Queued, got {refusal:?}"),
    }
}

/// The refusal of `request`, which leaves no job behind.
fn refused(fx: &Fixture, request: &TestRequest) -> TestRefusal {
    let before = job_ids(&fx.work_dir, STAGE).expect("list the jobs");
    match submit(&fx.work_dir, request).expect("submit") {
        TestSubmission::Refused(refusal) => {
            assert_eq!(job_ids(&fx.work_dir, STAGE).unwrap(), before);
            refusal
        }
        TestSubmission::Queued { job_id } => panic!("expected Refused, got job {job_id}"),
    }
}

#[test]
#[serial]
fn a_queued_test_job_lives_under_tests_and_nowhere_else() {
    let fx = standard();
    let asked = TestRequest {
        tag: Some("unit-1".to_string()),
        ..request("true")
    };
    let job = queued(&fx, &asked);
    assert_eq!(store::load_current(&fx.work_dir, STAGE).unwrap(), None);
    assert!(store::job_ids(&fx.work_dir, STAGE).unwrap().is_empty());
    assert_eq!(job_ids(&fx.work_dir, STAGE).unwrap(), [job.as_str()]);
    let record = load_record(&fx.work_dir, STAGE, &job).unwrap().unwrap();
    assert_eq!(record.state, JobState::Queued);
    assert!(record.requests.is_empty() && record.session_id.is_empty());
    assert_eq!(
        load_request(&fx.work_dir, STAGE, &job).unwrap(),
        Some(asked)
    );
}

#[test]
#[serial]
fn inherit_is_refused_as_permanent() {
    let fx = standard();
    edit_stage(&fx, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    });
    let refusal = refused(&fx, &request("true"));
    assert_eq!(refusal.kind, RefusalKind::Permanent);
    assert!(refusal.reason.contains("inherit"), "{}", refusal.reason);

    let guard = allow_unconfined();
    queued(&fx, &request("true"));
    drop(guard);
    refused(&fx, &request("true"));
}

#[test]
#[serial]
fn a_knowledge_stage_is_refused() {
    let fx = Fixture::new(StageType::Knowledge, 2);
    let refusal = refused(&fx, &request("true"));
    assert_eq!(refusal.kind, RefusalKind::Permanent);
    assert!(refusal.reason.contains("knowledge stage"));
}

#[test]
#[serial]
fn an_unknown_stage_is_refused_and_leaves_no_directory() {
    let fx = standard();
    for stage_id in ["no-such-stage", "../stage-a", ""] {
        let asked = TestRequest {
            stage_id: stage_id.to_string(),
            ..request("true")
        };
        match submit(&fx.work_dir, &asked).unwrap() {
            TestSubmission::Refused(refusal) => assert_eq!(refusal.kind, RefusalKind::Permanent),
            other => panic!("{stage_id:?}: {other:?}"),
        }
    }
    assert!(!fx.work_dir.join(VERIFICATION_DIR).exists());
}

#[test]
#[serial]
fn a_dir_outside_the_worktree_is_refused() {
    let fx = standard();
    let inside = fx.worktree.join("orders");
    std::fs::create_dir(&inside).unwrap();
    std::fs::write(fx.worktree.join("file"), "").unwrap();
    symlink(&fx.repo, fx.worktree.join("out")).unwrap();
    symlink(&inside, fx.worktree.join("in")).unwrap();
    let absolute = inside.to_str().unwrap();
    let refused_dirs = [
        "..",
        "orders/../..",
        absolute,
        "out",
        "out/.git",
        "absent",
        "file",
    ];
    for dir in refused_dirs {
        let asked = TestRequest {
            dir: dir.into(),
            ..request("true")
        };
        assert_eq!(refused(&fx, &asked).kind, RefusalKind::Permanent, "{dir}");
    }
    for dir in ["", ".", "orders", "in"] {
        let asked = TestRequest {
            dir: dir.into(),
            ..request("true")
        };
        queued(&fx, &asked);
    }
}

#[test]
#[serial]
fn a_timeout_out_of_range_is_refused() {
    let fx = standard();
    for (timeout_secs, accepted) in [(0, false), (3601, false), (u64::MAX, false), (3600, true)] {
        let asked = TestRequest {
            timeout_secs,
            ..request("true")
        };
        if accepted {
            queued(&fx, &asked);
        } else {
            assert_eq!(refused(&fx, &asked).kind, RefusalKind::Permanent);
        }
    }
}

#[test]
#[serial]
fn an_empty_nul_or_oversized_command_is_refused() {
    let fx = standard();
    let large = "w".repeat(wire::MAX_REQUEST_BYTES + 1);
    for command in ["", "  ", "a\0b", &large] {
        assert_eq!(refused(&fx, &request(command)).kind, RefusalKind::Permanent);
    }
}

#[test]
#[serial]
fn a_full_run_is_refused_in_a_standard_stage_and_names_a_scoped_form() {
    let fx = standard();
    fx.add_standard_peer();
    for (command, scoped) in [
        ("cargo test", "-- --exact"),
        ("go test ./...", "-run"),
        ("pytest", "::"),
    ] {
        let refusal = refused(&fx, &request(command));
        assert_eq!(refusal.kind, RefusalKind::Permanent, "{command}");
        for expected in [command, "integration-verify", scoped] {
            assert!(refusal.reason.contains(expected), "{}", refusal.reason);
        }
    }
}

#[test]
#[serial]
fn a_package_script_is_read_in_the_requested_directory() {
    let fx = standard();
    let web = fx.worktree.join("web");
    std::fs::create_dir(&web).unwrap();
    let manifest = r#"{"scripts": {"test": "vitest run"}}"#;
    std::fs::write(web.join("package.json"), manifest).unwrap();
    let asked = TestRequest {
        dir: "web".into(),
        ..request("npm test")
    };
    assert!(refused(&fx, &asked).reason.contains("vitest"));
    queued(&fx, &request("npm test"));
}

#[test]
#[serial]
fn a_scoped_run_is_queued() {
    queued(&standard(), &request(SCOPED));
}

#[test]
#[serial]
fn a_full_run_is_queued_in_integration_verify() {
    let fx = Fixture::new(StageType::IntegrationVerify, 2);
    queued(&fx, &request("go test ./..."));
}

#[test]
#[serial]
fn an_unrecognised_command_is_queued() {
    queued(&standard(), &request("make check"));
}

#[test]
#[serial]
fn the_thirteenth_live_job_is_refused_as_capacity() {
    let fx = standard();
    for _ in 0..wire::MAX_LIVE_TEST_JOBS {
        queued(&fx, &request(SCOPED));
    }
    let refusal = refused(&fx, &request(SCOPED));
    assert_eq!(refusal.kind, RefusalKind::Capacity);
    assert!(refusal.reason.contains("12 test jobs"));
    assert_eq!(cancel_live(&fx.work_dir, STAGE, "over").unwrap(), 12);
    queued(&fx, &request(SCOPED));
}

#[test]
#[serial]
fn a_claimed_job_id_is_queued_once() {
    let fx = standard();
    let (request_id, job_id) = (crate::relay::new_request_id(), new_job_id());
    let claim = Claim {
        request_id: Some(&request_id),
        job_id: &job_id,
    };
    let queue = || queue_test_job(&fx.work_dir, &request("true"), Some(&claim)).unwrap();
    let expected = TestSubmission::Queued {
        job_id: job_id.clone(),
    };
    assert_eq!(queue(), expected);
    let record = load_record(&fx.work_dir, STAGE, &job_id).unwrap().unwrap();
    assert_eq!(record.requests, [request_id.as_str()]);

    assert_eq!(queue(), expected);
    // The job exists, so a stage that moved on does not turn it into a refusal.
    edit_stage(&fx, |stage| stage.status = StageStatus::Blocked);
    assert_eq!(queue(), expected);

    assert_eq!(job_ids(&fx.work_dir, STAGE).unwrap(), [job_id.as_str()]);
    let after = load_record(&fx.work_dir, STAGE, &job_id).unwrap();
    assert_eq!(after, Some(record), "the record is left as it was");
}

#[test]
#[serial]
fn a_stage_with_no_agent_on_record_is_not_live() {
    let fx = standard();
    queued(&fx, &request("true"));
    let mut session = load_session_exact(&fx.work_dir, SESSION).unwrap().unwrap();
    session.status = SessionStatus::Crashed;
    save_session(&session, &fx.work_dir).unwrap();
    assert_eq!(refused(&fx, &request("true")).kind, RefusalKind::NotLive);

    // A record that does not read is unknown, and unknown refuses nothing.
    let damaged = fx.work_dir.join(format!("sessions/{SESSION}.md"));
    std::fs::write(damaged, "not a session").unwrap();
    queued(&fx, &request("true"));
    edit_stage(&fx, |stage| stage.session = None);
    assert_eq!(refused(&fx, &request("true")).kind, RefusalKind::NotLive);
}

#[test]
#[serial]
fn a_stage_that_is_not_executing_is_not_live() {
    let fx = standard();
    edit_stage(&fx, |stage| stage.status = StageStatus::WaitingForInput);
    queued(&fx, &request("true"));
    edit_stage(&fx, |stage| stage.status = StageStatus::Blocked);
    assert_eq!(refused(&fx, &request("true")).kind, RefusalKind::NotLive);
}

#[test]
#[serial]
fn a_running_contract_writer_is_an_agent_of_the_stage() {
    let fx = standard();
    let mut session = load_session_exact(&fx.work_dir, SESSION).unwrap().unwrap();
    session.status = SessionStatus::Completed;
    save_session(&session, &fx.work_dir).unwrap();

    let mut writer = Session::new();
    writer.id = "writer-a".to_string();
    writer.session_type = SessionType::Contract;
    writer.assign_to_stage(STAGE.to_string());
    writer.status = SessionStatus::Running;
    save_session(&writer, &fx.work_dir).unwrap();
    edit_stage(&fx, |stage| {
        stage.unit_record.contract_session = Some(writer.id.clone());
    });

    queued(&fx, &request("true"));

    writer.status = SessionStatus::Completed;
    save_session(&writer, &fx.work_dir).unwrap();
    assert_eq!(refused(&fx, &request("true")).kind, RefusalKind::NotLive);
}

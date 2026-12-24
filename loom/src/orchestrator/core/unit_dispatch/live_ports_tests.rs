use std::fs;

use chrono::Duration;

use super::*;
use crate::fs::{session_files::save_session, stage_store::update_stage};
use crate::host_verify::test_jobs::TestRefusal;
use crate::host_verify::tests_complete_support::{git, Fixture, SESSION};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{units::Lane, StageType};
use crate::native_worker::model::{
    NativeEvent, NativeManifest, Outcome, Provider, NATIVE_DEADLINE_SECS,
};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::plan::schema::ContractSpec;
use crate::unit_claims::{ClaimState, UnitClaim, UnitClaims};
use crate::utils::sha256_hex;
use crate::verify::contracts::store::{
    write_freeze, FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION,
};

#[test]
fn changed_paths_leave_out_the_contract_scaffold() {
    for working_dir in [None, Some("web")] {
        let fixture = Fixture::new(StageType::Standard, 2);
        let mut stage = fixture.load_stage();
        stage.working_dir = working_dir.map(str::to_owned);
        stage.contracts = vec![ContractSpec {
            id: "cart".into(),
            file: "contract.rs".into(),
            test: None,
            runner: None,
            cwd: None,
            scenario: "Load a cart".into(),
            rejects: "An empty cart".into(),
        }];
        stage.harness = vec!["harness/*.rs".into()];
        let project = fixture.worktree.join(working_dir.unwrap_or("."));
        fs::create_dir_all(project.join("harness")).unwrap();
        for path in ["cart.rs", "contract.rs", "harness/setup.rs", "frozen.rs"] {
            fs::write(project.join(path), b"changed").unwrap();
        }
        write_freeze(
            &fixture.work_dir,
            &FreezeRecord {
                version: FREEZE_RECORD_VERSION,
                stage_id: stage.id.clone(),
                session_id: SESSION.into(),
                frozen_at: Utc::now(),
                base: fixture.head(),
                files: vec![FrozenFile {
                    path: "frozen.rs".into(),
                    sha256: sha256_hex(b"changed"),
                }],
                contracts: Vec::new(),
            },
            &[("frozen.rs".into(), b"changed".to_vec())],
        )
        .unwrap();
        let expected = if working_dir.is_some() {
            "web/cart.rs"
        } else {
            "cart.rs"
        };
        let ports = LivePorts::new(&fixture.work_dir);
        assert_eq!(
            ports.changed_paths(&fixture.work_dir, &stage).unwrap(),
            [expected]
        );
    }
}

#[test]
fn due_files_leave_out_a_file_the_stage_no_longer_changes() {
    let fixture = Fixture::new(StageType::Standard, 2);
    fs::write(fixture.repo.join("reverted.rs"), b"base").unwrap();
    git(&fixture.repo, &["add", "reverted.rs"]);
    git(&fixture.repo, &["commit", "-q", "-m", "add source at base"]);
    git(&fixture.worktree, &["merge", "--ff-only", "main"]);

    let reverted = fixture.worktree.join("reverted.rs");
    let kept = fixture.worktree.join("kept.rs");
    fs::write(&reverted, b"changed").unwrap();
    fs::write(&kept, b"first").unwrap();
    fixture.record_review(false);
    fs::write(&reverted, b"base").unwrap();
    fs::write(&kept, b"second").unwrap();

    let ports = LivePorts::new(&fixture.work_dir);
    let stage = fixture.load_stage();
    let rounds = load_rounds(&fixture.work_dir, &stage.id).unwrap();
    let (repo, target) = stage_worktree_and_target(&fixture.work_dir, &stage).unwrap();
    let current = fingerprint::compute_local(&repo, &target).unwrap();
    let exempt = Exempt::for_stage(&stage, &fixture.work_dir, &rounds, &current);
    assert_eq!(
        coverage::due_files(&rounds, &current, &exempt),
        ["kept.rs", "reverted.rs"]
    );
    assert_eq!(
        ports.due_files(&fixture.work_dir, &stage).unwrap(),
        ["kept.rs"]
    );
}

#[test]
fn a_running_contract_session_is_out_and_a_finished_one_is_not() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let ports = LivePorts::new(&fixture.work_dir);
    let mut stage = fixture.load_stage();
    assert!(!ports.contract_writer_out(&fixture.work_dir, &stage));

    let mut writer = Session::new();
    writer.id = "contract-writer".into();
    writer.session_type = SessionType::Contract;
    writer.assign_to_stage(stage.id.clone());
    writer.status = SessionStatus::Running;
    stage.unit_record.contract_session = Some(writer.id.clone());
    assert!(!ports.contract_writer_out(&fixture.work_dir, &stage));
    save_session(&writer, &fixture.work_dir).unwrap();
    assert!(ports.contract_writer_out(&fixture.work_dir, &stage));

    writer.status = SessionStatus::Completed;
    save_session(&writer, &fixture.work_dir).unwrap();
    assert!(!ports.contract_writer_out(&fixture.work_dir, &stage));
}

fn invocation(fixture: &Fixture, created_at: DateTime<Utc>) -> NativeManifest {
    NativeManifest {
        v: 1,
        stage_id: fixture.load_stage().id,
        unit_id: "cart".into(),
        invocation_id: format!("inv-{:032x}", 1),
        owner_session_id: SESSION.into(),
        workspace_root: fixture.worktree.clone(),
        brief_path: fixture.worktree.join("brief.md"),
        brief_sha256: sha256_hex(b"brief"),
        model: "gpt-5.4".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at,
        provider: Provider::Codex,
        subagents: false,
        subagents_off: None,
    }
}

#[test]
fn a_start_is_found_by_its_time() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let ports = LivePorts::new(&fixture.work_dir);
    let since = Utc::now() - Duration::seconds(2);
    let manifest = invocation(&fixture, since + Duration::seconds(1));
    let dir = create_invocation(&fixture.work_dir, &manifest, b"brief").unwrap();
    let mut events = EventLog::open(&dir).unwrap();
    events
        .append(NativeEvent::TurnStarted {
            turn_id: "turn".into(),
        })
        .unwrap();
    let find = |since| {
        ports
            .native_since(
                &fixture.work_dir,
                &manifest.stage_id,
                &manifest.unit_id,
                since,
            )
            .unwrap()
    };
    assert_eq!(
        find(since).as_deref(),
        Some(manifest.invocation_id.as_str())
    );
    assert_eq!(
        find(manifest.created_at).as_deref(),
        Some(manifest.invocation_id.as_str())
    );
    assert_eq!(find(manifest.created_at + Duration::seconds(1)), None);

    events
        .append(NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        })
        .unwrap();
    events
        .append(NativeEvent::OwnershipReleased {
            by: "supervisor".into(),
        })
        .unwrap();
    assert_eq!(
        find(since).as_deref(),
        Some(manifest.invocation_id.as_str())
    );
}

#[test]
fn the_refusal_kinds_map_by_kind() {
    assert_eq!(
        submit_answer(TestSubmission::Queued {
            job_id: "job".into()
        }),
        SubmitAnswer::Queued
    );
    let reason = "same refusal text";
    for (kind, expected) in [
        (RefusalKind::Capacity, SubmitAnswer::Full),
        (RefusalKind::NotLive, SubmitAnswer::Full),
        (RefusalKind::Permanent, SubmitAnswer::Refused(reason.into())),
    ] {
        let refused = TestSubmission::Refused(TestRefusal {
            kind,
            reason: reason.into(),
        });
        assert_eq!(submit_answer(refused), expected);
    }
}

fn held_unit(id: &str) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec![format!("{id}.rs")],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "brief.md".into(),
        after: Vec::new(),
        lane: Lane::CodexTerra,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

#[test]
fn a_held_unit_is_named_and_an_absent_record_holds_nothing() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let ports = LivePorts::new(&fixture.work_dir);
    let mut stage = fixture.load_stage();
    stage.unit_record.units = ["held", "unrecorded"].map(held_unit).into();
    update_stage(&stage.id, &fixture.work_dir, |record| {
        record.unit_record.units = stage.unit_record.units.clone();
        Ok(())
    })
    .unwrap();
    let held = || ports.held_units(&fixture.work_dir, &stage.id).unwrap();
    assert!(held().is_empty());

    unit_claims::save(
        &fixture.work_dir,
        &UnitClaims {
            stage_id: stage.id.clone(),
            units: ["held", "removed"]
                .into_iter()
                .map(|id| {
                    (
                        id.into(),
                        UnitClaim {
                            state: ClaimState::Held,
                            failures: Vec::new(),
                            amended: None,
                            brief: "brief.md".into(),
                        },
                    )
                })
                .collect(),
            notes: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(held(), HashSet::from(["held".into()]));
}

#[test]
fn an_unreadable_cancel_request_is_an_error_and_not_an_absent_one() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let ports = LivePorts::new(&fixture.work_dir);
    let manifest = invocation(&fixture, Utc::now());
    let dir = create_invocation(&fixture.work_dir, &manifest, b"brief").unwrap();
    let read = || {
        let (stage, id) = (&manifest.stage_id, &manifest.invocation_id);
        ports.native_unit(&fixture.work_dir, stage, id)
    };
    assert!(read().unwrap().unwrap().1.is_none());

    fs::create_dir_all(dir.join("control")).unwrap();
    fs::write(dir.join("control/cancel.json"), b"{").unwrap();
    assert!(read().is_err());
}

#[test]
fn an_unreadable_contract_session_record_counts_as_out() {
    let fixture = Fixture::new(StageType::Standard, 2);
    let ports = LivePorts::new(&fixture.work_dir);
    let mut stage = fixture.load_stage();
    stage.unit_record.contract_session = Some("contract-writer".into());
    let sessions = fixture.work_dir.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    fs::write(sessions.join("contract-writer.md"), b"not a record").unwrap();

    assert!(ports.contract_writer_out(&fixture.work_dir, &stage));
}

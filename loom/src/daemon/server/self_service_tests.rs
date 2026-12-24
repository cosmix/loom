//! Stage ownership and the self-service request policy of `self_service.rs`.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{save_stage, update_stage};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageStatus};
use anyhow::Result;
use std::path::Path;
use tempfile::TempDir;

/// The rule a socket dispute keeps: the stage session only.
fn session_owns_stage(work_dir: &Path, stage_id: &str, session_id: &str) -> Result<()> {
    session_owns_stage_as(work_dir, stage_id, session_id, DISPUTE_KINDS)
}

fn dispute(session_id: &str) -> Request {
    Request::DisputeCriteria {
        auth_token: "t".to_string(),
        stage_id: "build-api".to_string(),
        session_id: session_id.to_string(),
        field: crate::models::dispute::CriterionField::Acceptance,
        criterion_indices: vec![0],
        owner_stage: None,
        more_owners: Vec::new(),
        reason: "r".to_string(),
        evidence_commit: None,
        failure_output: None,
    }
}

fn file_dispute(session_id: &str) -> Request {
    Request::FileDispute {
        auth_token: "t".to_string(),
        stage_id: "build-api".to_string(),
        session_id: session_id.to_string(),
        kind: crate::models::dispute::DisputeKind::Contract {
            contract_ids: vec!["rejects-x".to_string()],
            replacements: Vec::new(),
        },
        reason: "r".to_string(),
        evidence_commit: None,
    }
}

fn active_pair(work_dir: &Path, stage_id: &str) -> Session {
    let mut session = Session::new();
    session.assign_to_stage(stage_id.to_string());
    session.status = SessionStatus::Running;
    let mut stage = Stage::new(stage_id.to_string(), None);
    stage.id = stage_id.to_string();
    stage.status = StageStatus::Executing;
    stage.session = Some(session.id.clone());
    save_stage(&stage, work_dir).unwrap();
    save_session(&session, work_dir).unwrap();
    session
}

/// [`active_pair`] with a running contract writer beside the stage session.
/// Returns the writer.
fn companion_writer(work_dir: &Path, stage_id: &str) -> Session {
    active_pair(work_dir, stage_id);
    let mut writer = Session::new_contract(stage_id);
    writer.status = SessionStatus::Running;
    save_session(&writer, work_dir).unwrap();
    update_stage(stage_id, work_dir, |stage| {
        stage.unit_record.contract_session = Some(writer.id.clone());
        Ok(())
    })
    .unwrap();
    writer
}

fn observe(session_id: &str) -> Request {
    Request::ObserveChanges {
        auth_token: "t".to_string(),
        stage_id: "build-api".to_string(),
        session_id: session_id.to_string(),
    }
}

fn block(session_id: &str) -> Request {
    Request::BlockStage {
        auth_token: "t".to_string(),
        stage_id: "build-api".to_string(),
        session_id: session_id.to_string(),
        reason: "r".to_string(),
    }
}

#[test]
fn only_the_own_stage_requests_can_be_authorized_by_the_connection() {
    assert_eq!(Some("s1"), self_service_session(&block("s1")));
    assert_eq!(Some("s3"), self_service_session(&dispute("s3")));
    assert_eq!(Some("s5"), self_service_session(&file_dispute("s5")));
    assert_eq!(
        Some("s4"),
        self_service_session(&Request::FreezeContracts {
            auth_token: "t".to_string(),
            stage_id: "build-api".to_string(),
            session_id: "s4".to_string(),
            head: "a".repeat(40),
            tree_digest: "b".repeat(64),
            choices: Default::default(),
        })
    );

    // The default. A User RPC that is not about the caller's own stage has
    // no session to name and must stay behind the token.
    assert_eq!(Some("s6"), self_service_session(&observe("s6")));
    assert_eq!(
        None,
        self_service_session(&Request::Ping {
            auth_token: "t".to_string()
        })
    );
    assert_eq!(
        None,
        self_service_session(&Request::SubscribeLogs {
            auth_token: "t".to_string()
        })
    );
}

#[test]
fn ownership_is_enforced_for_the_session_scoped_requests() {
    assert_eq!(
        Some(("build-api", "s1", BLOCK_KINDS)),
        ownership_to_enforce(&block("s1"))
    );
    assert_eq!(
        Some(("build-api", "s1", DISPUTE_KINDS)),
        ownership_to_enforce(&dispute("s1"))
    );
    assert_eq!(
        Some(("build-api", "s1", DISPUTE_KINDS)),
        ownership_to_enforce(&file_dispute("s1"))
    );
    assert_eq!(
        Some(("build-api", "s1", OBSERVE_KINDS)),
        ownership_to_enforce(&observe("s1"))
    );
    // Nothing to prove when no session is named: the token carried it.
    assert_eq!(None, ownership_to_enforce(&block("")));
    assert_eq!(None, ownership_to_enforce(&observe("")));
}

#[test]
fn a_contract_session_may_block_its_stage_but_not_dispute() {
    let temp = TempDir::new().unwrap();
    let session = companion_writer(temp.path(), "build-api");

    for (request, admitted) in [
        (block(&session.id), true),
        (dispute(&session.id), false),
        (file_dispute(&session.id), false),
    ] {
        let (stage_id, session_id, kinds) = ownership_to_enforce(&request).unwrap();
        let owns = session_owns_stage_as(temp.path(), stage_id, session_id, kinds);
        assert_eq!(owns.is_ok(), admitted, "{request:?}");
    }
}

/// The stage record names the finished worker while a resolver works its merge.
/// The resolver may ask for the fingerprint its reviewer's round records, and
/// for nothing else; a resolver of another branch or a settled merge may not.
#[test]
fn a_merge_resolver_may_only_observe_the_stage_it_merges() {
    let temp = TempDir::new().unwrap();
    active_pair(temp.path(), "build-api");
    let resolver = |source: &str| {
        let mut session = Session::new_merge(source.to_string(), "main".to_string());
        session.assign_to_stage("build-api".to_string());
        session.status = SessionStatus::Running;
        save_session(&session, temp.path()).unwrap();
        session.id
    };
    let own = resolver("loom/build-api");
    let other = resolver("loom/other-stage");
    let admitted = |request: &Request| {
        let (stage_id, session_id, kinds) = ownership_to_enforce(request).unwrap();
        session_owns_stage_as(temp.path(), stage_id, session_id, kinds).is_ok()
    };
    assert!(!admitted(&observe(&own)), "no merge is unresolved yet");

    for status in [StageStatus::MergeConflict, StageStatus::MergeBlocked] {
        update_stage("build-api", temp.path(), |stage| {
            stage.status = status.clone();
            Ok(())
        })
        .unwrap();
        assert!(admitted(&observe(&own)), "{status}");
        assert!(!admitted(&observe(&other)), "{status}");
        for request in [block(&own), dispute(&own), file_dispute(&own)] {
            assert!(!admitted(&request), "{status}: {request:?}");
        }
    }
}

#[test]
fn a_live_session_owns_only_its_own_stage() {
    let temp = TempDir::new().unwrap();
    let mine = active_pair(temp.path(), "build-api");
    let theirs = active_pair(temp.path(), "other-stage");

    assert!(session_owns_stage(temp.path(), "build-api", &mine.id).is_ok());
    // The escalation this check exists to stop: a genuinely live session
    // naming somebody else's stage.
    assert!(session_owns_stage(temp.path(), "other-stage", &mine.id).is_err());
    assert!(session_owns_stage(temp.path(), "build-api", &theirs.id).is_err());
}

#[test]
fn a_session_that_is_no_longer_running_owns_nothing() {
    let temp = TempDir::new().unwrap();
    let mut session = active_pair(temp.path(), "build-api");
    session.status = SessionStatus::Completed;
    save_session(&session, temp.path()).unwrap();

    let error = session_owns_stage(temp.path(), "build-api", &session.id)
        .unwrap_err()
        .to_string();

    assert!(error.contains("active running stage session"), "{error}");
}

#[test]
fn a_knowledge_session_owns_its_stage_only_where_knowledge_is_admitted() {
    let temp = TempDir::new().unwrap();
    let mut session = active_pair(temp.path(), "notes");
    session.session_type = SessionType::Knowledge;
    save_session(&session, temp.path()).unwrap();

    assert!(session_owns_stage(temp.path(), "notes", &session.id).is_err());
    let both = [SessionType::Stage, SessionType::Knowledge];
    assert!(session_owns_stage_as(temp.path(), "notes", &session.id, &both).is_ok());
}

#[test]
fn ids_shaped_like_paths_are_refused_before_any_file_is_touched() {
    let temp = TempDir::new().unwrap();
    active_pair(temp.path(), "build-api");

    assert!(session_owns_stage(temp.path(), "../../etc/passwd", "s1").is_err());
    assert!(session_owns_stage(temp.path(), "build-api", "../../etc/passwd").is_err());
}

#[test]
fn an_unknown_session_owns_nothing() {
    let temp = TempDir::new().unwrap();
    active_pair(temp.path(), "build-api");

    assert!(session_owns_stage(temp.path(), "build-api", "session-nope").is_err());
}

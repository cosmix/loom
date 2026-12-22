//! The completed arm of an in-session completion when units are held.

use std::fs;
use std::path::Path;
use std::time::Duration;

use tempfile::TempDir;

use super::*;
use crate::fs::stage_store::save_stage;
use crate::models::session::Session;
use crate::unit_claims::{save, state_path, ClaimState, UnitClaim, UnitClaims};

const STAGE: &str = "s1";
const JOB: &str = "11111111111111111111111111111111";

struct Fx {
    temp: TempDir,
    session: Session,
}

/// A completed stage whose job `JOB` the daemon applied as completed.
fn completed_job() -> Fx {
    let temp = TempDir::new().unwrap();
    let mut session = Session::new();
    session.id = "session-1".to_string();
    let mut stage = Stage {
        id: STAGE.to_string(),
        status: StageStatus::Completed,
        ..Stage::default()
    };
    stage.session = Some(session.id.clone());
    save_stage(&stage, temp.path()).unwrap();
    store::save_job_file(temp.path(), STAGE, JOB, APPLIED_MARKER, b"completed").unwrap();
    Fx { temp, session }
}

fn record() -> JobRecord {
    JobRecord {
        id: JOB.to_string(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: "session-1".to_string(),
        kind: JobKind::Complete,
        head: "c".repeat(40),
        tree_digest: String::new(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        state: JobState::Passed,
        requests: Vec::new(),
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
        at_base: false,
    }
}

fn printed(fx: &Fx) -> (i32, String) {
    let work: &Path = fx.temp.path();
    let site = WaitSite {
        work_dir: work,
        stage_id: STAGE,
        session_id: &fx.session.id,
        checkout: work,
        knowledge: false,
        kind: JobKind::Complete,
        cache: CachePolicy::Use,
        criteria: None,
        contracts: None,
        scratch_dir: work,
        budget: Duration::ZERO,
        at_base: false,
    };
    let mut out = Vec::new();
    let code = follow_application(&site, &record(), Duration::ZERO, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn a_completion_names_its_held_units_once() {
    let fx = completed_job();
    let claims = UnitClaims {
        stage_id: STAGE.to_string(),
        units: [
            (
                "u-py".to_string(),
                UnitClaim {
                    state: ClaimState::Held,
                    failures: vec!["path src/store/load.py is not tracked".to_string()],
                    amended: None,
                    brief: "doc/briefs/u-py.md".to_string(),
                },
            ),
            (
                "u-rust".to_string(),
                UnitClaim {
                    state: ClaimState::Resolved,
                    failures: Vec::new(),
                    amended: None,
                    brief: "doc/briefs/u-rust.md".to_string(),
                },
            ),
        ]
        .into_iter()
        .collect(),
        notes: Vec::new(),
    };
    save(fx.temp.path(), &claims).unwrap();

    let (code, out) = printed(&fx);

    assert_eq!(code, 0);
    assert!(out.starts_with("Host job: completed (complete, "), "{out}");
    assert_eq!(out.matches("u-py").count(), 1, "{out}");
    assert!(!out.contains("u-rust"), "{out}");
    assert!(out.contains("Held units at completion:"), "{out}");
}

#[test]
fn an_unreadable_claims_record_leaves_the_completion_alone() {
    let fx = completed_job();
    let path = state_path(fx.temp.path(), STAGE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "{not-valid-json}").unwrap();

    let (code, out) = printed(&fx);

    assert_eq!(code, 0);
    assert!(out.starts_with("Host job: completed (complete, "), "{out}");
    assert!(!out.contains("Held units at completion:"), "{out}");
    assert!(!out.contains("units show"), "{out}");
}

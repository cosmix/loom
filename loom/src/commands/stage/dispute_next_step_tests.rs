use std::path::{Path, PathBuf};

use serial_test::serial;

use super::{budget_note, next_step, queued_report, relayed_next_step, Filing};
use crate::fs::stage_store::save_stage;
use crate::fs::work_dir::WorkDir;
use crate::models::dispute::DisputeKind;
use crate::models::stage::Stage;

/// Restores the process-global cwd on drop.
struct CwdGuard(PathBuf);

impl Drop for CwdGuard {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.0).unwrap();
    }
}

#[test]
#[serial]
fn the_budget_note_reads_the_stage_on_disk() {
    let project = tempfile::TempDir::new().unwrap();
    let work_dir = WorkDir::new(project.path()).unwrap();
    work_dir.initialize().unwrap();
    let mut stage = Stage {
        id: "s1".to_string(),
        dispute_count: 1,
        ..Stage::default()
    };
    stage.tally.contract_disputes = 2;
    save_stage(&stage, work_dir.root()).unwrap();
    let _cwd = CwdGuard(std::env::current_dir().unwrap());
    std::env::set_current_dir(project.path()).unwrap();
    let kind = DisputeKind::Contract {
        contract_ids: Vec::new(),
        replacements: Vec::new(),
    };

    assert_eq!(
        budget_note("s1", &kind, Filing::Filed).as_deref(),
        Some(
            "Dispute budget: 3 of 6 agent-filed disputes used for this stage, 2 of 3 contract \
             disputes; a filing past either limit parks the stage for an operator."
        )
    );
    assert_eq!(
        budget_note("s1", &kind, Filing::Unfiled).as_deref(),
        Some(
            "Dispute budget: 4 of 6 agent-filed disputes used for this stage, 3 of 3 contract \
             disputes; a filing past either limit parks the stage for an operator."
        ),
        "a relayed or queued filing is counted before the daemon files it"
    );
    assert_eq!(budget_note("missing", &kind, Filing::Filed), None);
}

#[test]
fn next_step_sends_the_session_to_the_verdict_wait() {
    let text = next_step("s1", "with the verdict applied");

    for needle in [
        "loom stage verdict s1 --wait 540",
        "in the foreground",
        "timeout longer than 540 s",
        "pending",
        "with the verdict applied",
    ] {
        assert!(text.contains(needle), "missing `{needle}` in: {text}");
    }
    assert!(!text.contains("turn is over"), "{text}");
    assert!(!text.contains("this session may end now"), "{text}");
}

/// A relayed or queued filing is not applied yet, so each says how to see it applied first.
#[test]
fn an_unapplied_filing_is_confirmed_before_the_verdict_wait() {
    let successor = "with the verdict applied";
    let relayed = relayed_next_step("s1", successor, "abc123");
    let queued = queued_report("s1", successor, Path::new("spool.jsonl"));

    for (text, confirm) in [
        (relayed, "loom request status abc123 --wait 90"),
        (queued, "Run `loom status` until"),
    ] {
        let confirmed = text.find(confirm).expect(confirm);
        let wait = text
            .find("loom stage verdict s1 --wait 540")
            .expect("names the verdict wait");
        assert!(confirmed < wait, "{text}");
        assert!(text.contains("Do not end your turn"), "{text}");
        assert!(!text.contains("is now in NeedsAdjudication"), "{text}");
    }
}

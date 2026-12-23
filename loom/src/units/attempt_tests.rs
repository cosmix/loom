use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::json;
use tempfile::tempdir;

use super::*;
use crate::models::stage::units::Lane;
use crate::native_worker::model::MAX_BRIEF_BYTES;
use crate::units::queue::{AttemptRecord, QueueEntry, UnitKind, UnitState};

const STAGE: &str = "orders";
const UNIT: &str = "store";
const PLAN: &str = "plan.md";

fn entry() -> QueueEntry {
    QueueEntry {
        id: UNIT.into(),
        kind: UnitKind::Implement,
        lane: Lane::CodexTerra,
        agent_type: None,
        model: None,
        effort: None,
        brief: PLAN.into(),
        plan_brief: PLAN.into(),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

fn evidence(attempt: u32, report: String, output: String) -> Evidence {
    Evidence {
        attempt,
        lane: "codex terra".into(),
        end: AttemptEnd::OwnFailure,
        summary: "the check failed".into(),
        report_tail: Some(report),
        output_tail: Some(output),
    }
}

fn record(work: &Path, evidence: Evidence) -> AttemptRecord {
    let relative = save_evidence(work, STAGE, UNIT, &evidence).unwrap();
    AttemptRecord {
        attempt: evidence.attempt,
        lane: evidence.lane,
        started_at: None,
        ended_at: DateTime::UNIX_EPOCH,
        end: evidence.end,
        evidence: Some(relative),
    }
}

fn retry(work: &Path, tree: &Path, entry: &QueueEntry) -> String {
    fs::read_to_string(write_attempt_brief(work, tree, STAGE, entry).unwrap()).unwrap()
}

#[test]
fn the_attempt_brief_holds_the_brief_then_each_attempt() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    fs::write(tree.path().join(PLAN), "Implement storage.").unwrap();
    let first = evidence(1, "wrote storage".into(), "failed lookup".into());
    let mut second = evidence(2, "wrote lookup".into(), "rate limited".into());
    second.lane = "codex sol".into();
    second.end = AttemptEnd::Throttled;
    second.summary = "provider limit".into();
    let entry = QueueEntry {
        attempt: 3,
        attempts: vec![record(work.path(), first), record(work.path(), second)],
        ..entry()
    };
    let text = retry(work.path(), tree.path(), &entry);
    assert_eq!(
        text,
        concat!(
            "Implement storage.\n\n# Earlier attempts of unit store\n\n",
            "The tree holds what these attempts wrote. Continue from it: nothing was reset.\n",
            "\n## Attempt 1 on codex terra: own failure: the check failed\n\n",
            "Report:\n```text\nwrote storage\n```\nFailing output:\n```text\nfailed lookup\n```\n",
            "\n## Attempt 2 on codex sol: ended by a throttle: provider limit\n\n",
            "Report:\n```text\nwrote lookup\n```\nFailing output:\n```text\nrate limited\n```\n",
        )
    );
}

#[test]
fn the_attempt_brief_never_passes_256_kib() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    let plan = tree.path().join(PLAN);
    let base = "b".repeat(250 * 1024);
    fs::write(&plan, &base).unwrap();
    let attempts = (1..=3)
        .map(|n| {
            let report = n.to_string().repeat(MAX_EXCERPT_BYTES);
            let output = if n == 3 {
                "latest output"
            } else {
                "old output"
            };
            record(work.path(), evidence(n, report, output.into()))
        })
        .collect();
    let entry = QueueEntry {
        attempt: 4,
        attempts,
        ..entry()
    };
    let text = retry(work.path(), tree.path(), &entry);
    assert!(text.len() <= MAX_BRIEF_BYTES as usize);
    assert!(text.starts_with(&base));
    assert_eq!(
        text.matches("(cut to keep the brief under 256 KiB)")
            .count(),
        5
    );
    assert!(!text.contains("old output"));
    assert!(text.ends_with("Failing output:\n```text\nlatest output\n```\n"));

    fs::write(&plan, "b".repeat(260 * 1024)).unwrap();
    assert!(write_attempt_brief(work.path(), tree.path(), STAGE, &entry).is_err());
}

#[test]
fn the_base_is_cut_at_a_character_boundary_when_the_history_still_needs_space() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    let base = "界".repeat(MAX_BRIEF_BYTES as usize / "界".len());
    fs::write(tree.path().join(PLAN), &base).unwrap();
    let attempt = record(work.path(), evidence(1, "report".into(), "output".into()));
    fs::remove_file(work.path().join(attempt.evidence.as_ref().unwrap())).unwrap();
    let entry = QueueEntry {
        attempt: 2,
        attempts: vec![attempt],
        ..entry()
    };
    let text = retry(work.path(), tree.path(), &entry);
    assert!(text.len() <= MAX_BRIEF_BYTES as usize);
    assert!(text.contains("界\n(brief cut at 256 KiB)\n\n\n# Earlier attempts"));
    assert!(text.contains(
        "## Attempt 1 on codex terra: own failure\n\nReport:\nnone\nFailing output:\nnone\n"
    ));
}

#[test]
fn an_excerpt_is_its_last_16_kib() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    fs::write(tree.path().join(PLAN), "plan").unwrap();
    let suffix = "x".repeat(MAX_EXCERPT_BYTES - 1);
    let report = format!("discard me é{suffix}");
    let entry = QueueEntry {
        attempt: 2,
        attempts: vec![record(work.path(), evidence(1, report, "output".into()))],
        ..entry()
    };
    let text = retry(work.path(), tree.path(), &entry);
    assert!(text.contains(&format!("Report:\n```text\n{suffix}\n```\n")));
    assert!(!text.contains("discard me"));
}

#[test]
fn a_fence_is_longer_than_any_backtick_run_in_the_excerpt() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    fs::write(tree.path().join(PLAN), "plan").unwrap();
    let entry = QueueEntry {
        attempt: 2,
        attempts: vec![record(
            work.path(),
            evidence(1, "has ````` in a row".into(), "output".into()),
        )],
        ..entry()
    };
    let text = retry(work.path(), tree.path(), &entry);
    assert!(text.contains("Report:\n``````text\nhas ````` in a row\n``````\n"));
}

#[test]
fn a_fix_entrys_brief_starts_from_its_fix_brief() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    let bytes = b"Fix the finding.\r\n";
    let fix = write_fix_brief(work.path(), STAGE, UNIT, bytes).unwrap();
    assert_eq!(fs::read(&fix).unwrap(), bytes);
    let mut entry = QueueEntry {
        attempt: 2,
        plan_brief: fix.to_str().unwrap().into(),
        ..entry()
    };
    for kind in [UnitKind::Fix, UnitKind::Lead] {
        entry.kind = kind;
        let text = retry(work.path(), tree.path(), &entry);
        assert!(text.starts_with("Fix the finding.\r\n\n\n# Earlier attempts"));
    }
    let outside = tree.path().canonicalize().unwrap().join(PLAN);
    fs::write(&outside, "plan").unwrap();
    entry.plan_brief = outside.to_str().unwrap().into();
    let error = write_attempt_brief(work.path(), tree.path(), STAGE, &entry).unwrap_err();
    assert!(error.to_string().contains(outside.to_str().unwrap()));
}

#[test]
fn check_runs_and_evidence_survive_a_reload() {
    let work = tempdir().unwrap();
    let run = CheckRun {
        unit_id: UNIT.into(),
        attempt: 2,
        commands: vec![CheckCommand {
            job_id: Some("job-1".into()),
            result: None,
            rerun: Some(Rerun {
                command: "cargo test failed".into(),
                expected: 1,
            }),
        }],
        confirming: true,
        void_confirmations: 1,
        first_failure: Some("failed lookup".into()),
        worker_ended_at: DateTime::UNIX_EPOCH,
        lost_runs: 0,
        contract_writer_seen: false,
    };
    let path = check_run_path(STAGE, UNIT, 2);
    assert_eq!(path, Path::new("units/orders/checks/store-2.json"));
    assert_eq!(load_check_run(work.path(), STAGE, UNIT, 2).unwrap(), None);
    save_check_run(work.path(), STAGE, &run).unwrap();
    assert!(work.path().join(path).is_file());
    assert_eq!(
        load_check_run(work.path(), STAGE, UNIT, 2).unwrap(),
        Some(run)
    );

    let evidence = evidence(2, "report".into(), "output".into());
    let path = save_evidence(work.path(), STAGE, UNIT, &evidence).unwrap();
    assert_eq!(path, "units/orders/evidence/store-2.json");
    assert_eq!(load_evidence(work.path(), &path).unwrap(), Some(evidence));
}

#[test]
fn an_unsafe_unit_id_or_a_symlink_is_refused() {
    let work = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let error = write_fix_brief(work.path(), STAGE, "../x", b"fix").unwrap_err();
    assert!(error.to_string().contains("../x"));
    assert!(load_check_run(work.path(), STAGE, "../x", 1).is_err());

    let stage = queue::stage_dir(work.path(), STAGE).unwrap();
    fs::create_dir_all(&stage).unwrap();
    symlink(outside.path(), stage.join("attempts")).unwrap();
    assert!(write_fix_brief(work.path(), STAGE, UNIT, b"fix").is_err());
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());

    let source = outside.path().join(PLAN);
    fs::write(&source, "outside").unwrap();
    symlink(&source, stage.join(PLAN)).unwrap();
    let entry = QueueEntry {
        brief: stage
            .canonicalize()
            .unwrap()
            .join(PLAN)
            .to_str()
            .unwrap()
            .into(),
        ..entry()
    };
    assert!(start_brief(work.path(), outside.path(), &entry).is_err());
}

#[test]
fn the_review_brief_names_scope_family_and_stray_paths() {
    let work = tempdir().unwrap();
    let brief = ReviewBrief {
        review_id: "review-store".into(),
        unit_id: Some(UNIT.into()),
        scope: Some(vec!["src/store.rs".into(), "tests/store.rs".into()]),
        family: Some("One child ran.\nIt was asked to write tests.".into()),
        stray: vec!["src/other.rs".into()],
        ..ReviewBrief::default()
    };
    let path = write_review_brief(work.path(), STAGE, &brief).unwrap();
    assert_eq!(
        path,
        work.path()
            .canonicalize()
            .unwrap()
            .join("units/orders/attempts/review-store-review.md")
    );
    let text = fs::read_to_string(path).unwrap();
    assert_eq!(
        text,
        concat!(
            "# Review review-store of stage orders\n\n",
            "Review the files of unit store:\n- src/store.rs\n- tests/store.rs\n\n",
            "One child ran.\nIt was asked to write tests.\n\n",
            "Changed paths no unit of the stage owns (review and report each):\n- src/other.rs\n",
        )
    );
}

#[test]
fn the_review_brief_carries_purpose_acceptance_and_open_findings() {
    let work = tempdir().unwrap();
    let brief = ReviewBrief {
        review_id: "review-final".into(),
        description: Some("Add storage.".into()),
        acceptance: vec!["cargo test store".into()],
        open_findings: vec!["f1 high src/store.rs:42 Wrong key".into()],
        ..ReviewBrief::default()
    };
    let path = write_review_brief(work.path(), STAGE, &brief).unwrap();
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        concat!(
            "# Review review-final of stage orders\n\nReview the stage's whole change.\n\n",
            "The stage's purpose:\nAdd storage.\n\nAcceptance:\n- cargo test store\n\n",
            "Open findings (list each id under resolved or unresolved in your loom-review block):\n",
            "- f1 high src/store.rs:42 Wrong key\n",
        )
    );
}

#[test]
fn the_start_brief_of_attempt_one_is_the_plan_brief() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    fs::write(tree.path().join(PLAN), "plan").unwrap();
    let (bytes, path) = start_brief(work.path(), tree.path(), &entry()).unwrap();
    assert_eq!(bytes, b"plan");
    assert_eq!(path, tree.path().canonicalize().unwrap().join(PLAN));
}

#[test]
fn the_start_brief_of_a_later_attempt_is_its_attempt_brief() {
    let work = tempdir().unwrap();
    let tree = tempdir().unwrap();
    fs::write(tree.path().join(PLAN), "plan").unwrap();
    let mut entry = QueueEntry {
        attempt: 2,
        ..entry()
    };
    let path = write_attempt_brief(work.path(), tree.path(), STAGE, &entry).unwrap();
    assert_eq!(
        path,
        work.path()
            .canonicalize()
            .unwrap()
            .join("units/orders/attempts/store-2.md")
    );
    entry.brief = path.to_str().unwrap().into();
    let (bytes, shown) = start_brief(work.path(), tree.path(), &entry).unwrap();
    assert_eq!(bytes, fs::read(&path).unwrap());
    assert_eq!(shown, path);

    let outside = tree.path().canonicalize().unwrap().join(PLAN);
    entry.brief = outside.to_str().unwrap().into();
    let error = start_brief(work.path(), tree.path(), &entry).unwrap_err();
    assert!(error.to_string().contains(outside.to_str().unwrap()));
}

#[test]
fn the_claude_report_is_the_terminal_handback() {
    let work = tempdir().unwrap();
    let transcript = work.path().join("transcript.jsonl");
    let row = json!({
        "type": "assistant", "message": {"role": "assistant", "content": [{
            "type": "tool_use", "id": "a", "name": "SubagentHandback",
            "input": {"message": "Implemented storage."}
        }]}
    });
    let text = format!("{}\n{row}\ninvalid JSON\n", "x".repeat(512 * 1024));
    fs::write(&transcript, &text).unwrap();
    assert_eq!(
        claude_report_tail(&transcript).as_deref(),
        Some("Implemented storage.")
    );

    let next = json!({"type":"user","message":{"content":"continue"}});
    fs::write(&transcript, format!("{text}{next}\n")).unwrap();
    assert_eq!(claude_report_tail(&transcript), None);
}

#[test]
fn the_native_report_tail_refuses_a_symlinked_parent() {
    let work = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let id = "inv-00000000000000000000000000000001";
    let invocation = store::invocation_dir(outside.path(), STAGE, id);
    fs::create_dir_all(&invocation).unwrap();
    store::write_report(&invocation, "worker report").unwrap();
    assert_eq!(
        native_report_tail(outside.path(), STAGE, id).as_deref(),
        Some("worker report")
    );
    symlink(
        outside.path().join("native-workers"),
        work.path().join("native-workers"),
    )
    .unwrap();
    assert_eq!(native_report_tail(work.path(), STAGE, id), None);
}

#[test]
fn stray_paths_round_trip() {
    let work = tempdir().unwrap();
    let paths = vec!["src/other.rs".into(), "tests/other.rs".into()];
    save_stray(work.path(), STAGE, &paths).unwrap();
    assert_eq!(load_stray(work.path(), STAGE).unwrap(), paths);
}

#[test]
fn a_record_is_replaced_whole_never_rewritten_in_place() {
    use std::io::Read as _;

    let work = tempdir().unwrap();
    let mut evidence = evidence(1, "report".into(), "output".into());
    let path = save_evidence(work.path(), STAGE, UNIT, &evidence).unwrap();
    let mut old = std::fs::File::open(work.path().join(&path)).unwrap();
    let before = std::fs::read(work.path().join(&path)).unwrap();

    evidence.summary = "a second writing of the same record".into();
    save_evidence(work.path(), STAGE, UNIT, &evidence).unwrap();

    // The old file is untouched, so a write cut short leaves it whole.
    let mut held = Vec::new();
    old.read_to_end(&mut held).unwrap();
    assert_eq!(held, before);
    assert_eq!(load_evidence(work.path(), &path).unwrap(), Some(evidence));
}

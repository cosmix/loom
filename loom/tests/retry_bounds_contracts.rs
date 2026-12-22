//! Frozen contracts for stage retry-bounds: a stage-wide cap of eight failed
//! completion runs whatever their failure, a check run charged only when its
//! failure repeats the previous failed run's, one charge per job id across
//! retried applications, a cap of four counted review rounds over one file
//! that leave a finding open, six agent-filed disputes per stage, approve
//! releasing the new counters, and a log excerpt that keeps both ends.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "host_job_fixture/mod.rs"]
#[allow(dead_code)]
mod host_job_fixture;

use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, TimeZone, Utc};
use host_job_fixture::{build_fixture, isolate_git, Fixture, SESSION, STAGE};
use loom::fs::session_files::{load_session_exact, save_session};
use loom::fs::stage_store::{load_stage, update_stage};
use loom::host_verify::apply::{apply_finished, APPLIED_MARKER};
use loom::host_verify::digest::tree_digest;
use loom::host_verify::excerpt::head_and_tail;
use loom::host_verify::store::{job_dir, save_current, save_result};
use loom::host_verify::{new_job_id, CriterionOutcome, JobKind, JobRecord, JobResult, JobState};
use loom::models::dispute::DisputeKind;
use loom::models::review::Finding;
use loom::models::session::SessionStatus;
use loom::models::stage::dispute_budgets::{exhausted, record_approval, MAX_DISPUTES_PER_STAGE};
use loom::models::stage::{Stage, StageStatus, MAX_FAILED_RUNS};
use loom::verify::criteria::CachePolicy;
use loom::verify::review::churn::{review_churn, ReviewChurn, MAX_COUNTED_REVIEW_ROUNDS};
use loom::verify::review::store::{
    finding_id, open_among, Carried, RecordedFinding, ReviewRound, Rulings, RECORD_VERSION,
};
use serial_test::serial;

/// The durations the failure summaries report, one per run.
const DURATIONS: [&str; 10] = [
    "0.52", "1.07", "2.31", "0.48", "3.90", "1.15", "0.77", "2.02", "0.61", "1.44",
];

/// A cargo-test failure summary naming `test` and taking `secs` seconds.
fn summary(test: &str, secs: &str) -> String {
    format!(
        "  FAILED [criterion 1]: false\n    exit code: 101\n    stdout:\n      failures: {test}\n      test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in {secs}s"
    )
}

/// Save a finished job of `kind` by session-a at the worktree HEAD, failed
/// with acceptance-0 passing and acceptance-1 failing with `failure`.
fn failed_job(fx: &Fixture, kind: JobKind, failure: &str) -> JobRecord {
    let now = Utc::now();
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: SESSION.to_string(),
        kind,
        head: fx.head(),
        tree_digest: tree_digest(&fx.worktree).unwrap(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Failed,
        requests: vec!["r1".to_string()],
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    };
    save_current(&fx.work_dir, &record).unwrap();
    let outcome = |label: &str, passed: bool, summary: String| CriterionOutcome {
        label: label.to_string(),
        passed,
        summary,
        log: None,
        duration_ms: None,
        origin: None,
    };
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: false,
        criteria: vec![
            outcome(
                "acceptance-0",
                true,
                "  PASSED [criterion 0]: true".to_string(),
            ),
            outcome("acceptance-1", false, failure.to_string()),
        ],
        error: None,
        policy_hash: None,
    };
    save_result(&fx.work_dir, STAGE, &result).unwrap();
    record
}

/// Apply a failed job of `kind` with `failure`; returns the stage after it.
fn apply_failed(fx: &Fixture, kind: JobKind, failure: &str) -> Stage {
    let record = failed_job(fx, kind, failure);
    apply_finished(&fx.work_dir, &record).unwrap();
    load_stage(STAGE, &fx.work_dir).unwrap()
}

/// Apply `record`, delete its applied marker as a crash before the marker
/// would leave it, and apply it again; returns the stage after both.
fn apply_twice(fx: &Fixture, record: &JobRecord) -> (Stage, Stage) {
    apply_finished(&fx.work_dir, record).unwrap();
    let first = load_stage(STAGE, &fx.work_dir).unwrap();
    let marker = job_dir(&fx.work_dir, STAGE, &record.id)
        .unwrap()
        .join(APPLIED_MARKER);
    fs::remove_file(&marker).expect("the first application wrote the applied marker");
    apply_finished(&fx.work_dir, record).unwrap();
    (first, load_stage(STAGE, &fx.work_dir).unwrap())
}

#[test]
#[serial]
fn failed_completion_runs_reach_the_cap_whatever_their_failure() {
    assert_eq!(MAX_FAILED_RUNS, 8);
    let fx = build_fixture(&["true", "false"]);
    for (k, secs) in (1..=8u32).zip(DURATIONS) {
        let failure = summary(&format!("a::t{k}"), secs);
        let stage = apply_failed(&fx, JobKind::Complete, &failure);
        assert_eq!(stage.retry.failed_runs, k, "after changing failure {k}");
        assert_eq!(stage.retry.failed_runs_exhausted(), k == 8, "run {k}");
    }

    let fx = build_fixture(&["true", "false"]);
    for (k, secs) in (1..=8u32).zip(DURATIONS) {
        let stage = apply_failed(&fx, JobKind::Complete, &summary("a::same", secs));
        assert_eq!(stage.retry.failed_runs, k, "after repeated failure {k}");
        assert_eq!(stage.retry.failed_runs_exhausted(), k == 8, "run {k}");
    }
}

#[test]
#[serial]
fn changing_check_failures_are_never_capped() {
    let fx = build_fixture(&["true", "false"]);
    for (k, secs) in (1..=10u32).zip(DURATIONS) {
        let failure = summary(&format!("a::t{k}"), secs);
        let stage = apply_failed(&fx, JobKind::Check, &failure);
        assert_eq!(stage.retry.failed_runs, 0, "after changing check {k}");
        assert!(!stage.retry.failed_runs_exhausted(), "check {k}");
    }
    for (expected, secs) in [0u32, 1, 2].into_iter().zip(DURATIONS) {
        let stage = apply_failed(&fx, JobKind::Check, &summary("a::same", secs));
        assert_eq!(
            stage.retry.failed_runs, expected,
            "a repeated check failure charges from its second run"
        );
    }
    let stage = apply_failed(&fx, JobKind::Complete, &summary("a::t1", "0.52"));
    assert_eq!(
        stage.retry.failed_runs, 3,
        "a failed completion always charges"
    );
}

#[test]
#[serial]
fn a_retried_application_charges_once() {
    let fx = build_fixture(&["true", "false"]);
    let completion = failed_job(&fx, JobKind::Complete, &summary("a::t1", "0.52"));
    let (_, stage) = apply_twice(&fx, &completion);
    assert_eq!(stage.retry.failed_runs, 1);
    assert_eq!(
        stage.retry.failed_runs_job.as_deref(),
        Some(completion.id.as_str())
    );

    let repeat = failed_job(&fx, JobKind::Check, &summary("a::t1", "1.07"));
    let (first, again) = apply_twice(&fx, &repeat);
    assert_eq!(
        first.retry.failed_runs, 2,
        "a repeated check failure charges"
    );
    assert_eq!(again.retry.failed_runs, first.retry.failed_runs);

    let changed = failed_job(&fx, JobKind::Check, &summary("a::other", "2.31"));
    let (first, again) = apply_twice(&fx, &changed);
    assert_eq!(
        first.retry.failed_runs, 2,
        "a changed check failure is free"
    );
    assert_eq!(
        again.retry.failed_runs, 2,
        "a retried uncounted check run must not count on its second application"
    );
    assert_eq!(
        again.retry.failed_runs_job.as_deref(),
        Some(changed.id.as_str())
    );
}

/// The base time rounds are harvested from, one minute apart.
fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 1, 12, 0, 0).unwrap()
}

/// A well-formed round `number` raising `raised` major findings and resolving
/// `resolved`; scoped to `src/scoped.rs` when `scoped`.
fn round(number: u32, raised: usize, resolved: &[String], scoped: bool) -> ReviewRound {
    let file = if scoped {
        "src/scoped.rs"
    } else {
        "src/lib.rs"
    };
    let findings = (1..=raised)
        .map(|k| RecordedFinding {
            id: finding_id(number, k),
            finding: Finding {
                severity: "major".to_string(),
                file: file.to_string(),
                line: 10,
                claim: format!("defect {k} of round {number}"),
                scenario: None,
                rule: None,
            },
        })
        .collect();
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("reviewer-{number}"),
        harvested_at: t0() + Duration::minutes(i64::from(number)),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope: scoped.then(|| vec![file.to_string()]),
        malformed: None,
        findings,
        resolved: resolved.to_vec(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

/// The churn of `rounds` with no rulings or carried findings, checked against
/// the review gate's own count of open findings.
fn churn(rounds: &[ReviewRound], released_at: Option<DateTime<Utc>>) -> ReviewChurn {
    let (rulings, carried) = (Rulings::default(), Carried::default());
    let churn = review_churn(rounds, &rulings, &carried, released_at);
    assert_eq!(churn.open, open_among(rounds, &rulings, &carried).len());
    churn
}

#[test]
fn the_fourth_counted_round_with_a_finding_open_reaches_the_cap() {
    assert_eq!(MAX_COUNTED_REVIEW_ROUNDS, 4);
    let four: Vec<ReviewRound> = (1..=4).map(|n| round(n, 2, &[], false)).collect();
    let capped = churn(&four, None);
    assert_eq!(
        (capped.counted, capped.open, capped.rounds.clone()),
        (4, 8, vec![1, 2, 3, 4])
    );
    assert!(capped.exhausted());

    let three = churn(&four[..3], None);
    assert_eq!((three.counted, three.open), (3, 6));
    assert!(!three.exhausted(), "three counted rounds never park");

    let all_raised: Vec<String> = (1..=3)
        .flat_map(|n| (1..=2).map(move |k| finding_id(n, k)))
        .collect();
    let mut settled: Vec<ReviewRound> = (1..=3).map(|n| round(n, 2, &[], false)).collect();
    settled.push(round(4, 0, &all_raised, false));
    let settled = churn(&settled, None);
    assert_eq!((settled.counted, settled.open), (4, 0));
    assert!(
        !settled.exhausted(),
        "a fourth round with nothing open never parks"
    );
}

#[test]
fn scoped_review_rounds_count_for_their_files() {
    let mut rounds: Vec<ReviewRound> = (1..=6)
        .map(|n| round(n, 1, &[], matches!(n, 2 | 4 | 5)))
        .collect();
    let six = churn(&rounds, None);
    assert_eq!(
        (six.counted, six.rounds.clone()),
        (6, vec![1, 2, 3, 4, 5, 6])
    );
    assert!(six.exhausted());

    rounds.push(round(7, 1, &[], false));
    let seven = churn(&rounds, None);
    assert_eq!(
        (seven.counted, seven.rounds.clone()),
        (7, vec![1, 2, 3, 4, 5, 6, 7])
    );
    assert!(seven.exhausted(), "open findings remain after the fourth");

    let released = t0() + Duration::seconds(3 * 60 + 30);
    let after = churn(&rounds, Some(released));
    assert_eq!((after.counted, after.rounds.clone()), (4, vec![4, 5, 6, 7]));
    assert!(
        after.exhausted(),
        "four rounds since the release still leave findings open"
    );

    let mut malformed = round(8, 0, &[], false);
    malformed.malformed = Some("no loom-review block".to_string());
    rounds.push(malformed);
    let with_malformed = churn(&rounds, None);
    assert_eq!(
        (with_malformed.counted, with_malformed.rounds),
        (7, vec![1, 2, 3, 4, 5, 6, 7]),
        "a malformed round never counts"
    );
}

fn impact_tests() -> DisputeKind {
    DisputeKind::ImpactTests {
        test_ids: Vec::new(),
        evidence: Vec::new(),
    }
}

fn freeze_refusal() -> DisputeKind {
    DisputeKind::FreezeRefusal {
        problems: Vec::new(),
    }
}

#[test]
fn the_stage_wide_dispute_cap_sums_agent_filed_kinds_only() {
    assert_eq!(MAX_DISPUTES_PER_STAGE, 6);
    let mut stage = Stage {
        dispute_count: 2,
        ..Stage::default()
    };
    stage.tally.finding_disputes = 2;
    stage.tally.contract_disputes = 1;
    stage.tally.freeze_refusal_disputes = 3;
    assert!(!exhausted(&stage, &impact_tests()), "five agent-filed");
    assert!(!stage.dispute_budget_exhausted(), "five agent-filed");

    stage.tally.contract_disputes = 2;
    assert!(exhausted(&stage, &impact_tests()), "six agent-filed");
    assert!(stage.dispute_budget_exhausted(), "six agent-filed");
    assert!(
        exhausted(&stage, &freeze_refusal()),
        "three freeze refusals exhaust their own kind"
    );
    stage.tally.freeze_refusal_disputes = 1;
    assert!(
        !exhausted(&stage, &freeze_refusal()),
        "freeze refusals are decided by their own count alone"
    );

    record_approval(&mut stage, 0);
    assert!(
        !exhausted(&stage, &impact_tests()),
        "approve releases the cap"
    );
    assert!(
        !stage.dispute_budget_exhausted(),
        "approve releases the cap"
    );
    let filed = (
        stage.dispute_count,
        stage.tally.finding_disputes,
        stage.tally.contract_disputes,
    );
    assert_eq!(filed, (2, 2, 2), "filed counters never change");
}

/// Park stage-a for an operator with spent run budgets and no live session.
fn park_with_spent_runs(fx: &Fixture) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.status = StageStatus::NeedsHumanReview;
        stage.session = None;
        stage.retry.failed_runs = 6;
        stage.retry.failed_runs_fingerprint = Some("f".repeat(64));
        stage.retry.failed_runs_job = Some(new_job_id());
        stage.retry.review_release_at = None;
        Ok(())
    })
    .unwrap();
    let mut session = load_session_exact(&fx.work_dir, SESSION)
        .unwrap()
        .expect("session-a record");
    session.status = SessionStatus::Completed;
    save_session(&session, &fx.work_dir).unwrap();
}

/// The repository root holding `.loom/work`.
fn repo_root(work_dir: &Path) -> &Path {
    work_dir.parent().and_then(Path::parent).unwrap()
}

#[test]
#[serial]
fn approve_releases_the_retry_bounds() {
    let fx = build_fixture(&["true"]);
    park_with_spent_runs(&fx);

    let mut command = helpers::loom_cmd();
    command
        .current_dir(repo_root(&fx.work_dir))
        .env("HOME", &fx.home)
        .env("XDG_RUNTIME_DIR", &fx.xdg)
        .args(["stage", "human-review", STAGE, "--approve"]);
    isolate_git(&mut command);
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");

    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.retry.failed_runs, 0);
    assert_eq!(stage.retry.failed_runs_fingerprint, None);
    assert!(
        stage.retry.review_release_at.is_some(),
        "approve releases the review budget"
    );
}

const EXCERPT_LEN: usize = 40_000;
const FIRST_LINE: &str = "FIRST-LINE\n";
const LAST_LINE: &str = "LAST-ASSERTION left == right\n";

/// A 40,000-byte log: FIRST-LINE, 2,000 filler lines, the final assertion
/// line, with an é straddling byte offsets 1024 and len - 7168.
fn excerpt_text() -> String {
    let mut bytes = FIRST_LINE.as_bytes().to_vec();
    let body = EXCERPT_LEN - FIRST_LINE.len() - LAST_LINE.len();
    let (lines, extra) = (2_000, body % 2_000);
    for index in 0..lines {
        let width = body / lines - 1 + usize::from(index < extra);
        bytes.extend(std::iter::repeat_n(b'a', width));
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(LAST_LINE.as_bytes());
    for cut in [1024, EXCERPT_LEN - 7168] {
        assert!(bytes[cut - 1] == b'a' && bytes[cut] == b'a', "cut {cut}");
        bytes[cut - 1..=cut].copy_from_slice("é".as_bytes());
    }
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.len(), EXCERPT_LEN);
    assert!(!text.is_char_boundary(1024) && !text.is_char_boundary(EXCERPT_LEN - 7168));
    text
}

#[test]
fn the_excerpt_keeps_head_and_tail() {
    let text = excerpt_text();
    let excerpt = head_and_tail(&text, 1024, 7168);
    assert!(excerpt.contains("FIRST-LINE"), "{excerpt}");
    assert!(
        excerpt.contains("LAST-ASSERTION left == right"),
        "{excerpt}"
    );
    let marker = excerpt
        .find(" bytes omitted")
        .expect("a bytes omitted marker");
    let count = excerpt[..marker]
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .count();
    assert!(count > 0, "the marker names a number: {excerpt}");
    assert!(excerpt.len() <= 1024 + 7168 + 64, "{} bytes", excerpt.len());

    let short = "x".repeat(100);
    assert_eq!(head_and_tail(&short, 1024, 7168).as_ref(), short.as_str());
}

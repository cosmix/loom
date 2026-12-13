use super::{failed_runs_reason, review_rounds_reason};
use crate::host_verify::{store, CriterionOutcome, JobResult};
use crate::models::review::Finding;
use crate::models::stage::Stage;
use crate::verify::review::store::{
    finding_id, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};
use chrono::Utc;
use tempfile::tempdir;

const JOB: &str = "0123456789abcdef0123456789abcdef";

fn stage() -> Stage {
    Stage {
        id: "s1".into(),
        plan_version: 2,
        ..Stage::default()
    }
}

fn outcome(label: &str, passed: bool) -> CriterionOutcome {
    CriterionOutcome {
        label: label.into(),
        passed,
        summary: String::new(),
        log: None,
        duration_ms: None,
        origin: None,
    }
}

#[test]
fn eighth_failure_names_only_failing_criteria_and_relative_logs() {
    let tmp = tempdir().unwrap();
    let work = tmp.path().join("work");
    std::fs::create_dir(&work).unwrap();
    let mut stage = stage();
    stage.retry.failed_runs_job = Some(JOB.into());
    let result = JobResult {
        job_id: JOB.into(),
        head: "abc".into(),
        passed: false,
        criteria: vec![
            outcome("acceptance-0", false),
            outcome("acceptance-1", true),
            outcome("contracts", false),
        ],
        error: None,
        policy_hash: None,
    };
    store::save_result(&work, &stage.id, &result).unwrap();
    stage.retry.failed_runs = 7;
    assert_eq!(failed_runs_reason(&stage, &work), None);
    stage.retry.failed_runs = 8;
    assert_eq!(
        failed_runs_reason(&stage, &work),
        Some(format!(
            "run limit: 8 failed runs counted against this stage since its last release \
             (every failed completion run counts; a check run counts when its failure repeats \
             the previous failed run's); last failing criteria acceptance-0, contracts; \
             last job {JOB}, logs in work/verification/s1/{JOB}. Fix the plan or the code, \
             then approve (fresh session; failed-run, review and dispute budgets released), \
             force-complete or reject the review"
        ))
    );
}

#[test]
fn missing_job_or_unreadable_result_does_not_hide_the_limit() {
    let tmp = tempdir().unwrap();
    let mut stage = stage();
    stage.retry.failed_runs = 8;
    let reason = failed_runs_reason(&stage, tmp.path()).unwrap();
    assert!(reason.contains("last failing criteria unknown; last job unknown, logs in unknown"));

    stage.retry.failed_runs_job = Some(JOB.into());
    let dir = store::job_dir(tmp.path(), &stage.id, JOB).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("result.json"), "{").unwrap();
    let reason = failed_runs_reason(&stage, tmp.path()).unwrap();
    assert!(reason.contains(&format!("last failing criteria unknown; last job {JOB},")));
    assert!(reason.contains(&format!("verification/s1/{JOB}.")));
}

fn round(number: u32) -> ReviewRound {
    ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: "reviewer".into(),
        harvested_at: Utc::now(),
        fingerprint: "sha256:0000".into(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    }
}

#[test]
fn only_four_counted_rounds_with_an_open_finding_park_a_v2_stage() {
    let tmp = tempdir().unwrap();
    let work = tmp.path();
    let mut stage = stage();
    let mut first = round(1);
    first.findings.push(RecordedFinding {
        id: finding_id(1, 1),
        finding: Finding {
            severity: "major".into(),
            file: "src/a.rs".into(),
            line: 1,
            claim: "panics".into(),
            scenario: Some("empty input".into()),
            rule: None,
        },
    });
    write_round(work, &stage.id, &first).unwrap();
    let mut scoped = round(2);
    scoped.scope = Some(vec!["src/a.rs".into()]);
    write_round(work, &stage.id, &scoped).unwrap();
    for number in 3..=4 {
        write_round(work, &stage.id, &round(number)).unwrap();
    }
    assert_eq!(review_rounds_reason(&stage, work).unwrap(), None);
    write_round(work, &stage.id, &round(5)).unwrap();
    assert_eq!(
        review_rounds_reason(&stage, work).unwrap().as_deref(),
        Some(
            "review round cap: 4 full-change review rounds since the last release \
             (rounds 1, 3, 4, 5) still leave 1 findings open; scoped rounds do not count. \
             Read loom stage review status s1, then approve (fresh session; failed-run, \
             review and dispute budgets released), force-complete or reject the review"
        )
    );
    stage.plan_version = 1;
    assert_eq!(review_rounds_reason(&stage, work).unwrap(), None);
    stage.plan_version = 2;
    stage.retry.review_release_at = Some(first.harvested_at);
    assert_eq!(review_rounds_reason(&stage, work).unwrap(), None);
    stage.retry.review_release_at = None;
    let mut resolution = round(6);
    resolution.resolved.push(finding_id(1, 1));
    write_round(work, &stage.id, &resolution).unwrap();
    assert_eq!(review_rounds_reason(&stage, work).unwrap(), None);
}

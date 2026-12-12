use super::retry_tests::{fixture, request};
use super::*;
use crate::process::sandbox_probe::skip_without_plan_locks;

fn row(version: u64, stage_id: &str, dispute_id: Option<&str>) -> AuditRow {
    AuditRow {
        version,
        stage_id: stage_id.into(),
        field: AmendmentField::Acceptance,
        patch_op: "replace",
        index: 0,
        applied_at: Utc::now(),
        dispute_id: dispute_id.map(str::to_string),
        reason: None,
    }
}

fn with_cap_one(plan: &Path) {
    let text = fs::read_to_string(plan).unwrap().replace(
        "  stages:\n",
        "  adjudication:\n    max_amendments_per_stage: 1\n  stages:\n",
    );
    fs::write(plan, text).unwrap();
}

fn verdict(amended: &str, dispute_id: &str) -> AmendmentRequest {
    AmendmentRequest {
        dispute_id: Some(dispute_id.into()),
        ..request(
            amended,
            AmendmentPatch::Replace {
                index: 0,
                value: format!("criterion-{dispute_id}"),
            },
        )
    }
}

fn set_baseline(work: &Path, stage_id: &str, amendments: u32) {
    update_stage(stage_id, work, |stage| {
        stage.tally.approved.amendments = amendments;
        Ok(())
    })
    .unwrap();
}

#[test]
fn another_stages_verdict_is_charged_to_the_filing_stage() {
    let rows = [row(1, "a", Some("iv:1.0"))];
    assert_eq!(count_charged(&rows, "a"), 0);
    assert_eq!(count_charged(&rows, "iv"), 1);
}

#[test]
fn an_operator_row_counts_for_the_amended_stage() {
    let rows = [row(1, "a", None), row(2, "a", None)];
    assert_eq!(count_charged(&rows, "a"), 2);
    assert_eq!(count_charged(&rows, "b"), 0);
}

#[test]
fn a_multi_patch_verdict_counts_once() {
    let rows = [
        row(1, "a", Some("iv:1.0")),
        row(2, "b", Some("iv:1.1")),
        row(3, "a", Some("1.0")),
        row(4, "a", Some("1.1")),
    ];
    assert_eq!(count_charged(&rows, "iv"), 1);
    assert_eq!(count_charged(&rows, "a"), 1);
    assert_eq!(count_charged(&rows, "b"), 0);
}

#[test]
fn verdicts_charged_without_plan_versions_is_zero_and_creates_nothing() {
    let (_temp, work, _plan) = fixture();
    assert_eq!(verdicts_charged(&work, "a").unwrap(), 0);
    assert!(!plan_versions_dir(&work).exists());
}

#[test]
fn the_approval_baseline_admits_one_more_verdict_then_refuses() {
    if skip_without_plan_locks("the_approval_baseline_admits_one_more_verdict_then_refuses") {
        return;
    }
    let (_temp, work, plan) = fixture();
    with_cap_one(&plan);
    apply_amendment(&plan, &work, verdict("a", "1")).unwrap();
    let refused = apply_amendment(&plan, &work, verdict("a", "2")).unwrap_err();
    assert!(is_amendment_cap_error(&refused), "{refused:#}");
    set_baseline(&work, "a", 1);
    apply_amendment(&plan, &work, verdict("a", "2")).unwrap();
    assert_eq!(verdicts_charged(&work, "a").unwrap(), 2);
    let refused = apply_amendment(&plan, &work, verdict("a", "3")).unwrap_err();
    assert!(is_amendment_cap_error(&refused), "{refused:#}");
}

#[test]
fn the_cap_reads_the_filing_stages_count_and_baseline() {
    if skip_without_plan_locks("the_cap_reads_the_filing_stages_count_and_baseline") {
        return;
    }
    let (_temp, work, plan) = fixture();
    with_cap_one(&plan);
    apply_amendment(&plan, &work, verdict("a", "b:1")).unwrap();
    apply_amendment(&plan, &work, verdict("a", "1")).unwrap();
    let refused = apply_amendment(&plan, &work, verdict("a", "b:2")).unwrap_err();
    assert!(is_amendment_cap_error(&refused), "{refused:#}");
    assert!(refused.to_string().contains("stage 'b'"), "{refused:#}");
    set_baseline(&work, "a", 5);
    assert!(apply_amendment(&plan, &work, verdict("a", "b:2")).is_err());
    set_baseline(&work, "b", 1);
    apply_amendment(&plan, &work, verdict("a", "b:2")).unwrap();
    assert_eq!(verdicts_charged(&work, "b").unwrap(), 2);
    assert_eq!(verdicts_charged(&work, "a").unwrap(), 1);
}

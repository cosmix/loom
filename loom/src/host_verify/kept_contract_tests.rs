//! Contracts for kept passes: an acceptance criterion that passed in the
//! stage's previous completion run is kept only under the same session,
//! policy hash, merge base and contract digest; failed, uncacheable and
//! non-acceptance outcomes are never kept; only eligible Complete jobs keep
//! passes; and the outcomes a job records carry their duration and origin.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use super::child_progress::Progress;
use super::kept::{confirm_kept, eligible, kept_indices, passes_of, KeptBinding, KeptPasses};
use super::{CriterionOutcome, JobKind, RunOrigin};
use crate::models::stage::{Stage, StageType};
use crate::verify::criteria::{CachePolicy, CriterionResult};

fn binding(session_id: &str, policy: &str, base: &str) -> KeptBinding {
    KeptBinding {
        session_id: session_id.to_string(),
        policy: policy.to_string(),
        base: base.to_string(),
    }
}

fn stored(passes: &[(usize, &str)]) -> KeptPasses {
    KeptPasses {
        binding: binding("s1", "p1", "b1"),
        passes: passes
            .iter()
            .map(|(index, digest)| (*index, digest.to_string()))
            .collect(),
    }
}

fn digests(values: &[Option<&str>]) -> Vec<Option<String>> {
    values.iter().map(|d| d.map(str::to_string)).collect()
}

fn outcome(label: &str, passed: bool, origin: Option<RunOrigin>) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: format!("{label} summary"),
        log: None,
        duration_ms: None,
        origin,
    }
}

fn set(indices: &[usize]) -> BTreeSet<usize> {
    indices.iter().copied().collect()
}

fn map(entries: &[(usize, &str)]) -> BTreeMap<usize, String> {
    entries
        .iter()
        .map(|(index, digest)| (*index, digest.to_string()))
        .collect()
}

#[test]
fn kept_needs_matching_digest() {
    let stored = stored(&[(0, "aaa"), (1, "bbb")]);
    let now = digests(&[Some("aaa"), Some("ccc"), Some("ddd")]);
    let kept = kept_indices(Some(&stored), &binding("s1", "p1", "b1"), &now);
    assert_eq!(
        kept,
        set(&[0]),
        "only a criterion whose contract digest is unchanged is kept"
    );
}

#[test]
fn kept_needs_same_session_policy_base() {
    let stored = stored(&[(0, "aaa")]);
    let now = digests(&[Some("aaa")]);
    let same = kept_indices(Some(&stored), &binding("s1", "p1", "b1"), &now);
    assert_eq!(same, set(&[0]), "the same binding keeps the pass");
    for (session, policy, base) in [("s2", "p1", "b1"), ("s1", "p2", "b1"), ("s1", "p1", "b2")] {
        let other = binding(session, policy, base);
        let kept = kept_indices(Some(&stored), &other, &now);
        assert_eq!(
            kept,
            set(&[]),
            "binding ({session}, {policy}, {base}) differs from (s1, p1, b1): nothing is kept"
        );
    }
    let nothing = kept_indices(None, &binding("s1", "p1", "b1"), &now);
    assert_eq!(nothing, set(&[]), "no stored passes keep nothing");
}

fn stage_of(stage_type: StageType, plan_version: u32) -> Stage {
    Stage {
        id: "s".to_string(),
        name: "s".to_string(),
        stage_type,
        plan_version,
        ..Default::default()
    }
}

#[test]
fn kept_only_for_eligible_jobs() {
    let standard = stage_of(StageType::Standard, 2);
    assert!(
        eligible(&standard, JobKind::Complete, CachePolicy::Use),
        "a version 2 standard stage's Complete job under the cache policy Use is eligible"
    );
    let stages = [
        (
            "integration-verify",
            stage_of(StageType::IntegrationVerify, 2),
        ),
        ("knowledge", stage_of(StageType::Knowledge, 2)),
        ("plan version 1", stage_of(StageType::Standard, 1)),
    ];
    for (what, stage) in &stages {
        assert!(
            !eligible(stage, JobKind::Complete, CachePolicy::Use),
            "a {what} stage is not eligible"
        );
    }
    for (what, kind) in [
        ("Check", JobKind::Check),
        ("VerdictComplete", JobKind::VerdictComplete),
    ] {
        assert!(
            !eligible(&standard, kind, CachePolicy::Use),
            "a {what} job is not eligible"
        );
    }
    for (what, cache) in [
        ("Refresh", CachePolicy::Refresh),
        ("Bypass", CachePolicy::Bypass),
    ] {
        assert!(
            !eligible(&standard, JobKind::Complete, cache),
            "the cache policy {what} is not eligible"
        );
    }
}

#[test]
fn failed_and_uncacheable_never_kept() {
    let outcomes = [
        outcome("acceptance-0", true, Some(RunOrigin::Ran)),
        outcome("acceptance-1", false, Some(RunOrigin::Ran)),
        outcome("acceptance-2", true, Some(RunOrigin::Ran)),
        outcome("test-integrity", true, None),
    ];
    let now = digests(&[Some("aaa"), Some("bbb"), None]);
    let kept = passes_of(binding("s1", "p1", "b1"), &now, &outcomes);
    assert_eq!(
        kept.passes,
        map(&[(0, "aaa")]),
        "a failed criterion, one without a digest and a non-acceptance outcome are not kept"
    );
}

#[test]
fn kept_carries_forward() {
    let outcomes = [
        outcome("acceptance-0", true, Some(RunOrigin::Kept)),
        outcome("acceptance-1", true, Some(RunOrigin::Ran)),
        outcome("acceptance-2", true, Some(RunOrigin::Cached)),
    ];
    let now = digests(&[Some("aaa"), Some("bbb"), Some("ccc")]);
    let kept = passes_of(binding("s9", "p9", "b9"), &now, &outcomes);
    assert_eq!(
        kept.passes,
        map(&[(0, "aaa"), (1, "bbb"), (2, "ccc")]),
        "kept, ran and cached passes are all carried into the next run"
    );
    assert_eq!(kept.binding.session_id, "s9");
    assert_eq!(kept.binding.policy, "p9");
    assert_eq!(kept.binding.base, "b9");
}

#[test]
fn kept_confirmed_before_pass() {
    assert!(confirm_kept(&[]), "no acceptance outcome confirms");
    let all_passed = [
        outcome("acceptance-1", true, Some(RunOrigin::Ran)),
        outcome("acceptance-2", true, Some(RunOrigin::Ran)),
    ];
    assert!(
        confirm_kept(&all_passed),
        "every acceptance criterion passed"
    );
    let one_failed = [
        outcome("acceptance-1", true, Some(RunOrigin::Ran)),
        outcome("acceptance-2", false, Some(RunOrigin::Ran)),
    ];
    assert!(
        !confirm_kept(&one_failed),
        "a failed acceptance criterion does not confirm"
    );
    let other_failed = [
        outcome("acceptance-1", true, Some(RunOrigin::Ran)),
        outcome("test-integrity", false, None),
    ];
    assert!(
        confirm_kept(&other_failed),
        "an outcome that is no acceptance criterion is ignored"
    );
}

fn criterion_result(duration: Duration, cached: bool) -> CriterionResult {
    let mut result = CriterionResult::new(
        "true".to_string(),
        true,
        String::new(),
        String::new(),
        Some(0),
        duration,
        false,
    );
    result.cached = cached;
    result
}

#[test]
fn outcome_carries_duration_and_origin() {
    let tmp = tempfile::tempdir().expect("a temporary directory");
    let work_dir = tmp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).expect("the work dir");
    let progress = Progress::new(&work_dir, "stage-a", "job-1");
    progress.acceptance(
        0,
        &criterion_result(Duration::from_millis(1500), false),
        &[],
    );
    progress.acceptance(1, &criterion_result(Duration::from_millis(20), true), &[]);
    let outcomes = progress.take_outcomes();
    assert_eq!(outcomes.len(), 2, "{outcomes:?}");
    assert_eq!(outcomes[0].label, "acceptance-0");
    assert_eq!(outcomes[0].duration_ms, Some(1500));
    assert!(
        matches!(outcomes[0].origin, Some(RunOrigin::Ran)),
        "a criterion that ran records origin Ran: {outcomes:?}"
    );
    assert_eq!(outcomes[1].label, "acceptance-1");
    assert!(
        matches!(outcomes[1].origin, Some(RunOrigin::Cached)),
        "a criterion the pass cache answered records origin Cached: {outcomes:?}"
    );
}

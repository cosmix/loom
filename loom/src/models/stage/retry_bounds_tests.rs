use super::RunKind::{Check, Completion};
use super::{RetryBounds, Stage, MAX_APPLIED_ORDERS, MAX_FAILED_RUNS};
use crate::fs::stage_store::{parse_stage_from_markdown, serialize_stage_to_markdown};

#[test]
fn completions_charge_for_both_repeated_and_changed_failures() {
    let mut retry = RetryBounds::default();
    assert_eq!(retry.failed_runs_after("a", 0, Completion, "x"), Some(1));
    assert_eq!(retry, RetryBounds::default());
    assert_eq!(retry.record_failed_run("a", 0, Completion, "x"), Some(1));
    assert_eq!(retry.record_failed_run("b", 0, Completion, "x"), Some(2));
    assert_eq!(retry.record_failed_run("c", 0, Completion, "y"), Some(3));
    assert_eq!(retry.failed_runs, 3);
    assert_eq!(retry.failed_runs_fingerprint.as_deref(), Some("y"));
    assert_eq!(retry.failed_runs_job.as_deref(), Some("c"));
}

#[test]
fn first_check_establishes_the_fingerprint_and_only_repeats_charge() {
    let mut retry = RetryBounds::default();
    assert_eq!(retry.record_failed_run("a", 0, Check, "x"), None);
    assert_eq!(retry.failed_runs, 0);
    assert_eq!(retry.failed_runs_fingerprint.as_deref(), Some("x"));
    assert_eq!(retry.failed_runs_job.as_deref(), Some("a"));
    assert_eq!(retry.record_failed_run("b", 0, Check, "x"), Some(1));
    assert_eq!(retry.record_failed_run("c", 0, Check, "y"), None);
    assert_eq!(retry.failed_runs, 1);
    assert_eq!(retry.record_failed_run("d", 0, Check, "x"), None);
    assert_eq!(retry.failed_runs, 1);
}

#[test]
fn checks_compare_with_the_previous_failure_across_run_kinds() {
    let mut retry = RetryBounds::default();
    assert_eq!(retry.record_failed_run("a", 0, Completion, "x"), Some(1));
    assert_eq!(retry.record_failed_run("b", 0, Check, "x"), Some(2));
    assert_eq!(retry.record_failed_run("c", 0, Completion, "y"), Some(3));
    assert_eq!(retry.record_failed_run("d", 0, Check, "x"), None);
    assert_eq!(retry.record_failed_run("e", 0, Check, "x"), Some(4));
}

#[test]
fn replay_preserves_count_and_fingerprint_for_charged_and_free_jobs() {
    let mut retry = RetryBounds::default();
    assert_eq!(retry.record_failed_run("a", 0, Check, "x"), None);
    let first = retry.clone();
    assert_eq!(retry.record_failed_run("a", 0, Check, "x"), None);
    assert_eq!(retry, first);

    assert_eq!(retry.record_failed_run("b", 0, Completion, "x"), Some(1));
    let charged = retry.clone();
    assert_eq!(retry.record_failed_run("b", 0, Completion, "y"), Some(1));
    assert_eq!(retry, charged);

    assert_eq!(retry.record_failed_run("c", 0, Check, "y"), None);
    let changed = retry.clone();
    assert_eq!(retry.failed_runs_after("c", 0, Check, "y"), Some(1));
    assert_eq!(retry.record_failed_run("c", 0, Check, "y"), Some(1));
    assert_eq!(retry, changed);
}

#[test]
fn an_applied_order_stays_a_replay_after_a_release() {
    let mut stage = Stage::default();
    stage.retry.record_failed_run("newer", 2, Completion, "x");
    stage.release_retry_bounds(stage.created_at);
    let released = stage.retry.clone();
    assert_eq!(
        stage.retry.record_failed_run("other", 2, Completion, "y"),
        None
    );
    stage.retry.clear_failed_runs("other", 2);
    assert_eq!(stage.retry, released);
    assert_eq!(
        stage.retry.record_failed_run("next", 3, Completion, "y"),
        Some(1)
    );
}

#[test]
fn two_pending_failures_applied_newest_first_both_charge_once() {
    let mut retry = RetryBounds::default();
    assert_eq!(retry.record_failed_run("b", 2, Completion, "y"), Some(1));
    assert_eq!(retry.record_failed_run("a", 1, Completion, "x"), Some(2));
    assert_eq!(retry.failed_runs, 2);
    assert_eq!(retry.failed_runs_fingerprint.as_deref(), Some("y"));
    assert_eq!(retry.failed_runs_job.as_deref(), Some("b"));
    let applied = retry.clone();
    assert_eq!(retry.record_failed_run("a", 1, Completion, "x"), Some(2));
    assert_eq!(retry.record_failed_run("b", 2, Completion, "y"), Some(2));
    assert_eq!(retry, applied);
}

#[test]
fn older_passing_job_does_not_clear_a_newer_failure() {
    let mut retry = RetryBounds::default();
    retry.record_failed_run("b", 2, Completion, "y");
    retry.clear_failed_runs("a", 1);
    assert_eq!(retry.failed_runs, 1);
    assert_eq!(retry.failed_runs_fingerprint.as_deref(), Some("y"));
    assert_eq!(retry.failed_runs_job.as_deref(), Some("b"));
}

#[test]
fn applied_orders_keep_only_the_newest_capped_window() {
    let mut retry = RetryBounds::default();
    for order in 1..=MAX_APPLIED_ORDERS as u64 + 1 {
        retry.record_failed_run(&format!("job{order}"), order, Completion, "x");
    }
    assert_eq!(retry.applied_orders.len(), MAX_APPLIED_ORDERS);
    assert_eq!(retry.applied_orders.first(), Some(&2));
    assert!(
        retry.is_replay("fresh", 1),
        "a dropped order counts as applied"
    );
    assert!(!retry.is_replay("fresh", MAX_APPLIED_ORDERS as u64 + 2));
}

#[test]
fn count_saturates_and_stays_exhausted() {
    let mut retry = RetryBounds {
        failed_runs: u32::MAX,
        ..Default::default()
    };
    assert_eq!(
        retry.record_failed_run("a", 0, Completion, "x"),
        Some(u32::MAX)
    );
    assert_eq!(retry.record_failed_run("b", 0, Check, "x"), Some(u32::MAX));
    assert_eq!(retry.failed_runs, u32::MAX);
    assert!(retry.failed_runs_exhausted());
}

#[test]
fn eighth_charge_exhausts_the_stage() {
    assert_eq!(MAX_FAILED_RUNS, 8);
    let mut retry = RetryBounds {
        failed_runs: 7,
        ..Default::default()
    };
    assert!(!retry.failed_runs_exhausted());
    assert_eq!(retry.record_failed_run("a", 0, Completion, "x"), Some(8));
    assert!(retry.failed_runs_exhausted());
}

#[test]
fn passing_job_clears_failures_and_preserves_the_review_release() {
    let mut stage = Stage::default();
    let now = stage.created_at;
    stage.release_retry_bounds(now);
    stage.retry.record_failed_run("a", 0, Completion, "x");
    stage.retry.clear_failed_runs("b", 0);
    stage.retry.clear_failed_runs("b", 0);
    assert_eq!(stage.retry.failed_runs, 0);
    assert_eq!(stage.retry.failed_runs_fingerprint, None);
    assert_eq!(stage.retry.failed_runs_job.as_deref(), Some("b"));
    assert_eq!(stage.retry.review_release_at, Some(now));
}

#[test]
fn release_forgets_the_last_job_and_sets_the_review_release() {
    let mut stage = Stage::default();
    stage.retry.record_failed_run("a", 0, Completion, "x");
    let now = stage.created_at;
    stage.release_retry_bounds(now);
    assert_eq!(stage.retry.failed_runs, 0);
    assert_eq!(stage.retry.failed_runs_fingerprint, None);
    assert_eq!(stage.retry.failed_runs_job, None);
    assert_eq!(stage.retry.review_release_at, Some(now));
}

const RETRY_KEYS: [&str; 5] = [
    "failed_runs:",
    "failed_runs_fingerprint:",
    "failed_runs_job:",
    "applied_orders:",
    "review_release_at:",
];

#[test]
fn stage_without_retry_keys_round_trips_with_defaults() {
    let markdown = serialize_stage_to_markdown(&Stage::default()).unwrap();
    for key in RETRY_KEYS {
        assert!(!markdown.contains(key), "unexpected {key} in {markdown}");
    }
    let stage = parse_stage_from_markdown(&markdown).unwrap();
    assert_eq!(stage.retry, RetryBounds::default());
}

#[test]
fn retry_keys_stay_top_level_and_prevent_double_charging_after_reload() {
    let mut stage = Stage::default();
    stage.release_retry_bounds(stage.created_at);
    stage.retry.record_failed_run("a", 1, Completion, "x");
    let markdown = serialize_stage_to_markdown(&stage).unwrap();
    for key in RETRY_KEYS {
        assert!(markdown.lines().any(|line| line.starts_with(key)), "{key}");
    }
    let mut loaded = parse_stage_from_markdown(&markdown).unwrap();
    assert_eq!(loaded.retry, stage.retry);
    assert_eq!(
        loaded.retry.record_failed_run("a", 1, Completion, "x"),
        Some(1)
    );
    assert_eq!(loaded.retry, stage.retry);
}

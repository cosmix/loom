//! Tests for failure classification and retry timing.

use super::*;

#[test]
fn test_should_auto_retry() {
    // SessionCrash should retry within limit
    assert!(should_auto_retry(&FailureType::SessionCrash, 0, 3));
    assert!(should_auto_retry(&FailureType::SessionCrash, 2, 3));
    assert!(!should_auto_retry(&FailureType::SessionCrash, 3, 3));

    // Timeout should retry within limit
    assert!(should_auto_retry(&FailureType::Timeout, 0, 3));
    assert!(should_auto_retry(&FailureType::Timeout, 2, 3));
    assert!(!should_auto_retry(&FailureType::Timeout, 3, 3));

    // ContextExhausted should never retry
    assert!(!should_auto_retry(&FailureType::ContextExhausted, 0, 3));

    // Code issues should never retry
    assert!(!should_auto_retry(&FailureType::TestFailure, 0, 3));
    assert!(!should_auto_retry(&FailureType::BuildFailure, 0, 3));
    assert!(!should_auto_retry(&FailureType::CodeError, 0, 3));

    // Other types should never retry
    assert!(!should_auto_retry(&FailureType::UserBlocked, 0, 3));
    assert!(!should_auto_retry(&FailureType::MergeConflict, 0, 3));
    assert!(!should_auto_retry(&FailureType::Unknown, 0, 3));
}

#[test]
fn crash_backoff_uses_the_crash_constants() {
    assert_eq!(
        crash_backoff(1),
        Duration::from_secs(CRASH_BACKOFF_BASE_SECS)
    );
    assert_eq!(
        crash_backoff(20),
        Duration::from_secs(CRASH_BACKOFF_MAX_SECS)
    );
    assert_eq!(crash_backoff(2), Duration::from_secs(60));
}

#[test]
fn test_calculate_backoff() {
    // retry_count=0 should return 0
    assert_eq!(calculate_backoff(0, 30, 300), Duration::from_secs(0));

    // Exponential backoff: base=30, max=300
    assert_eq!(calculate_backoff(1, 30, 300), Duration::from_secs(30));
    assert_eq!(calculate_backoff(2, 30, 300), Duration::from_secs(60));
    assert_eq!(calculate_backoff(3, 30, 300), Duration::from_secs(120));
    assert_eq!(calculate_backoff(4, 30, 300), Duration::from_secs(240));
    assert_eq!(calculate_backoff(5, 30, 300), Duration::from_secs(300)); // capped
    assert_eq!(calculate_backoff(6, 30, 300), Duration::from_secs(300)); // still capped

    // Different base and max
    assert_eq!(calculate_backoff(1, 10, 100), Duration::from_secs(10));
    assert_eq!(calculate_backoff(2, 10, 100), Duration::from_secs(20));
    assert_eq!(calculate_backoff(3, 10, 100), Duration::from_secs(40));
    assert_eq!(calculate_backoff(4, 10, 100), Duration::from_secs(80));
    assert_eq!(calculate_backoff(5, 10, 100), Duration::from_secs(100)); // capped
}

#[test]
fn test_is_backoff_elapsed() {
    // None should always return true
    assert!(is_backoff_elapsed(None, Duration::from_secs(30)));

    // Recent failure should not allow retry
    let recent = Utc::now() - chrono::Duration::seconds(10);
    assert!(!is_backoff_elapsed(Some(recent), Duration::from_secs(30)));

    // Old failure should allow retry
    let old = Utc::now() - chrono::Duration::seconds(60);
    assert!(is_backoff_elapsed(Some(old), Duration::from_secs(30)));

    // Exact boundary (edge case)
    let exactly_30_secs_ago = Utc::now() - chrono::Duration::seconds(30);
    assert!(is_backoff_elapsed(
        Some(exactly_30_secs_ago),
        Duration::from_secs(30)
    ));
}

#[test]
fn test_classify_failure() {
    // SessionCrash
    assert_eq!(
        classify_failure("Process terminated unexpectedly"),
        FailureType::SessionCrash
    );
    assert_eq!(
        classify_failure("Orphaned session detected"),
        FailureType::SessionCrash
    );

    // ContextExhausted
    assert_eq!(
        classify_failure("Context limit exceeded"),
        FailureType::ContextExhausted
    );
    assert_eq!(
        classify_failure("Token budget exhausted, initiating handoff"),
        FailureType::ContextExhausted
    );

    // TestFailure
    assert_eq!(
        classify_failure("Test assertion failed"),
        FailureType::TestFailure
    );
    assert_eq!(
        classify_failure("23 tests FAILED"),
        FailureType::TestFailure
    );

    // BuildFailure
    assert_eq!(
        classify_failure("Build failed: rustc error"),
        FailureType::BuildFailure
    );
    assert_eq!(
        classify_failure("Compilation error in main.ts (tsc)"),
        FailureType::BuildFailure
    );
}

#[test]
fn test_classify_failure_code_timeout_and_user_blocked() {
    // CodeError
    assert_eq!(
        classify_failure("Lint errors detected"),
        FailureType::CodeError
    );
    assert_eq!(
        classify_failure("Type error: undefined"),
        FailureType::CodeError
    );
    assert_eq!(classify_failure("Syntax error"), FailureType::CodeError);

    // Timeout
    assert_eq!(
        classify_failure("Stage execution timeout"),
        FailureType::Timeout
    );

    // UserBlocked
    assert_eq!(
        classify_failure("Blocked by user for review"),
        FailureType::UserBlocked
    );
    assert_eq!(
        classify_failure("Manually blocked pending approval"),
        FailureType::UserBlocked
    );
}

#[test]
fn test_classify_failure_merge_conflict_and_unknown() {
    // MergeConflict
    assert_eq!(
        classify_failure("Merge conflict in src/main.rs"),
        FailureType::MergeConflict
    );
    assert_eq!(
        classify_failure("Conflict detected during auto-merge"),
        FailureType::MergeConflict
    );

    // Unknown
    assert_eq!(
        classify_failure("Something went wrong"),
        FailureType::Unknown
    );
    assert_eq!(classify_failure(""), FailureType::Unknown);
}

#[test]
fn test_classify_failure_case_insensitive() {
    assert_eq!(
        classify_failure("Context LIMIT exceeded"),
        FailureType::ContextExhausted
    );
    assert_eq!(classify_failure("BUILD FAILED"), FailureType::BuildFailure);
}

#[test]
fn test_classify_crash_before_merge_and_context() {
    // O-12: a genuine crash whose reason incidentally contains the
    // substrings "merge" or "context" (e.g. from a repo path) must still
    // classify as SessionCrash so it is auto-retried — `crash` wins over
    // `merge`/`context`/`token`.
    assert_eq!(
        classify_failure(
            "Session crashed - see crash report at /home/u/src/merge-tool/.loom/work/x"
        ),
        FailureType::SessionCrash
    );
    assert_eq!(
        classify_failure("Session crashed in /home/u/token-app/repo"),
        FailureType::SessionCrash
    );
}

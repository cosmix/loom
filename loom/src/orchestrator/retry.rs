use crate::models::failure::FailureType;
use chrono::{DateTime, Utc};
use std::time::Duration;

/// Determines if a stage failure should trigger an automatic retry.
///
/// Only transient failures (SessionCrash, Timeout) are eligible for auto-retry,
/// and only if the retry count hasn't exceeded the maximum.
///
/// ContextExhausted uses the handoff mechanism instead of retry.
/// Code issues (TestFailure, BuildFailure, CodeError) require diagnosis.
pub fn should_auto_retry(failure_type: &FailureType, retry_count: u32, max_retries: u32) -> bool {
    if retry_count >= max_retries {
        return false;
    }

    matches!(
        failure_type,
        FailureType::SessionCrash | FailureType::Timeout
    )
}

/// Base delay of the crash auto-retry backoff, in seconds.
pub const CRASH_BACKOFF_BASE_SECS: u64 = 30;
/// Cap of the crash auto-retry backoff, in seconds.
pub const CRASH_BACKOFF_MAX_SECS: u64 = 300;

/// The delay before auto-retrying a crashed stage: [`calculate_backoff`] with
/// [`CRASH_BACKOFF_BASE_SECS`] and [`CRASH_BACKOFF_MAX_SECS`].
pub fn crash_backoff(retry_count: u32) -> Duration {
    calculate_backoff(retry_count, CRASH_BACKOFF_BASE_SECS, CRASH_BACKOFF_MAX_SECS)
}

/// Calculates exponential backoff duration for retry attempts.
///
/// Formula: base_secs * 2^(retry_count-1), capped at max_secs
///
/// # Examples
///
/// With base_secs=30, max_secs=300:
/// - Retry 1: 30s
/// - Retry 2: 60s
/// - Retry 3: 120s
/// - Retry 4: 240s
/// - Retry 5+: 300s (capped)
pub fn calculate_backoff(retry_count: u32, base_secs: u64, max_secs: u64) -> Duration {
    if retry_count == 0 {
        return Duration::from_secs(0);
    }

    // Calculate 2^(retry_count - 1)
    let exponent = retry_count - 1;
    let multiplier = 2u64.saturating_pow(exponent);

    // Calculate backoff_secs = base_secs * multiplier, capped at max_secs
    let backoff_secs = base_secs.saturating_mul(multiplier).min(max_secs);

    Duration::from_secs(backoff_secs)
}

/// Checks if enough time has elapsed since the last failure to allow a retry.
///
/// Returns true if:
/// - last_failure is None (no previous failure), or
/// - The time elapsed since last_failure is >= backoff duration
pub fn is_backoff_elapsed(last_failure: Option<DateTime<Utc>>, backoff: Duration) -> bool {
    match last_failure {
        None => true,
        Some(last_time) => {
            let now = Utc::now();
            let elapsed = now.signed_duration_since(last_time);

            // Convert backoff to chrono::Duration for comparison
            if let Ok(backoff_chrono) = chrono::Duration::from_std(backoff) {
                elapsed >= backoff_chrono
            } else {
                // If conversion fails (extremely large duration), consider backoff not elapsed
                false
            }
        }
    }
}

const FAILURE_RULES: &[(FailureType, &[&str])] = &[
    // SessionCrash: Process-level failures (transient). Checked first so a
    // crash is auto-retried regardless of incidental "merge"/"context"
    // substrings that may appear in paths elsewhere in the reason.
    (FailureType::SessionCrash, &["crash", "process", "orphan"]),
    // MergeConflict: Git merge conflicts (structural issue)
    (FailureType::MergeConflict, &["conflict", "merge"]),
    // ContextExhausted: Token/context limit reached (handled specially via handoff)
    (
        FailureType::ContextExhausted,
        &["context", "token", "handoff"],
    ),
    // Timeout: Execution timeout (possibly transient)
    (FailureType::Timeout, &["timeout"]),
    // BuildFailure: Compilation/build failures (check before TestFailure due to "failed" keyword)
    (
        FailureType::BuildFailure,
        &["build", "compilation", "rustc", "tsc"],
    ),
    // TestFailure: Test execution failures
    (FailureType::TestFailure, &["test", "assertion", "failed"]),
    // CodeError: Lint and type errors
    (FailureType::CodeError, &["lint", "type error", "syntax"]),
    // UserBlocked: Manually blocked by user
    (
        FailureType::UserBlocked,
        &["blocked by user", "manually blocked"],
    ),
];

/// Classifies a failure based on the close reason string.
///
/// Analyzes the close_reason text to determine what type of failure occurred.
/// This enables appropriate handling strategies (retry, handoff, diagnosis, etc.).
///
/// # Classification Order
///
/// Checks are performed in priority order (first match wins):
/// 1. **SessionCrash** - Process-level failures (transient)
/// 2. **MergeConflict** - Structural issue requiring manual resolution
/// 3. **ContextExhausted** - Handled by handoff mechanism, not retry
/// 4. **Timeout** - Execution timeouts (possibly transient)
/// 5. **BuildFailure** - Compilation failures (checked before TestFailure due to "failed" keyword)
/// 6. **TestFailure** - Test execution failures
/// 7. **CodeError** - Lint and type errors
/// 8. **UserBlocked** - Manual intervention
/// 9. **Unknown** - Unclassified failure
///
/// Order matters: more specific checks come first, broader checks later.
/// For example, "build failed" should match BuildFailure, not TestFailure.
///
/// **`crash` is checked before `merge`/`context`** so a genuine crash is never
/// reclassified as MergeConflict/ContextExhausted (which `should_auto_retry`
/// rejects). The caller MUST pass a path-free reason: an absolute repo path
/// such as `~/src/merge-tool/` embedded in the reason would otherwise match the
/// `merge`/`context`/`token` keywords. See `crash_handler.rs`, which classifies
/// from the bare reason BEFORE appending the crash-report path.
pub fn classify_failure(close_reason: &str) -> FailureType {
    let reason_lower = close_reason.to_lowercase();

    for (failure_type, keywords) in FAILURE_RULES {
        if keywords
            .iter()
            .any(|&keyword| reason_lower.contains(keyword))
        {
            return failure_type.clone();
        }
    }

    // Unknown: Unclassified failure
    FailureType::Unknown
}

#[cfg(test)]
#[path = "retry_tests.rs"]
mod tests;

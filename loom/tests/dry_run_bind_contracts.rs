//! Contracts for the dry-run bind finding: `loom plan verify --dry-run` names
//! a refused loopback bind as an error that points at the sandbox setting, and
//! only when the runner reported that the run had no loopback networking.

use std::time::Duration;

use loom::commands::plan::verify::dry_run::{classify, severity, DryOutcome, DrySeverity};
use loom::verify::criteria::CriterionResult;

/// A server start that failed on its port, as a confined macOS run prints it.
const BIND_FAILURE: &str = "error: Failed to start server. Is port 3000 in use? EADDRINUSE";

/// A failed run (exit 1) of a test command that printed `BIND_FAILURE`.
fn bind_failure(loopback_refused: bool) -> CriterionResult {
    let mut result = CriterionResult::new(
        "bun test".to_string(),
        false,
        String::new(),
        BIND_FAILURE.to_string(),
        Some(1),
        Duration::from_millis(40),
        false,
    );
    result.loopback_refused = loopback_refused;
    result
}

#[test]
fn dry_run_names_the_bind_setting() {
    let none: &[String] = &[];
    let outcome = classify(&bind_failure(true), none);
    let DryOutcome::RefusedBind(note) = &outcome else {
        panic!("a refused bind must be named before the run, got {outcome:?}");
    };
    assert!(
        note.contains("sandbox.network.allow_local_binding"),
        "the finding must name the setting: {note}"
    );
    for dependencies in [false, true] {
        assert_eq!(
            severity(&outcome, dependencies),
            Some(DrySeverity::Error),
            "a refused bind is an error whatever the stage depends on ({dependencies})"
        );
    }
}

#[test]
fn bind_token_without_refused_loopback_stays_red() {
    let none: &[String] = &[];
    let outcome = classify(&bind_failure(false), none);
    assert!(
        !matches!(outcome, DryOutcome::RefusedBind(_)),
        "a port clash on a run with loopback is no sandbox refusal: {outcome:?}"
    );
    assert_eq!(
        outcome,
        DryOutcome::Failed,
        "the run stays an ordinary red criterion"
    );
}

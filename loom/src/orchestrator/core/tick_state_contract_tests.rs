//! Contract: the per-tick suppression sets answer "first time" once per
//! stage (and per skip reason), and forgetting a stage resets only that stage.

use super::tick_state::{SkipReason, TickStates};

#[test]
fn forgotten_stage_retries_its_merge() {
    let mut states = TickStates::default();

    assert!(states.first_merge_retry("a"), "stage a's first retry");
    assert!(!states.first_merge_retry("a"), "stage a retries once");
    assert!(states.first_merge_retry("b"), "stage b's first retry");

    states.forget_stage("a");

    assert!(
        states.first_merge_retry("a"),
        "a forgotten stage gets its one merge retry again"
    );
    assert!(
        !states.first_merge_retry("b"),
        "forgetting stage a leaves stage b's retry spent"
    );
}

#[test]
fn skip_reasons_log_once_each() {
    let mut states = TickStates::default();

    assert!(states.first_skip_log("a", SkipReason::DependencyRefusal));
    assert!(
        states.first_skip_log("a", SkipReason::SchedulingError),
        "a second reason for the same stage is logged"
    );
    assert!(
        !states.first_skip_log("a", SkipReason::DependencyRefusal),
        "a repeated reason for the same stage is not logged again"
    );
    assert!(
        !states.first_skip_log("a", SkipReason::SchedulingError),
        "a repeated reason for the same stage is not logged again"
    );
    assert!(
        states.first_skip_log("b", SkipReason::DependencyRefusal),
        "another stage logs its own first skip"
    );

    states.forget_stage("a");
    assert!(
        states.first_skip_log("a", SkipReason::DependencyRefusal),
        "a forgotten stage logs its skips again"
    );
}

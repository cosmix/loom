//! Contract: a run that stops while agy reviews shows the agy step stopped with no review.

use super::{stopped, RunView, StopCause};
use crate::plan_server::wire::pressure::{AgyState, PressureStepKind, StepState};

#[test]
fn run_view_ends_agy() {
    let mut view = RunView::new("doc/plans/PLAN-x.md", 1, false, true);
    view.begin_agy(1, "gemini-4-carbon", "high");
    view.end(stopped(&StopCause::Holder("holder".into())));

    let run = view.view();
    assert!(run.agy);
    let agy: Vec<_> = run
        .steps
        .iter()
        .filter(|step| step.kind == PressureStepKind::Agy)
        .collect();
    assert_eq!(agy.len(), 1, "{:?}", run.steps);
    assert_eq!(agy[0].state, StepState::Stopped);
    let status = agy[0]
        .agy
        .as_ref()
        .expect("the agy step carries its status");
    assert!(
        matches!(status.state, AgyState::NoReview),
        "{:?}",
        status.state
    );
}

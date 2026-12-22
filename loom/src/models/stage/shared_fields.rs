use super::{DeadCodeCheck, RegressionTest, WiringCheck, WiringTest};
use crate::plan::schema::ReachableCheck;

/// List each field that `Stage` and `StageDefinition` carry under the same name
/// and type here alone, so both conversion directions copy it.
/// The inherent methods copy `units` and `waive` through `Stage::unit_record`.
/// The runtime `contract_session` stays with the stage record.
macro_rules! copy_shared_stage_fields {
    ($from:expr => $to:expr) => {{
        let (from, to) = (&$from, &mut $to);
        to.id = from.id.clone();
        to.name = from.name.clone();
        to.description = from.description.clone();
        to.summary = from.summary.clone();
        to.dependencies = from.dependencies.clone();
        to.parallel_group = from.parallel_group.clone();
        to.acceptance = from.acceptance.clone();
        to.setup = from.setup.clone();
        to.files = from.files.clone();
        to.artifacts = from.artifacts.clone();
        to.wiring = from.wiring.clone();
        to.wiring_tests = from.wiring_tests.clone();
        to.dead_code_check = from.dead_code_check.clone();
        to.before_stage = from.before_stage.clone();
        to.after_stage = from.after_stage.clone();
        to.sandbox = from.sandbox.clone();
        to.regression_test = from.regression_test.clone();
        to.model = from.model.clone();
        to.reasoning_effort = from.reasoning_effort.clone();
        to.code_review = from.code_review.clone();
        to.implementers = from.implementers.clone();
        to.skills = from.skills.clone();
        to.contracts = from.contracts.clone();
        to.harness = from.harness.clone();
        to.reachable = from.reachable.clone();
        to.consumer_deferred = from.consumer_deferred.clone();
        to.auto_merge = from.auto_merge;
        to.context_ceiling_tokens = from.context_ceiling_tokens;
        to.plan_overview = from.plan_overview;
        to.execution_mode = from.execution_mode;
        to.bug_fix = from.bug_fix;
        to.ultracode = from.ultracode;
        to.subagent_timeout_secs = from.subagent_timeout_secs;
        to.set_unit_fields(from.unit_fields());
    }};
}

pub(crate) use copy_shared_stage_fields;

pub(crate) fn declares_goal_checks(
    artifacts: &[String],
    wiring: &[WiringCheck],
    wiring_tests: &[WiringTest],
    dead_code_check: Option<&DeadCodeCheck>,
    regression_test: Option<&RegressionTest>,
    reachable: &[ReachableCheck],
) -> bool {
    !artifacts.is_empty()
        || !wiring.is_empty()
        || !wiring_tests.is_empty()
        || dead_code_check.is_some()
        || regression_test.is_some()
        || !reachable.is_empty()
}

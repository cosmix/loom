mod acceptance;
pub(in crate::orchestrator::signals) use acceptance::format_criterion;
mod goal_backward_section;
pub(in crate::orchestrator::signals) use goal_backward_section::format_goal_backward_verification_section;

mod dynamic;
mod recitation;
pub(in crate::orchestrator::signals::format) mod semi_stable;

pub(in crate::orchestrator::signals::format) use dynamic::format_dynamic_section;
pub(in crate::orchestrator::signals) use recitation::format_recitation_section;
pub(in crate::orchestrator::signals) use semi_stable::format_semi_stable_section;

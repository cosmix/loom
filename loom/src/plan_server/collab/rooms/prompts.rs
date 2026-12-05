//! Answer eligibility for room permission and session fetch prompts.

use crate::plan_server::hosted::access::{permits, Action, FeatureRole};

/// Record the first answer inside the caller's transaction. A second answer returns false.
pub use super::records::answer_prompt as record_answer;

#[derive(Debug, PartialEq, Eq)]
pub enum Answerer {
    Asker,
    OnBehalf,
    No,
}

pub fn answerer(
    answerer_in_room: bool,
    asker_in_room: bool,
    is_asker: bool,
    role: FeatureRole,
) -> Answerer {
    if !answerer_in_room {
        return Answerer::No;
    }
    if is_asker && permits(role, Action::AnswerOwnPrompt, true) {
        return Answerer::Asker;
    }
    if !is_asker && !asker_in_room && permits(role, Action::AnswerOrphanPrompt, false) {
        return Answerer::OnBehalf;
    }
    Answerer::No
}

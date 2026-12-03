use super::{Action, FeatureRole, Target};

/// The role permissions in section 02 of the planner collaboration contract.
pub fn permits(role: FeatureRole, action: Action, own: bool) -> bool {
    use FeatureRole::{Commenter, Editor, Owner};

    match action {
        Action::SeeFeature => true,
        Action::ReadDocuments => true,
        Action::SeePresence => true,
        Action::SeeRoles => true,
        Action::JoinChat => true,
        Action::StopTurn => true,
        Action::ReadComments => true,
        Action::ReadHistory => true,
        Action::PostToPeople => role >= Commenter,
        Action::StartThread => role >= Commenter,
        Action::AttachSuggestion => role >= Commenter,
        Action::EditOwnComment => role >= Commenter && own,
        Action::ResolveThread => role >= Editor || (role == Commenter && own),
        Action::Approve => role >= Commenter,
        Action::EditDocuments => role >= Editor,
        Action::DecideSuggestion => role >= Editor,
        Action::StartChat => role >= Editor,
        Action::AddressClaude => role >= Editor,
        Action::AnswerOwnPrompt => role >= Editor,
        Action::AnswerOrphanPrompt => role >= Editor,
        Action::EndChat => role >= Editor,
        Action::RestoreVersion => role >= Editor,
        Action::TriageFindings => role >= Editor,
        Action::RequestReview => role == Owner,
        Action::MarkSettled => role == Owner,
        Action::CommitChanges => role == Owner,
        Action::GrantRoles => role == Owner,
    }
}

/// The fixed role for shared documents. Feature and standalone roles are decided separately.
pub fn role_for_open_target(target: &Target) -> Option<FeatureRole> {
    match target {
        Target::ProjectWide => Some(FeatureRole::Viewer),
        Target::Feature(_) | Target::Standalone => None,
    }
}

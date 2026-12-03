//! Contract `permission-table-matches-section-02`: `permits` answers section 02's role
//! permission table row for row, with "Own" rows refused when the actor does not own the item.

use super::{permits, Action, FeatureRole};

/// One cell of section 02's table: always refused, allowed only on the actor's own item, or
/// always allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    No,
    Own,
    Yes,
}

use Cell::{No, Own, Yes};

const ROLES: [FeatureRole; 4] = [
    FeatureRole::Viewer,
    FeatureRole::Commenter,
    FeatureRole::Editor,
    FeatureRole::Owner,
];

/// Section 02 "Role permissions", in the table's order: Viewer, Commenter, Editor, Owner.
const TABLE: &[(Action, [Cell; 4])] = &[
    (Action::SeeFeature, [Yes, Yes, Yes, Yes]),
    (Action::ReadDocuments, [Yes, Yes, Yes, Yes]),
    (Action::SeePresence, [Yes, Yes, Yes, Yes]),
    (Action::SeeRoles, [Yes, Yes, Yes, Yes]),
    (Action::JoinChat, [Yes, Yes, Yes, Yes]),
    (Action::StopTurn, [Yes, Yes, Yes, Yes]),
    (Action::ReadComments, [Yes, Yes, Yes, Yes]),
    (Action::ReadHistory, [Yes, Yes, Yes, Yes]),
    (Action::PostToPeople, [No, Yes, Yes, Yes]),
    (Action::StartThread, [No, Yes, Yes, Yes]),
    (Action::AttachSuggestion, [No, Yes, Yes, Yes]),
    (Action::EditOwnComment, [No, Own, Own, Own]),
    (Action::ResolveThread, [No, Own, Yes, Yes]),
    (Action::Approve, [No, Yes, Yes, Yes]),
    (Action::EditDocuments, [No, No, Yes, Yes]),
    (Action::DecideSuggestion, [No, No, Yes, Yes]),
    (Action::StartChat, [No, No, Yes, Yes]),
    (Action::AddressClaude, [No, No, Yes, Yes]),
    (Action::AnswerOwnPrompt, [No, No, Yes, Yes]),
    (Action::AnswerOrphanPrompt, [No, No, Yes, Yes]),
    (Action::EndChat, [No, No, Yes, Yes]),
    (Action::RestoreVersion, [No, No, Yes, Yes]),
    (Action::TriageFindings, [No, No, Yes, Yes]),
    (Action::RequestReview, [No, No, No, Yes]),
    (Action::MarkSettled, [No, No, No, Yes]),
    (Action::CommitChanges, [No, No, No, Yes]),
    (Action::GrantRoles, [No, No, No, Yes]),
];

/// Every `Action` variant once; the exhaustive match fails to compile when a variant is added
/// without a row above.
fn row_of(action: Action) -> [Cell; 4] {
    let listed = match action {
        Action::SeeFeature
        | Action::ReadDocuments
        | Action::SeePresence
        | Action::SeeRoles
        | Action::JoinChat
        | Action::StopTurn
        | Action::ReadComments
        | Action::ReadHistory
        | Action::PostToPeople
        | Action::StartThread
        | Action::AttachSuggestion
        | Action::EditOwnComment
        | Action::ResolveThread
        | Action::Approve
        | Action::EditDocuments
        | Action::DecideSuggestion
        | Action::StartChat
        | Action::AddressClaude
        | Action::AnswerOwnPrompt
        | Action::AnswerOrphanPrompt
        | Action::EndChat
        | Action::RestoreVersion
        | Action::TriageFindings
        | Action::RequestReview
        | Action::MarkSettled
        | Action::CommitChanges
        | Action::GrantRoles => TABLE.iter().find(|(row, _)| *row == action),
    };
    listed
        .unwrap_or_else(|| panic!("{action:?} has no row in section 02's table"))
        .1
}

fn expected(cell: Cell, own: bool) -> bool {
    match cell {
        No => false,
        Own => own,
        Yes => true,
    }
}

#[test]
fn permission_table_matches_section_02() {
    let mut mismatches = Vec::new();
    for (action, _) in TABLE {
        let cells = row_of(*action);
        for (role, cell) in ROLES.iter().zip(cells) {
            for own in [false, true] {
                let answer = permits(*role, *action, own);
                if answer != expected(cell, own) {
                    mismatches.push(format!(
                        "{action:?} for {role:?} with own={own}: permits said {answer}, \
                         section 02 says {cell:?}"
                    ));
                }
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));

    assert!(
        !permits(FeatureRole::Owner, Action::EditOwnComment, false),
        "EditOwnComment needs own even for an owner"
    );
    assert!(
        !permits(FeatureRole::Commenter, Action::ResolveThread, false),
        "a commenter resolves only their own thread"
    );
    assert!(permits(FeatureRole::Editor, Action::ResolveThread, false));
}

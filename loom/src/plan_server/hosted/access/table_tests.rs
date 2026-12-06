use crate::fs::docs_root::DocsRoot;
use crate::plan_server::request::QueryParams;

use super::{permits, resolve, role_for_open_target, Action, FeatureRole, Target, TargetFrom};

enum Cell {
    No,
    Own,
    Yes,
}

use Cell::{No, Own, Yes};
use FeatureRole::{Commenter, Editor, Owner, Viewer};

fn assert_row(action: Action, cells: [Cell; 4]) {
    for (role, cell) in [Viewer, Commenter, Editor, Owner].into_iter().zip(cells) {
        for own in [false, true] {
            let expected = match cell {
                No => false,
                Own => own,
                Yes => true,
            };
            assert_eq!(permits(role, action, own), expected, "{role:?}, own={own}");
        }
    }
}

macro_rules! permission_tests {
    ($($name:ident: $action:ident => $cells:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_row(Action::$action, $cells);
            }
        )*
    };
}

permission_tests! {
    test_see_feature_all_roles: SeeFeature => [Yes, Yes, Yes, Yes];
    test_read_documents_all_roles: ReadDocuments => [Yes, Yes, Yes, Yes];
    test_see_presence_all_roles: SeePresence => [Yes, Yes, Yes, Yes];
    test_see_roles_all_roles: SeeRoles => [Yes, Yes, Yes, Yes];
    test_join_chat_all_roles: JoinChat => [Yes, Yes, Yes, Yes];
    test_stop_turn_all_roles: StopTurn => [Yes, Yes, Yes, Yes];
    test_read_comments_all_roles: ReadComments => [Yes, Yes, Yes, Yes];
    test_read_history_all_roles: ReadHistory => [Yes, Yes, Yes, Yes];
    test_post_to_people_commenter_up: PostToPeople => [No, Yes, Yes, Yes];
    test_start_thread_commenter_up: StartThread => [No, Yes, Yes, Yes];
    test_attach_suggestion_commenter_up: AttachSuggestion => [No, Yes, Yes, Yes];
    test_edit_own_comment_commenter_up: EditOwnComment => [No, Own, Own, Own];
    test_resolve_thread_own_for_commenter: ResolveThread => [No, Own, Yes, Yes];
    test_approve_commenter_up: Approve => [No, Yes, Yes, Yes];
    test_edit_documents_editor_up: EditDocuments => [No, No, Yes, Yes];
    test_decide_suggestion_editor_up: DecideSuggestion => [No, No, Yes, Yes];
    test_start_chat_editor_up: StartChat => [No, No, Yes, Yes];
    test_address_claude_editor_up: AddressClaude => [No, No, Yes, Yes];
    test_answer_own_prompt_editor_up: AnswerOwnPrompt => [No, No, Yes, Yes];
    test_answer_orphan_prompt_editor_up: AnswerOrphanPrompt => [No, No, Yes, Yes];
    test_end_chat_editor_up: EndChat => [No, No, Yes, Yes];
    test_restore_version_editor_up: RestoreVersion => [No, No, Yes, Yes];
    test_triage_findings_editor_up: TriageFindings => [No, No, Yes, Yes];
    test_request_review_owner_only: RequestReview => [No, No, No, Yes];
    test_mark_settled_owner_only: MarkSettled => [No, No, No, Yes];
    test_commit_changes_owner_only: CommitChanges => [No, No, No, Yes];
    test_grant_roles_owner_only: GrantRoles => [No, No, No, Yes];
}

fn params(raw: &str) -> QueryParams {
    QueryParams::parse(Some(raw)).expect("valid query")
}

#[test]
fn test_resolve_document_query_doc_relative() {
    let from = TargetFrom::DocQuery("path");
    let query = params("path=product%2Falpha%2Findex.md");
    assert_eq!(
        resolve(&from, "/api/doc", &query, &DocsRoot::default()),
        Some(Target::Feature("alpha".into()))
    );

    let query = params("path=doc/product/alpha/index.md");
    assert_eq!(
        resolve(&from, "/api/doc", &query, &DocsRoot::default()),
        Some(Target::ProjectWide)
    );
}

#[test]
fn test_resolve_repository_document_query_requires_doc_prefix() {
    let from = TargetFrom::RepoDocQuery("path");
    let query = params("path=doc/product/alpha/index.md");
    assert_eq!(
        resolve(&from, "/api/at-commit", &query, &DocsRoot::default()),
        Some(Target::Feature("alpha".into()))
    );

    let query = params("path=product/alpha/index.md");
    assert_eq!(
        resolve(&from, "/api/at-commit", &query, &DocsRoot::default()),
        None
    );
}

#[test]
fn test_resolve_document_query_invalid_path() {
    let doc_from = TargetFrom::DocQuery("path");
    for raw in [
        "",
        "path=",
        "path=/alpha.md",
        "path=product//alpha.md",
        "path=../alpha.md",
    ] {
        assert_eq!(
            resolve(&doc_from, "/api/doc", &params(raw), &DocsRoot::default()),
            None,
            "{raw}"
        );
    }

    let repo_from = TargetFrom::RepoDocQuery("path");
    for raw in ["path=doc/", "path=doc/../alpha.md", "path=doc//alpha.md"] {
        assert_eq!(
            resolve(
                &repo_from,
                "/api/at-commit",
                &params(raw),
                &DocsRoot::default()
            ),
            None,
            "{raw}"
        );
    }
}

#[test]
fn test_resolve_document_query_classifies_standalone_and_project_wide() {
    let from = TargetFrom::DocQuery("path");
    for raw in [
        "path=plans/PLAN-alpha.md",
        "path=plans/briefs/alpha/brief.md",
        "path=plans/archive/REVIEW-PLAN-alpha.md",
    ] {
        assert_eq!(
            resolve(&from, "/api/doc", &params(raw), &DocsRoot::default()),
            Some(Target::Standalone)
        );
    }

    let query = params("path=loom/knowledge/index.md");
    assert_eq!(
        resolve(&from, "/api/doc", &query, &DocsRoot::default()),
        Some(Target::ProjectWide)
    );
}

#[test]
fn test_resolve_feature_query_validates_slug() {
    let from = TargetFrom::Query("feature");
    let path = "/api/settle-all";
    assert_eq!(
        resolve(
            &from,
            path,
            &params("feature=alpha-1"),
            &DocsRoot::default()
        ),
        Some(Target::Feature("alpha-1".into()))
    );
    for raw in [
        "",
        "feature=",
        "feature=Alpha",
        "feature=archive",
        "feature=alpha%2Fbeta",
    ] {
        assert_eq!(
            resolve(&from, path, &params(raw), &DocsRoot::default()),
            None,
            "{raw}"
        );
    }
}

#[test]
fn test_resolve_path_tail_requires_prefix_and_slug() {
    let from = TargetFrom::PathTail("/api/trace/");
    let query = QueryParams::default();
    assert_eq!(
        resolve(&from, "/api/trace/alpha", &query, &DocsRoot::default()),
        Some(Target::Feature("alpha".into()))
    );
    for path in ["/api/trace/", "/api/trace/alpha/beta", "/api/other/alpha"] {
        assert_eq!(
            resolve(&from, path, &query, &DocsRoot::default()),
            None,
            "{path}"
        );
    }
}

#[test]
fn test_role_for_open_target_project_wide_only() {
    assert_eq!(role_for_open_target(&Target::ProjectWide), Some(Viewer));
    assert_eq!(role_for_open_target(&Target::Standalone), None);
    assert_eq!(role_for_open_target(&Target::Feature("alpha".into())), None);
}

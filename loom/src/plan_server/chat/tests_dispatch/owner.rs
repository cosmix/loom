//! What a chat belongs to: the plan a start names, and what a send's fallback start keeps.

use super::super::tests::{browser, ok_result, wait_until, Fixture};
use super::{fixture, refused, send};
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_session::bridge::{EndCause, EndMode};
use crate::planning::project::Project;

/// A chat given `feature` or `plan`, ended, then a send that names it.
fn send_after_chat_with(feature: Option<&str>, plan: Option<&str>) {
    let f = with_standalone_plan();
    let tab = f.connect(&browser());
    let first = f.start(&tab);
    let (feature, plan) = (feature.map(str::to_owned), plan.map(str::to_owned));
    f.bridge.set_owner(&first.id, feature, plan).unwrap();
    let ended = f.bridge.end(&first.id, EndMode::Teardown, EndCause::Caller);
    assert!(ended.is_ok(), "{ended:?}");
    wait_until("the session gone", || f.bridge.sessions().is_empty());

    let late = send(&first.id, "Carry on", Vec::new());
    assert_eq!(f.command(&tab, late), refused("no chat is running"));
    assert!(f.bridge.sessions().is_empty(), "no replacement started");
}

#[test]
fn a_send_to_a_dead_chat_of_a_feature_starts_no_replacement() {
    send_after_chat_with(Some("demo"), None);
}

#[test]
fn a_send_to_a_dead_chat_of_a_plan_starts_no_replacement() {
    send_after_chat_with(None, Some("solo"));
}

/// A kickoff names its feature before it writes it.
#[test]
fn a_send_to_a_dead_chat_of_an_unwritten_feature_starts_no_replacement() {
    send_after_chat_with(Some("not-written-yet"), None);
}

fn with_standalone_plan() -> Fixture {
    let f = fixture(false);
    let root = f.ctx.root();
    std::fs::create_dir_all(root.join("doc/plans")).unwrap();
    std::fs::write(
        root.join("doc/plans/PLAN-solo.md"),
        "# Solo\nImplements: none\n",
    )
    .unwrap();
    *f.ctx.project_mut() = Project::load(root).unwrap();
    f
}

fn start_for_plan(plan: &str) -> ChatCommand {
    ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: None,
        feature: None,
        plan: Some(plan.into()),
        text: Some("Plan the next step.".into()),
        attachments: Vec::new(),
    }
}

#[test]
fn a_chat_started_for_a_standalone_plan_belongs_to_it() {
    let f = with_standalone_plan();
    let tab = f.connect(&browser());
    assert_eq!(f.command(&tab, start_for_plan("solo")), ok_result());
    let session = f.bridge.chat_snapshot(true).session.unwrap();
    assert_eq!(session.plan.as_deref(), Some("solo"));
    assert_eq!(session.feature, None);
}

#[test]
fn a_start_for_an_unknown_plan_is_refused_and_leaves_authoring_free() {
    let f = with_standalone_plan();
    let tab = f.connect(&browser());
    assert_eq!(
        f.command(&tab, start_for_plan("../missing")),
        refused("unknown plan: ../missing")
    );
    assert!(f.ctx.authoring().holder().is_none());
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn a_start_naming_both_a_feature_and_a_plan_is_refused() {
    let f = with_standalone_plan();
    let tab = f.connect(&browser());
    let cmd = ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: None,
        feature: Some("demo".into()),
        plan: Some("solo".into()),
        text: Some("Plan the next step.".into()),
        attachments: Vec::new(),
    };
    assert_eq!(f.command(&tab, cmd), refused("Use the room's composer."));
    assert!(f.bridge.chat_session_id().is_none());
}

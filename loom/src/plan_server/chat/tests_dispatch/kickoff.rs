//! Kickoff starts, holder confirmation and the taking-shape frames.

use crate::fs::docs_root::DocsRoot;
use std::fs::OpenOptions;
use std::io::Write;

use serde_json::{json, Value};

use super::super::publish;
use super::super::tests::{browser, wait_for, wait_until, Fixture, Tab};
use super::{fixture, ok_result, opening, received_frames, record_guidance, refused};
use crate::plan_server::authoring::{Refusal, Take};
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_session::bridge::host::LaunchSpec;
use crate::plan_session::bridge::registry::read_record;
use crate::plan_session::bridge::{EndCause, EndMode};
use crate::plan_session::model::{ChatDelta, Item, SessionState};
use crate::plan_session::scope::{self, KickoffGrant, KickoffSize, SessionScope};

pub(super) fn offer(id: &str, feature: Option<&str>) -> ChatCommand {
    ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: Some(id.into()),
        feature: feature.map(str::to_owned),
        plan: None,
        text: None,
        attachments: Vec::new(),
    }
}

pub(super) fn confirm(session: &str, size: KickoffSize, name: &str) -> ChatCommand {
    ChatCommand::ConfirmKickoff {
        session: Some(session.into()),
        client_id: Some("c1".into()),
        size,
        name: name.into(),
    }
}

pub(super) fn launch(f: &Fixture, tab: &Tab, id: &str, feature: Option<&str>) -> LaunchSpec {
    assert_eq!(f.command(tab, offer(id, feature)), ok_result());
    let id = wait_for("the chat", || f.bridge.chat_session_id());
    f.launched(&id)
}

pub(super) fn append(f: &Fixture, s: &LaunchSpec, mut record: Value) {
    let path = f.bridge.transcripts(&s.id).unwrap().main.unwrap();
    record["uuid"] = json!(uuid::Uuid::new_v4().to_string());
    record["sessionId"] = json!(s.id);
    record["timestamp"] = json!(chrono::Utc::now().to_rfc3339());
    let mut file = OpenOptions::new().append(true).open(path).unwrap();
    writeln!(file, "{record}").unwrap();
}

pub(super) fn shape(f: &Fixture, s: &LaunchSpec, tab: &Tab, problem: &str) -> Value {
    let markdown = format!(
        "```loom-kickoff\n{}\n```",
        json!({"size": "feature", "name": "fresh", "proposal": true, "problem": problem})
    );
    append(
        f,
        s,
        json!({"type": "assistant", "message": {
            "id": "proposal", "role": "assistant",
            "content": [{"type": "text", "text": markdown}], "stop_reason": "end_turn"
        }}),
    );
    wait_for("the kickoff frame", || {
        tab.frames()
            .into_iter()
            .rev()
            .find(|frame| frame["type"] == "kickoff" && frame["shape"]["problem"] == problem)
    })
}

/// Append an assistant `loom-kickoff` block holding `shape`; the kickoff frame it produces.
pub(super) fn block(f: &Fixture, s: &LaunchSpec, tab: &Tab, shape: Value) -> Value {
    let markdown = format!("```loom-kickoff\n{shape}\n```");
    let content = json!([{"type": "text", "text": markdown}]);
    let message =
        json!({"id": "block", "role": "assistant", "content": content, "stop_reason": "end_turn"});
    append(f, s, json!({"type": "assistant", "message": message}));
    wait_for("the kickoff frame", || {
        tab.frames().into_iter().rev().find(|frame| {
            frame["type"] == "kickoff" && frame["shape"]["problem"] == shape["problem"]
        })
    })
}

#[test]
fn both_kickoff_offers_write_an_unarmed_scope_without_team_environment() {
    for (id, size) in [
        ("kickoff", KickoffSize::Feature),
        ("kickoff-small", KickoffSize::Plan),
    ] {
        let f = fixture(false);
        let tab = f.connect(&browser());
        let s = launch(&f, &tab, id, None);

        let SessionScope::Kickoff(kickoff) = scope::load(&s.dir, &DocsRoot::default()).unwrap()
        else {
            panic!("kickoff scope missing");
        };
        assert_eq!(kickoff.size, size, "the offer's size");
        assert_eq!(kickoff.grant, None);
        assert!(kickoff.existing.contains(&"doc/product/demo".into()));
        assert!(s.extra_env.is_empty());
    }
}

#[test]
fn a_standalone_kickoff_keeps_plan_size_whatever_its_block_says() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = launch(&f, &tab, "kickoff-small", None);
    opening(&f, &s);
    f.spool(&s, "UserPromptSubmit", json!({"prompt": "opening"}));
    f.wait_state(&s, SessionState::Working);

    let view = shape(&f, &s, &tab, "A small piece of work");

    assert_eq!(view["shape"]["size"], "plan");
}

#[test]
fn an_ordinary_offer_writes_no_scope_and_sets_no_team_environment() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    record_guidance(&f);
    let s = launch(&f, &tab, "refine:doc/product/demo/index.md", None);

    assert!(!s.dir.scope().exists());
    assert_eq!(
        scope::load(&s.dir, &DocsRoot::default()).unwrap(),
        SessionScope::Open
    );
    assert!(s.extra_env.is_empty());
}

#[test]
fn confirming_before_a_chat_exists_refuses_without_starting_one() {
    let f = fixture(false);
    let holder = browser();
    let tab = f.connect(&holder);
    f.ctx.require_authoring(&holder, Take::TakeIfFree).unwrap();

    let unnamed = ChatCommand::ConfirmKickoff {
        session: None,
        client_id: Some("c1".into()),
        size: KickoffSize::Feature,
        name: "fresh".into(),
    };
    assert_eq!(f.command(&tab, unnamed), refused("no chat is running"));
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn a_non_holder_cannot_confirm_the_kickoff() {
    let f = fixture(false);
    let holder = f.connect(&browser());
    let observer = f.connect(&browser());
    let s = launch(&f, &holder, "kickoff", None);
    let error = f.ctx.refusal_message(&Refusal::NotHolder {
        holder: holder.conn.public_id.clone(),
    });

    assert_eq!(
        f.command(&observer, confirm(&s.id, KickoffSize::Feature, "fresh")),
        refused(error)
    );
    let SessionScope::Kickoff(kickoff) = scope::load(&s.dir, &DocsRoot::default()).unwrap() else {
        panic!("kickoff scope missing");
    };
    assert_eq!(kickoff.grant, None);
}

pub(super) fn ready_proposal(f: &Fixture, tab: &Tab, offer: &str) -> LaunchSpec {
    let s = launch(f, tab, offer, None);
    opening(f, &s);
    f.spool(&s, "UserPromptSubmit", json!({"prompt": "opening"}));
    f.wait_state(&s, SessionState::Working);
    shape(f, &s, tab, "A fresh feature");
    f.spool(&s, "Stop", json!({}));
    f.wait_state(&s, SessionState::Idle);
    s
}

#[test]
fn confirmation_arms_one_target_sends_one_message_and_publishes_the_target() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = ready_proposal(&f, &tab, "kickoff");
    let expected = "The user confirmed the feature \"fresh\" and asked you to write it now. You may now create doc/product/fresh/index.md";

    assert_eq!(
        f.command(&tab, confirm(&s.id, KickoffSize::Feature, "fresh")),
        ok_result()
    );

    wait_until("the confirmation paste", || {
        f.host.delivered_to(&s.socket).len() == 2
    });
    assert_eq!(f.host.delivered_to(&s.socket)[1], expected);
    let SessionScope::Kickoff(kickoff) = scope::load(&s.dir, &DocsRoot::default()).unwrap() else {
        panic!("kickoff scope missing");
    };
    assert_eq!(
        kickoff.grant,
        Some(KickoffGrant {
            size: KickoffSize::Feature,
            name: "fresh".into()
        })
    );
    assert!(received_frames(&f, &tab).iter().any(|frame| {
        frame["type"] == "kickoff" && frame["target"] == "doc/product/fresh/index.md"
    }));
    assert_eq!(
        f.command(&tab, confirm(&s.id, KickoffSize::Feature, "another")),
        refused("This kickoff already has a confirmed target.")
    );
    assert_eq!(f.host.delivered_to(&s.socket).len(), 2);
}

#[test]
fn confirmation_makes_the_named_feature_or_plan_the_sessions_owner() {
    for (offer, size, feature, plan) in [
        ("kickoff", KickoffSize::Feature, Some("fresh"), None),
        ("kickoff-small", KickoffSize::Plan, None, Some("fresh")),
    ] {
        let f = fixture(false);
        let tab = f.connect(&browser());
        let s = ready_proposal(&f, &tab, offer);

        assert_eq!(f.command(&tab, confirm(&s.id, size, "fresh")), ok_result());

        let session = f.bridge.chat_snapshot_of(&s.id).unwrap().session.unwrap();
        assert_eq!(session.feature.as_deref(), feature);
        assert_eq!(session.plan.as_deref(), plan);
        wait_until("the rewritten record", || {
            read_record(&s.dir)
                .is_ok_and(|r| r.feature.as_deref() == feature && r.plan.as_deref() == plan)
        });
        wait_until("the published view", || {
            received_frames(&f, &tab).iter().any(|frame| {
                let delta = &frame["delta"];
                delta["op"] == "session"
                    && delta["session"]["feature"].as_str() == feature
                    && delta["session"]["plan"].as_str() == plan
            })
        });
    }
}

#[test]
fn a_standalone_plan_confirmation_names_its_document_and_brief_bundle() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = ready_proposal(&f, &tab, "kickoff-small");

    assert_eq!(
        f.command(&tab, confirm(&s.id, KickoffSize::Plan, "fresh")),
        ok_result()
    );

    wait_until("the confirmation paste", || {
        f.host.delivered_to(&s.socket).len() == 2
    });
    assert_eq!(
        f.host.delivered_to(&s.socket)[1],
        "The user confirmed the standalone plan \"fresh\" and asked you to write it now. You may now create doc/plans/PLAN-fresh.md and files inside doc/plans/briefs/fresh/"
    );
    assert!(scope::load(&s.dir, &DocsRoot::default())
        .unwrap()
        .allows_write(
            std::path::Path::new("doc/plans/briefs/fresh/implementation.md"),
            &DocsRoot::default(),
        )
        .is_ok());
}

#[test]
fn an_existing_feature_cannot_be_confirmed() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = launch(&f, &tab, "kickoff", None);

    assert_eq!(
        f.command(&tab, confirm(&s.id, KickoffSize::Feature, "demo")),
        refused("The target already exists at doc/product/demo.")
    );
    let SessionScope::Kickoff(kickoff) = scope::load(&s.dir, &DocsRoot::default()).unwrap() else {
        panic!("kickoff scope missing");
    };
    assert_eq!(kickoff.grant, None);
    assert!(f.host.delivered_to(&s.socket).is_empty());
}

#[test]
fn confirmation_in_an_ordinary_chat_is_refused() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = f.start(&tab);

    assert_eq!(
        f.command(&tab, confirm(&s.id, KickoffSize::Feature, "fresh")),
        refused("This session is not a kickoff session.")
    );
}

#[test]
fn confirmation_is_refused_when_read_only_or_stopping() {
    for read_only in [true, false] {
        let f = fixture(read_only);
        let tab = f.connect(&browser());
        let expected = if read_only {
            "loom plan is in read-only mode"
        } else {
            f.ctx.shutdown().abort_all();
            "loom plan is stopping"
        };

        assert_eq!(
            f.command(&tab, confirm("a-kickoff", KickoffSize::Feature, "fresh")),
            refused(expected)
        );
        assert!(f.bridge.chat_session_id().is_none());
    }
}

#[test]
fn text_proposals_are_broadcast_replayed_on_open_and_cleared_at_session_end() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = launch(&f, &tab, "kickoff", None);
    opening(&f, &s);
    f.spool(&s, "UserPromptSubmit", json!({"prompt": "opening"}));
    f.wait_state(&s, SessionState::Working);

    let view = shape(&f, &s, &tab, "First proposal");
    assert_eq!(view["session"], s.id);
    assert!(view["target"].is_null());
    wait_until("the text item", || {
        tab.frames().iter().any(|frame| {
            let delta = &frame["delta"];
            delta["op"] == "item_added" && delta["item"]["type"] == "text"
        })
    });
    let opened = f.connect(&browser()).opened;
    assert!(opened.iter().any(|frame| frame == &view));
    let updated = shape(&f, &s, &tab, "Updated proposal");
    assert!(f
        .connect(&browser())
        .opened
        .iter()
        .any(|frame| frame == &updated));

    f.bridge
        .end(&s.id, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    wait_until("the ended session", || !f.ended(&s.id).is_empty());
    let opened = f.connect(&browser()).opened;
    assert!(!opened.iter().any(|frame| frame["type"] == "kickoff"));
}

#[test]
fn replacing_a_text_item_publishes_the_latest_kickoff_shape() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = ready_proposal(&f, &tab, "kickoff");
    let state = f.ctx.services().chat_state();
    let turn_id = f
        .bridge
        .chat_snapshot_of(&s.id)
        .unwrap()
        .turns
        .last()
        .unwrap()
        .id
        .clone();
    let delta = ChatDelta::ItemReplaced {
        turn_id,
        item: Item::Text {
            id: "replacement".into(),
            markdown: "```loom-kickoff\n{\"problem\":\"Replacement\"}\n```".into(),
        },
    };

    publish::delta(&f.ctx, state, &s.id, &delta);

    let frames = received_frames(&f, &tab);
    assert!(frames.iter().any(|frame| {
        frame["type"] == "kickoff"
            && frame["session"] == s.id
            && frame["shape"]["problem"] == "Replacement"
    }));
    assert!(frames.iter().any(|frame| {
        frame["type"] == "chat"
            && frame["delta"]["op"] == "item_replaced"
            && frame["delta"]["item"]["id"] == "replacement"
    }));
}

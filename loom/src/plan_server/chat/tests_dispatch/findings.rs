//! A start whose first message carries a findings chip: no offer reaches the session.

use super::recording::record_guidance;
use super::{fixture, opening};
use crate::plan_server::chat::room_start;
use crate::plan_server::chat::tests::{browser, ok_result, wait_for};
use crate::plan_server::collab::rooms::records::{ChatRecord, ChatState};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_session::attachments::{AttachmentInput, FindingsAttachmentInput};
use crate::plan_session::kind::SessionDir;
use crate::plan_session::model::{Item, Origin};
use crate::planning::project::Project;

#[test]
fn a_findings_chip_drops_the_offer_and_marks_the_generated_opening() {
    let f = fixture(false);
    let ledger = f.ctx.root().join("doc/plans/demo/findings.md");
    std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    std::fs::write(&ledger, "## F-1 One\n\nStatus: open\n\nOne thing.\n").unwrap();
    *f.ctx.project_mut() = Project::load(f.ctx.root()).unwrap();
    let tab = f.connect(&browser());
    let guidance = record_guidance(&f);
    let chip: FindingsAttachmentInput = serde_json::from_value(serde_json::json!({
        "kind": "findings", "feature": "demo", "ids": ["F-1"], "group": null, "label": "F-1"
    }))
    .unwrap();
    let cmd = ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: Some("plan-follow-ups".into()),
        feature: Some("demo".into()),
        plan: None,
        text: Some("Fix it.".into()),
        attachments: vec![AttachmentInput::Findings(chip)],
    };

    assert_eq!(f.command(&tab, cmd), ok_result());
    let id = wait_for("the findings chat", || f.bridge.chat_session_id());
    let item = opening(&f, &f.launched(&id));

    let calls = guidance.calls.lock().unwrap().clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, None, "the offer is dropped");
    assert!(matches!(
        item,
        Item::User {
            origin: Some(Origin::Offer),
            ..
        }
    ));
    assert_eq!(f.bridge.chat_snapshot(true).session.unwrap().offer, None);
}

/// A room that has no session yet, created with `offer`.
fn room_with_offer(offer: &str) -> ChatRecord {
    ChatRecord {
        id: "room".into(),
        feature: "demo".into(),
        plan: None,
        name: "room".into(),
        offer: Some(offer.into()),
        started_by: PersonId("ada".into()),
        started_at: String::new(),
        state: ChatState::Starting,
        session: None,
        ended_by: None,
        ended_at: None,
        end_cause: None,
        last_message_at: None,
        last_reply_at: None,
        last_reply_excerpt: None,
        start_client_id: None,
    }
}

#[test]
fn a_room_start_with_a_findings_chip_drops_the_offer_and_its_team() {
    let f = fixture(false);
    let guidance = record_guidance(&f);
    let opening = "@claude fix it\n\n<loom-attachments>\n\
        [1] findings doc/plans/demo/findings.md F-1 \"F-1\"\n> F-1 One thing.\n\
        </loom-attachments>";

    let room = room_with_offer("draft-all-sections");
    let request = room_start::request(&f.ctx, &room, opening.to_owned()).unwrap();

    assert_eq!(request.offer, None);
    assert_eq!(request.opening_origin, Some(Origin::Offer));
    assert!(request.extra_env.is_empty(), "{:?}", request.extra_env);
    let dir = tempfile::tempdir().unwrap();
    (request.guidance)(&SessionDir::new(dir.path().to_owned())).unwrap();
    let calls = guidance.calls.lock().unwrap().clone();
    assert_eq!(calls[0].0, None, "the guidance got the dropped offer");
}

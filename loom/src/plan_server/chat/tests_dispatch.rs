//! Tests of chat command dispatch: refusals, start forms and queue return.

use serde_json::{json, Value};

use super::tests::{browser, ok_result, start, wait_for, wait_until, Fixture, Tab};
use crate::plan_server::authoring::Refusal;
use crate::plan_server::wire::chat::{ChatCommand, ChatFrame, CommandResult};
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_session::attachments::{self, AttachmentError, AttachmentInput, AttachmentKind};
use crate::plan_session::bridge::host::LaunchSpec;
use crate::plan_session::input::InputRefusal;
use crate::plan_session::model::{Item, Origin, SessionState};
use crate::planning::project::Project;

const DIALOG: &str = "Opens a terminal dialog";
const LOADING: &str = "Commands are still loading";
const ALONE: &str = "Send a command alone, on one line";

mod commands;
mod draft_commands;
mod drafts;
mod fetches;
mod files;
mod findings;
mod hosted_files;
mod kickoff;
mod owner;
mod recording;
mod regressions;
mod scopes;
mod sessions;
mod set_aside;
mod start;
mod team;
mod wiring;

use recording::record_guidance;

fn fixture(read_only: bool) -> Fixture {
    let f = Fixture::new(read_only);
    let root = f.ctx.root();
    std::fs::create_dir_all(root.join("doc/product/demo")).unwrap();
    std::fs::rename(
        root.join("doc/product/index.md"),
        root.join("doc/product/demo/index.md"),
    )
    .unwrap();
    *f.ctx.project_mut() = Project::load(root).unwrap();
    f
}

fn attachment(path: &str) -> AttachmentInput {
    AttachmentInput::Document(attachments::DocumentAttachmentInput {
        kind: AttachmentKind::Source,
        path: path.into(),
        anchor: Some("demo".into()),
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: "# Demo".into(),
        selected_hash: None,
    })
}

fn send(session: &str, text: &str, attachments: Vec<AttachmentInput>) -> ChatCommand {
    ChatCommand::Send {
        session: Some(session.into()),
        client_id: Some("c1".into()),
        text: text.into(),
        attachments,
    }
}

/// A start with the user's own text and no owner: the message checks before any session exists.
fn typed(text: &str, attachments: Vec<AttachmentInput>) -> ChatCommand {
    ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: None,
        feature: None,
        plan: None,
        text: Some(text.into()),
        attachments,
    }
}

fn refused(error: impl ToString) -> Value {
    json!({"type": "chat", "frame": "result", "client_id": "c1",
        "ok": false, "error": error.to_string()})
}

fn opening(f: &Fixture, s: &LaunchSpec) -> Item {
    f.spool(s, "SessionStart", json!({"source": "startup"}));
    let item = wait_for("the opening user item", || {
        f.bridge
            .chat_snapshot_of(&s.id)
            .unwrap()
            .turns
            .into_iter()
            .flat_map(|turn| turn.items)
            .find(|item| matches!(item, Item::User { .. }))
    });
    wait_until("the opening paste", || {
        !f.host.delivered_to(&s.socket).is_empty()
    });
    item
}

/// The marker follows every frame already sent to this connection, including a stray return.
fn received_frames(f: &Fixture, tab: &Tab) -> Vec<Value> {
    let marker = CommandResult {
        client_id: Some("barrier".into()),
        ok: true,
        error: None,
    };
    f.ctx.hub().send_to_conn(
        tab.conn.id,
        &PlanMessage::Chat(Box::new(ChatFrame::Result(marker))),
    );
    wait_until("the connection barrier", || {
        tab.frames()
            .iter()
            .any(|frame| frame["client_id"] == "barrier")
    });
    tab.frames()
}

#[test]
fn observer_commands_are_refused_while_another_browser_holds_authoring() {
    let f = fixture(false);
    let holder = f.connect(&browser());
    let observer = f.connect(&browser());
    let s = f.start(&holder);
    let error = f.ctx.refusal_message(&Refusal::NotHolder {
        holder: holder.conn.public_id.clone(),
    });
    let commands = [
        send(&s.id, "observer message", Vec::new()),
        ChatCommand::Permission {
            session: Some(s.id.clone()),
            chat: None,
            client_id: Some("c1".into()),
            request_id: "unknown".into(),
            allow: true,
            note: None,
        },
        ChatCommand::Interrupt {
            session: Some(s.id.clone()),
            chat: None,
            client_id: Some("c1".into()),
        },
        ChatCommand::End {
            session: Some(s.id.clone()),
            chat: None,
            client_id: Some("c1".into()),
        },
    ];

    for command in commands {
        assert_eq!(f.command(&observer, command), refused(&error));
    }
    assert!(f.ctx.authoring().is_holder(&holder.conn.browser));
    assert_eq!(f.bridge.chat_session_id(), Some(s.id.clone()));
    assert!(f.bridge.chat_snapshot_of(&s.id).unwrap().queue.is_empty());
    assert!(!received_frames(&f, &holder)
        .iter()
        .any(|frame| { frame["frame"] == "result" && frame["ok"] == false }));
}

#[test]
fn a_slash_command_is_refused_with_the_input_refusal_text() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let result = f.command(&tab, typed("\0  /help", Vec::new()));

    assert_eq!(result, refused(InputRefusal::Command(DIALOG.into())));
    assert!(f.bridge.chat_session_id().is_none());
    // No session exists, so a name only the session could list is still loading.
    let result = f.command(&tab, typed("/simplify", Vec::new()));
    assert_eq!(result, refused(InputRefusal::Command(LOADING.into())));
    let result = f.command(&tab, typed("/compact\nmore", Vec::new()));
    assert_eq!(result, refused(InputRefusal::Command(ALONE.into())));
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn a_slash_command_with_an_attachment_is_refused() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let result = f.command(
        &tab,
        typed("/compact", vec![attachment("doc/product/index.md")]),
    );

    assert_eq!(result, refused(InputRefusal::Command(ALONE.into())));
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn a_message_over_100_kb_is_refused_with_the_input_refusal_text() {
    let f = fixture(false);
    let tab = f.connect(&browser());

    let result = f.command(&tab, typed(&"x".repeat(100_001), Vec::new()));

    assert_eq!(
        result,
        refused(InputRefusal::TooLong {
            bytes: 100_001,
            limit: 100_000,
        })
    );
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn eleven_attachments_are_refused() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let inputs = vec![attachment("doc/product/demo/index.md"); 11];

    let result = f.command(&tab, typed("review", inputs));

    assert_eq!(result, refused(InputRefusal::TooManyAttachments));
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn an_attachment_with_a_parent_path_is_refused() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let path = "doc/product/demo/../demo/index.md";

    let result = f.command(&tab, typed("review", vec![attachment(path)]));

    assert_eq!(result, refused(AttachmentError::Path(path.into())));
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn start_is_refused_in_read_only_mode() {
    let f = fixture(true);
    let tab = f.connect(&browser());

    let result = f.command(&tab, start());

    assert_eq!(result, refused("loom plan is in read-only mode"));
    assert!(f.ctx.authoring().holder().is_none());
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn start_is_refused_while_the_server_is_stopping() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    f.ctx.shutdown().abort_all();

    let result = f.command(&tab, start());

    assert_eq!(result, refused("loom plan is stopping"));
    assert!(f.ctx.authoring().holder().is_none());
    assert!(f.bridge.chat_session_id().is_none());
}

#[test]
fn a_typed_start_takes_authoring_and_opens_with_the_users_own_message() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let guidance = record_guidance(&f);
    assert!(f.ctx.authoring().holder().is_none());

    let s = f.start(&tab);
    let item = opening(&f, &s);

    assert!(f.ctx.authoring().is_holder(&tab.conn.browser));
    assert_eq!(
        *guidance.calls.lock().unwrap(),
        vec![(None, Some("Plan the next step.".into()), None)]
    );
    assert!(matches!(item, Item::User { origin: None, .. }));
}

#[test]
fn start_with_a_current_offer_marks_the_opening_as_offer() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let guidance = record_guidance(&f);
    let offer = {
        let project = f.ctx.project();
        let checklist = &project.feature("demo").unwrap().checklist;
        checklist
            .primary
            .iter()
            .chain(&checklist.secondary)
            .next()
            .expect("the fixture has an offered step")
            .id()
    };
    let in_demo = kickoff::offer(&offer, Some("demo"));
    assert_eq!(
        f.command(&tab, in_demo),
        refused("Use the room's composer.")
    );
    assert!(f.bridge.sessions().is_empty());

    assert_eq!(f.command(&tab, kickoff::offer(&offer, None)), ok_result());
    let id = wait_for("the offered chat", || f.bridge.chat_session_id());
    let item = opening(&f, &f.launched(&id));

    assert_eq!(
        *guidance.calls.lock().unwrap(),
        vec![(Some(offer.clone()), None, None)]
    );
    let session = f.bridge.chat_snapshot_of(&id).unwrap().session.unwrap();
    assert_eq!(session.feature, None);
    assert!(matches!(
        item,
        Item::User {
            origin: Some(Origin::Offer),
            ..
        }
    ));
    assert_eq!(session.offer, Some(offer));
}

#[test]
fn a_typed_start_passes_the_formatted_first_message_and_has_no_origin() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let guidance = record_guidance(&f);
    let expected = "Review\nthis\n\n<loom-attachments>\n\
        [1] source doc/product/demo/index.md#demo\n> # Demo\n</loom-attachments>";
    let cmd = ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: None,
        feature: None,
        plan: None,
        text: Some("\0Review\r\nthis".into()),
        attachments: vec![attachment("doc/product/demo/index.md")],
    };

    assert_eq!(f.command(&tab, cmd), ok_result());
    let id = wait_for("the typed chat", || f.bridge.chat_session_id());
    let s = f.launched(&id);
    let item = opening(&f, &s);

    assert_eq!(
        *guidance.calls.lock().unwrap(),
        vec![(None, Some(expected.into()), None)]
    );
    assert_eq!(f.host.delivered_to(&s.socket), vec![expected.to_owned()]);
    assert!(matches!(item, Item::User { origin: None, text, .. }
        if text == "Review\nthis"));
}

#[test]
fn queue_returned_reaches_only_the_interrupting_connection() {
    let f = fixture(false);
    let holder = browser();
    let tab = f.connect(&holder);
    let second = f.connect(&holder);
    let observer = f.connect(&browser());
    let s = f.idle_chat(&tab);
    f.spool(&s, "UserPromptSubmit", json!({"prompt": "active turn"}));
    f.wait_state(&s, SessionState::Working);
    assert_eq!(
        f.command(&tab, send(&s.id, "first queued", Vec::new())),
        ok_result()
    );
    assert_eq!(
        f.command(&second, send(&s.id, "second queued", Vec::new())),
        ok_result()
    );

    let stop = ChatCommand::Interrupt {
        session: Some(s.id.clone()),
        chat: None,
        client_id: Some("c1".into()),
    };
    assert_eq!(f.command(&second, stop), ok_result());
    let returned = wait_for("the returned queue", || {
        second
            .frames()
            .into_iter()
            .find(|frame| frame["frame"] == "queue_returned")
    });

    assert_eq!(
        returned,
        json!({"type": "chat", "frame": "queue_returned",
        "texts": ["first queued", "second queued"]})
    );
    for other in [&tab, &observer] {
        let frames = received_frames(&f, other);
        assert!(
            !frames
                .iter()
                .any(|frame| frame["frame"] == "queue_returned"),
            "{frames:?}"
        );
    }
    assert!(f.bridge.chat_snapshot_of(&s.id).unwrap().queue.is_empty());
}

#[test]
fn a_send_to_a_live_session_gets_the_input_refusals() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let s = f.idle_chat(&tab);
    let long = "x".repeat(100_001);
    let too_long = InputRefusal::TooLong {
        bytes: 100_001,
        limit: 100_000,
    };
    for (text, refusal) in [(" ", InputRefusal::Empty), (long.as_str(), too_long)] {
        let result = f.command(&tab, send(&s.id, text, Vec::new()));
        assert_eq!(result, refused(refusal));
    }
    assert!(f.bridge.chat_snapshot_of(&s.id).unwrap().queue.is_empty());
    assert_eq!(f.host.delivered_to(&s.socket).len(), 1, "only the opening");
}

#[test]
fn test_post_without_a_chat_store_is_refused_with_its_client_id() {
    let f = Fixture::new(false);
    let tab = f.connect(&browser());
    let post = ChatCommand::Post {
        chat: None,
        feature: "alpha".into(),
        plan: None,
        offer: None,
        client_id: "c1".into(),
        text: "hello".into(),
        attachments: Vec::new(),
        threads: Vec::new(),
        mentions: Vec::new(),
        viewed: None,
    };
    assert_eq!(
        f.command(&tab, post),
        refused("Could not complete the chat request.")
    );
    assert!(f.bridge.sessions().is_empty());
}

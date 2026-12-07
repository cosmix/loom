use super::super::{
    records::*,
    test_host::{seed, until},
    turn_context,
};
use super::{
    harness::{context, project_with_alpha, Fixture, Tab},
    post, room,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_session::model::SessionState;
use serde_json::json;

#[test]
#[serial_test::serial]
fn test_turn_frames_and_askers_follow_their_room_sessions() {
    let f = Fixture::new();
    let ended = observe_turn_ends(&f);
    let (a, b) = (Tab::new(&f.ctx, "ada"), Tab::new(&f.ctx, "bo"));
    for (chat, who, tab) in [("r1", "ada", &a), ("r2", "bo", &b)] {
        room(&f.ctx, "alpha", chat);
        f.role(who, "editor");
        tab.open(&f.ctx, chat);
    }
    let mut sessions = Vec::new();
    for (chat, asker, tab) in [("r1", "ada", &a), ("r2", "bo", &b)] {
        let session = f.working(tab, chat);
        assert_eq!(
            turn_context(&f.ctx, &session),
            Some((chat.into(), Some(PersonId(asker.into()))))
        );
        assert_room_turn_frames([&a, &b], &session, chat);
        let refusal = tab.refused(
            &f.ctx,
            json!({"command":"interrupt","client_id":"implicit"}),
        );
        assert_eq!(refusal, "No feature here.");
        assert!(f
            .bridge
            .sessions()
            .iter()
            .all(|(_, _, s)| *s == SessionState::Working));
        sessions.push(session);
    }
    assert_ne!(sessions[0], sessions[1]);
    for (session, chat, asker) in [(&sessions[1], "r2", "bo"), (&sessions[0], "r1", "ada")] {
        f.event(session, "Stop", json!({}));
        let (key, end_chat, end_asker) = ended
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert!(key.starts_with(&format!("{session}/")));
        assert_eq!(end_chat, chat);
        assert_eq!(end_asker, Some(PersonId(asker.into())));
        until(|| f.store.read(|db| turns(db, chat)).unwrap()[0].outcome == TurnOutcome::Finished);
        let snap = tab_snapshot(&f, chat);
        assert_eq!(snap["turns"][0]["asker"]["id"], asker);
        assert_eq!(snap["turns"][0]["outcome"], "finished");
    }
}

fn assert_room_turn_frames(observers: [&Tab; 2], session: &str, chat: &str) {
    for observer in observers {
        let frame = observer.frame(|f| {
            f["room"] == "turn"
                && f["delta"]["op"] == "session"
                && f["delta"]["session"]["id"] == session
        });
        assert_eq!(frame["chat"], chat);
    }
}

type TurnEnd = (String, String, Option<PersonId>);

fn observe_turn_ends(f: &Fixture) -> std::sync::mpsc::Receiver<TurnEnd> {
    use crate::plan_server::live::{self, docs::LiveEvent};
    live::install(&f.ctx);
    let (send, receive) = std::sync::mpsc::channel();
    f.ctx
        .services()
        .live()
        .unwrap()
        .events
        .subscribe(Box::new(move |event| {
            if let LiveEvent::TurnEnded {
                turn, chat, asker, ..
            } = event
            {
                let _ = send.send((turn.clone(), chat.clone(), asker.clone()));
            }
        }));
    receive
}

fn tab_snapshot(f: &Fixture, room: &str) -> serde_json::Value {
    Tab::new(&f.ctx, "reader").open(&f.ctx, room)
}

pub(super) fn interrupted_session(root: &std::path::Path) -> MessageRow {
    let ctx = context(root, true);
    let store = &ctx.hosted().unwrap().records;
    let head = seed(store, "lost", &PersonId("ada".into())).unwrap();
    store
        .write(|tx| {
            set_chat_state(tx, "room", ChatState::Working)?;
            set_message_state(tx, "room", &head.id, MessageState::Delivered)?;
            insert_turn(
                tx,
                &NewTurn {
                    id: "turn".into(),
                    chat: head.chat.clone(),
                    feature: head.feature.clone(),
                    message: head.id.clone(),
                    asker: head.author.clone(),
                    started_at: head.at.clone(),
                    turn_key: Some("lost/turn".into()),
                    items_json: "[]".into(),
                    outcome: TurnOutcome::Running,
                },
            )?;
            tx.execute(
                "UPDATE chat_messages SET turn='turn' WHERE id=?1",
                [head.id],
            )?;
            insert_message(
                tx,
                &NewMessage {
                    chat: head.chat,
                    feature: head.feature,
                    author: PersonId("bo".into()),
                    client_id: "next".into(),
                    text: "keep me".into(),
                    to_claude: true,
                    state: MessageState::Queued,
                    attachments_json: "[]".into(),
                    mentions_json: "[]".into(),
                    note: None,
                    at: head.at,
                },
            )
        })
        .unwrap()
}

#[test]
#[serial_test::serial]
fn test_startup_recovers_dirty_records_in_a_new_context() {
    let tmp = project_with_alpha();
    let saved = interrupted_session(tmp.path());
    let f = Fixture::install(tmp);
    let room = f.store.read(|db| chat(db, "room")).unwrap().unwrap();
    assert_eq!(
        (room.state, room.session, room.ended_at),
        (ChatState::Idle, None, None)
    );
    let history = f.store.read(|db| turns(db, "room")).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].outcome, TurnOutcome::InterruptedByRestart);
    let pending = f.store.read(|db| queued(db, "room")).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, saved.id);
    assert_eq!(pending[0].state, MessageState::Queued);
    assert_eq!(pending[0].text, "keep me");
    assert!(f.bridge.sessions().is_empty());
    assert!(f.host.0.lock().unwrap().is_empty());
}

#[test]
#[serial_test::serial]
fn test_queue_hands_off_three_authors_in_post_order() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let tabs = ["ada", "bo", "cy"].map(|who| {
        f.role(who, "editor");
        Tab::new(&f.ctx, who)
    });
    let session = f.working(&tabs[0], "room");
    for (tab, text) in tabs.iter().zip(["first", "second", "third"]) {
        tab.send(&f.ctx, post(Some("room"), text, text, true));
        tab.frame(|v| v["room"] == "accepted" && v["client_id"] == text);
    }
    for (index, (text, asker)) in [("first", "ada"), ("second", "bo"), ("third", "cy")]
        .into_iter()
        .enumerate()
    {
        f.event(&session, "Stop", json!({}));
        until(|| f.host.0.lock().unwrap().len() >= index + 2);
        let paste = f.host.0.lock().unwrap()[index + 1].clone();
        assert!(
            paste.contains(&format!("\"text\":\"@claude {text}\"")),
            "{paste}"
        );
        f.event(&session, "UserPromptSubmit", json!({"prompt":paste}));
        until(|| f.store.read(|db| turns(db, "room")).unwrap().len() == index + 2);
        assert_eq!(
            turn_context(&f.ctx, &session).unwrap().1,
            Some(PersonId(asker.into()))
        );
    }
}

/// A turn row names the one addressed message handed off for it, whoever else spoke in the room
/// block and whoever is queued behind it: the web draws the turn under exactly that message.
#[test]
#[serial_test::serial]
fn test_each_turn_row_names_the_message_handed_off_for_it() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let [ada, bo] = ["ada", "bo"].map(|who| {
        f.role(who, "editor");
        Tab::new(&f.ctx, who)
    });
    let session = f.working(&ada, "room");
    bo.send(&f.ctx, post(Some("room"), "chatter", "chatter", false));
    for (tab, text) in [(&ada, "first"), (&bo, "second")] {
        tab.send(&f.ctx, post(Some("room"), text, text, true));
        tab.frame(|v| v["room"] == "accepted" && v["client_id"] == text);
    }
    let message_of = |text: &str| {
        let rows = f.store.read(|db| messages(db, "room")).unwrap();
        let wanted = format!("@claude {text}");
        rows.into_iter().find(|row| row.text == wanted).unwrap()
    };
    for (index, (text, asker)) in [("first", "ada"), ("second", "bo")].into_iter().enumerate() {
        f.event(&session, "Stop", json!({}));
        until(|| f.host.0.lock().unwrap().len() >= index + 2);
        let paste = f.host.0.lock().unwrap()[index + 1].clone();
        assert!(
            paste.contains(&format!("\"text\":\"@claude {text}\"")),
            "{paste}"
        );
        assert_eq!(paste.contains("@claude second"), index == 1, "{paste}");
        f.event(&session, "UserPromptSubmit", json!({"prompt":paste}));
        until(|| f.store.read(|db| turns(db, "room")).unwrap().len() == index + 2);
        let rows = f.store.read(|db| turns(db, "room")).unwrap();
        let row = rows.last().unwrap();
        let message = message_of(text);
        assert_eq!(
            (&row.message, &row.asker.0),
            (&message.id, &asker.to_owned())
        );
        assert_eq!(message.turn.as_deref(), Some(row.id.as_str()));
        let behind = message_of("second");
        assert_eq!(behind.turn.is_some(), index == 1, "{behind:?}");
    }
}

fn pasted_followup(f: &Fixture) -> (String, Tab) {
    room(&f.ctx, "alpha", "room");
    let ada = Tab::new(&f.ctx, "ada");
    f.role("ada", "editor");
    ada.open(&f.ctx, "room");
    let session = f.working(&ada, "room");
    ada.send(&f.ctx, post(Some("room"), "next", "pending", true));
    f.event(&session, "Stop", json!({}));
    until(|| f.host.0.lock().unwrap().len() == 2);
    (session, ada)
}

#[test]
#[serial_test::serial]
fn test_room_delivery_viewer_stops_unconfirmed_paste() {
    let f = Fixture::new();
    let (_session, _ada) = pasted_followup(&f);
    let viewer = Tab::new(&f.ctx, "viewer");
    viewer.open(&f.ctx, "room");
    viewer.send(
        &f.ctx,
        json!({"command":"interrupt","chat":"room","client_id":"stop"}),
    );
    assert_eq!(viewer.frame(|v| v["frame"] == "result")["ok"], true);
    until(|| f.host.interrupts() == 1);
    let rows = f.store.read(|db| messages(db, "room")).unwrap();
    assert_eq!(rows[1].state, MessageState::Returned);
}

#[test]
#[serial_test::serial]
fn test_room_delivery_timeout_returns_message_and_delivers_next_queued_post() {
    let f = Fixture::with_timeout(std::time::Duration::from_secs(1));
    let (_session, ada) = pasted_followup(&f);
    ada.send(&f.ctx, post(Some("room"), "retry", "another", true));
    let returned = ada.frame(|v| v["room"] == "returned");
    assert_eq!(returned["texts"][0]["person"], "ada");
    assert_eq!(returned["texts"][0]["text"], "@claude pending");
    until(|| f.host.0.lock().unwrap().len() == 3);
    assert!(f.host.0.lock().unwrap()[2].contains("\"text\":\"@claude another\""));
}

#[test]
#[serial_test::serial]
fn test_room_delivery_stop_after_timeout() {
    let f = Fixture::with_timeout(std::time::Duration::from_secs(1));
    let (_session, _ada) = pasted_followup(&f);
    until(|| f.store.read(|db| messages(db, "room")).unwrap()[1].state == MessageState::Returned);
    let viewer = Tab::new(&f.ctx, "viewer");
    viewer.open(&f.ctx, "room");
    viewer.send(
        &f.ctx,
        json!({"command":"interrupt","chat":"room","client_id":"stop"}),
    );
    assert_eq!(viewer.frame(|v| v["frame"] == "result")["ok"], true);
}

#[test]
#[serial_test::serial]
fn test_room_delivery_late_submit_matches_returned_message() {
    let f = Fixture::with_timeout(std::time::Duration::from_secs(1));
    let (session, ada) = pasted_followup(&f);
    let late = f.host.0.lock().unwrap()[1].clone();
    until(|| f.store.read(|db| messages(db, "room")).unwrap()[1].state == MessageState::Returned);
    ada.send(
        &f.ctx,
        post(Some("room"), "next-head", "other message", true),
    );
    until(|| f.host.0.lock().unwrap().len() == 3);
    f.event(&session, "UserPromptSubmit", json!({"prompt":late}));
    until(|| f.store.read(|db| turns(db, "room")).unwrap().len() == 2);
    let rows = f.store.read(|db| messages(db, "room")).unwrap();
    assert_eq!(rows[1].state, MessageState::Delivered);
    assert!(rows[1].turn.is_some());
    assert!(rows[2].turn.is_none());
}

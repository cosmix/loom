//! Room commands on a solo planner: the holder acts, a read-only browser is refused the
//! controls (D5's holder-only rule) and may still read, type and close. The hosted twins are in
//! `hosted_room_commands.rs`.

use serde_json::{json, Value};

use super::{
    super::{
        records::{self, ChatState, MessageState, TurnOutcome},
        room::in_room,
        test_host::until,
    },
    harness::{project_with_alpha, Fixture, Tab, HOLDS},
    post,
};

/// Opens a `WebFetch` card for `url` on `session` and returns its request id.
pub(super) fn fetch_card(f: &Fixture, session: &str, url: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let request = json!({"request_id":id, "tool_name":"WebFetch",
        "tool_input":{"url":url, "prompt":"summarize"}});
    f.event(session, "PermissionRequest", request);
    until(|| {
        f.store
            .read(records::open_prompts)
            .unwrap()
            .iter()
            .any(|r| r.id == id)
    });
    id
}

/// Whether the session's view carries the standing fetch grant.
pub(super) fn fetch_granted(f: &Fixture, session: &str) -> bool {
    let live = f.bridge.chat_snapshot_of(session);
    live.and_then(|live| live.session)
        .is_some_and(|view| view.fetch_grant)
}

/// A command without a `client_id` is answered only when it fails; this is the check that it
/// was not. The commands run to completion before `send` returns, so nothing is still due.
pub(super) fn no_refusal(tab: &Tab) -> bool {
    tab.queued().iter().all(|frame| frame["frame"] != "result")
}

fn command(name: &str, chat: &str, request: &str) -> Value {
    json!({"command":name,"chat":chat,"request_id":request,"client_id":name})
}

fn listed_hosts(f: &Fixture) -> Vec<String> {
    crate::plan_server::web_fetch::settings(&f.ctx)
        .current()
        .domains
}

fn prompt_is_open(f: &Fixture, request: &str) -> bool {
    let open = f.store.read(records::open_prompts).unwrap();
    open.iter().any(|row| row.id == request)
}

#[test]
#[serial_test::serial]
fn a_solo_holder_lists_a_fetch_host_and_a_reader_is_refused() {
    // The room worker has no test redirect of the user config, so the host list is saved in the
    // project's own scope.
    let tmp = project_with_alpha();
    std::fs::create_dir_all(tmp.path().join(".loom/work")).unwrap();
    std::fs::write(tmp.path().join(".loom/work/config.toml"), "").unwrap();
    let f = Fixture::solo_in(tmp);
    let holder = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&holder, "c1", "look it up");
    let reader = Tab::solo(&f.ctx);
    reader.open(&f.ctx, &id);
    let request = fetch_card(&f, &session, "https://docs.rs/serde");

    let refusal = reader.refused(&f.ctx, command("allow_fetch_host", &id, &request));
    assert!(refusal.starts_with(HOLDS), "{refusal}");
    assert!(prompt_is_open(&f, &request), "a refused command answered");
    assert!(listed_hosts(&f).is_empty());

    holder.send(&f.ctx, command("allow_fetch_host", &id, &request));
    let reply = holder.result("allow_fetch_host");
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(listed_hosts(&f), ["docs.rs"]);
    until(|| !prompt_is_open(&f, &request));
}

#[test]
#[serial_test::serial]
fn a_solo_holder_takes_the_fetch_grant_back_and_a_reader_cannot() {
    let f = Fixture::solo();
    let holder = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&holder, "c1", "look it up");
    let reader = Tab::solo(&f.ctx);
    reader.open(&f.ctx, &id);
    let request = fetch_card(&f, &session, "https://docs.rs/serde");
    holder.send(&f.ctx, command("allow_session_fetches", &id, &request));
    assert_eq!(holder.result("allow_session_fetches")["ok"], true);
    until(|| fetch_granted(&f, &session));

    let ask = json!({"command":"ask_fetches_again","chat":id,"client_id":"again"});
    let refusal = reader.refused(&f.ctx, ask.clone());
    assert!(refusal.starts_with(HOLDS), "{refusal}");
    assert!(fetch_granted(&f, &session), "a refused command revoked");

    holder.send(&f.ctx, ask);
    assert_eq!(holder.result("again")["ok"], true);
    until(|| !fetch_granted(&f, &session));
}

#[test]
#[serial_test::serial]
fn a_solo_holder_reclaims_a_queued_message_and_a_reader_cannot() {
    let f = Fixture::solo();
    let holder = Tab::solo(&f.ctx);
    let (id, _session) = f.started_chat(&holder, "c1", "first job");
    holder.accepted(&f.ctx, post(Some(&id), "c2", "take me back", false));
    let queued = f.messages(&id)[1].clone();
    assert_eq!(queued.state, MessageState::Queued);
    let reader = Tab::solo(&f.ctx);
    reader.open(&f.ctx, &id);

    let reclaim = json!({"command":"reclaim","chat":id,"message":queued.id});
    let refusal = reader.refused(&f.ctx, reclaim.clone());
    assert!(refusal.starts_with(HOLDS), "{refusal}");
    assert_eq!(f.messages(&id)[1].state, MessageState::Queued);

    holder.send(&f.ctx, reclaim);
    assert!(no_refusal(&holder));
    assert_ne!(f.messages(&id)[1].state, MessageState::Queued);
}

#[test]
#[serial_test::serial]
fn any_solo_browser_may_type_and_close_a_room() {
    let f = Fixture::solo();
    let holder = Tab::solo(&f.ctx);
    let (id, _session) = f.started_chat(&holder, "c1", "hello");
    let reader = Tab::solo(&f.ctx);
    reader.open(&f.ctx, &id);
    assert!(in_room(&f.ctx, reader.conn.id, &id));

    reader.send(&f.ctx, json!({"command":"typing","chat":id}));
    assert!(no_refusal(&reader));
    reader.send(&f.ctx, json!({"command":"close","chat":id}));
    assert!(no_refusal(&reader));
    assert!(!in_room(&f.ctx, reader.conn.id, &id));
}

/// Operator step 3: ending a chat with the `end` command keeps it listed as ended, openable and
/// closed to posts.
#[test]
#[serial_test::serial]
fn an_ended_solo_chat_stays_listed_and_refuses_a_post() {
    let f = Fixture::solo();
    let holder = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&holder, "c1", "hello");
    f.event(&session, "Stop", json!({}));
    until(|| f.turns(&id)[0].outcome == TurnOutcome::Finished);
    let pastes = f.host.0.lock().unwrap().len();

    holder.send(&f.ctx, json!({"command":"end","chat":id,"client_id":"e"}));
    assert_eq!(holder.result("e")["ok"], true);
    until(|| f.host.0.lock().unwrap().len() > pastes);
    let closing = f.host.0.lock().unwrap().last().unwrap().clone();
    f.event(&session, "UserPromptSubmit", json!({"prompt":closing}));
    f.event(&session, "Stop", json!({}));
    until(|| f.chat(&id).state == ChatState::Ended);

    let reader = Tab::solo(&f.ctx);
    reader.send(&f.ctx, json!({"command":"list","feature":"alpha"}));
    let list = reader.frame(|v| v["room"] == "list");
    let row = list["chats"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id.as_str());
    assert_eq!(
        row.map(|row| &row["state"]),
        Some(&json!("ended")),
        "{list}"
    );
    let snapshot = reader.open(&f.ctx, &id);
    assert_eq!(snapshot["messages"][0]["text"], "hello");
    assert_eq!(snapshot["turns"][0]["outcome"], "finished");

    let refusal = holder.refused(&f.ctx, post(Some(&id), "late", "one more", false));
    assert_eq!(refusal, "This chat has ended");
    assert_eq!(f.messages(&id).len(), 1, "a refused post stores nothing");
}

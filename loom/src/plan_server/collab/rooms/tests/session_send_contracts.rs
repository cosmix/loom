//! Contract: a hosted session that is no room takes a Send that names it, from its starter only.

use serde_json::{json, Value};

use super::super::test_host::until;
use super::harness::{Fixture, Tab};

fn send(session: &str, client: &str, text: &str) -> Value {
    json!({"command":"send", "session":session, "client_id":client, "text":text,
        "attachments":[]})
}

fn snapshot_holds(f: &Fixture, session: &str, text: &str) -> bool {
    let snapshot = f.bridge.chat_snapshot_of(session);
    let json = serde_json::to_string(&snapshot).unwrap();
    json.contains(&format!("\"{text}\""))
}

#[test]
#[serial_test::serial]
fn a_hosted_session_takes_a_send_that_names_it() {
    let f = Fixture::new();
    let ada = Tab::new(&f.ctx, "ada");
    ada.send(
        &f.ctx,
        json!({"command":"start","offer":"kickoff-small","client_id":"kick",
        "text":"private kickoff","attachments":[]}),
    );
    let reply = ada.frame(|v| v["frame"] == "result" && v["client_id"] == "kick");
    assert_eq!(reply["ok"], true, "{reply}");
    let sessions = f.bridge.sessions();
    assert_eq!(sessions.len(), 1, "one session that is no room");
    let session = sessions[0].0.clone();

    ada.send(&f.ctx, send(&session, "m1", "more"));
    let reply = ada.frame(|v| v["frame"] == "result" && v["client_id"] == "m1");
    assert_eq!(reply["ok"], true, "the starter's send is taken: {reply}");
    until(|| snapshot_holds(&f, &session, "more"));

    let bo = Tab::new(&f.ctx, "bo");
    bo.send(&f.ctx, send(&session, "m2", "intruder"));
    let reply = bo.frame(|v| v["frame"] == "result" && v["client_id"] == "m2");
    assert_eq!(
        reply["ok"], false,
        "another person's send is refused: {reply}"
    );
    assert!(
        !snapshot_holds(&f, &session, "intruder"),
        "a refused send reaches no session"
    );
}

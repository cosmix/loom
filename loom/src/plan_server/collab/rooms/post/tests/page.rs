use serde_json::json;

use super::files::seed_room;
use super::hello;
use crate::plan_server::collab::rooms::test_upload::person;
use crate::plan_server::collab::rooms::{post::*, test_host};
use crate::plan_server::ids::BrowserId;

#[test]
#[serial_test::serial]
fn test_the_viewed_page_is_kept_apart_and_only_on_a_message_to_claude() {
    let (_tmp, ctx, bridge, _) = test_host::fixture().unwrap();
    let ada = person("ada");
    let store = seed_room(&ctx, &ada);
    let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
    for (client, text) in [
        ("a", "@claude read this"),
        ("b", "@bo read this"),
        ("c", "/compact"),
    ] {
        let (mut message, _) = hello();
        message.chat = Some("chat".into());
        message.client_id = client.into();
        message.text = text.into();
        message.viewed = serde_json::from_value(json!({
            "kind": "source",
            "path": "doc/product/alpha/index.md",
            "quote": "Alpha",
            "rests_on": []
        }))
        .unwrap();
        post(&ctx, &conn, &ada, message).unwrap();
    }
    let rows = store.read(|db| records::messages(db, "chat")).unwrap();
    let pages: Vec<_> = rows.iter().map(|row| row.viewed_json.is_some()).collect();
    assert_eq!(pages, [true, false, false]);
    assert!(rows[0].viewed_json.as_deref().unwrap().contains("Alpha"));
    assert!(rows.iter().all(|row| row.attachments_json == "[]"));
    bridge.abort();
}

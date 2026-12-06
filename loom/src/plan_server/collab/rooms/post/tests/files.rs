use std::sync::Arc;

use serde_json::json;

use super::{hello, opening};
use crate::plan_server::collab::rooms::{post::*, refusal, test_host};
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_session::attachments::{AttachmentError, FileMeta};
use crate::web_server::http::parse_head;

fn person(id: &str) -> Person {
    Person {
        id: PersonId(id.into()),
        display_name: id.into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    }
}

fn seed_room(ctx: &PlanContext, author: &Person) -> Arc<Records> {
    let store = Records::of(ctx).unwrap();
    let (post, _) = hello();
    let (start, _) = opening(&post, &PersonView::from(author));
    store
        .write(|tx| {
            for id in [author.id.0.as_str(), "bo"] {
                tx.execute(
                    "INSERT INTO role_grants VALUES ('alpha', ?1, 'editor', 'admin', 'now')",
                    [id],
                )?;
            }
            records::insert_chat(tx, &start)
        })
        .unwrap();
    store
}

fn upload(ctx: &Arc<PlanContext>, uploader: Person) -> FileMeta {
    let route = uploads::routes().remove(0);
    let head = parse_head(
        b"POST /api/attachments HTTP/1.1\r\nHost: localhost\r\n\
          Content-Type: text/plain\r\nContent-Length: 5\r\n\r\n",
    )
    .unwrap()
    .unwrap();
    let response = (route.handler)(&ApiRequest {
        person: Some(Arc::new(uploader)),
        sign_out_url: None,
        ctx,
        head: &head,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        query: QueryParams::parse(Some("name=notes.txt")).unwrap(),
        body: b"notes".to_vec(),
    });
    assert_eq!(response.status, 200);
    serde_json::from_slice(&response.body).unwrap()
}

fn file(id: &str) -> AttachmentInput {
    serde_json::from_value(json!({"kind":"file", "id":id, "name":"untrusted.txt"})).unwrap()
}

#[test]
#[serial_test::serial]
fn test_room_post_formats_an_owned_file_and_a_document_together() {
    let (_tmp, ctx, bridge, _) = test_host::fixture().unwrap();
    let ada = person("ada");
    let store = seed_room(&ctx, &ada);
    let uploaded = upload(&ctx, ada.clone());
    let (mut message, _) = hello();
    message.chat = Some("chat".into());
    message.attachments = vec![
        file(&uploaded.id),
        serde_json::from_value(json!({
            "kind": "source",
            "path": "doc/product/alpha/index.md",
            "quote": "Alpha",
            "rests_on": []
        }))
        .unwrap(),
    ];
    let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
    assert_eq!(
        post(&ctx, &conn, &ada, message).unwrap().as_deref(),
        Some("chat")
    );
    let rows = store.read(|db| records::messages(db, "chat")).unwrap();
    let attachments: Vec<Attachment> = serde_json::from_str(&rows[0].attachments_json).unwrap();
    let delivered = format_message(&rows[0].text, &attachments);
    assert!(delivered.contains("\"notes.txt\"\n[2] source doc/product/alpha/index.md"));
    assert!(delivered.contains("> Alpha"));
    assert!(!delivered.contains("untrusted.txt"));
    bridge.abort();
}

#[test]
#[serial_test::serial]
fn test_foreign_file_has_the_unknown_file_refusal_and_never_queues() {
    let (_tmp, ctx, bridge, _) = test_host::fixture().unwrap();
    let ada = person("ada");
    let store = seed_room(&ctx, &ada);
    let uploaded = upload(&ctx, person("bo"));
    let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
    let refusal = |id: &str| {
        let (mut message, _) = hello();
        message.chat = Some("chat".into());
        message.attachments = vec![file(id)];
        let error = post(&ctx, &conn, &ada, message).unwrap_err();
        assert_eq!(
            error.downcast_ref::<AttachmentError>(),
            Some(&AttachmentError::UnknownFile(id.into()))
        );
        refusal::client_text(&error).replace(id, "<id>")
    };
    assert_eq!(refusal(&uploaded.id), refusal("0123456789abcdef"));
    assert!(store
        .read(|db| records::messages(db, "chat"))
        .unwrap()
        .is_empty());
    bridge.abort();
}

#[test]
#[serial_test::serial]
fn test_thread_ref_on_a_file_attachment_is_refused_and_never_queues() {
    let (_tmp, ctx, bridge, _) = test_host::fixture().unwrap();
    let ada = person("ada");
    let store = seed_room(&ctx, &ada);
    let uploaded = upload(&ctx, ada.clone());
    let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
    // A file's quote is never delivered, so threads appended to it would never reach Claude.
    let (mut message, _) = hello();
    message.chat = Some("chat".into());
    message.attachments = vec![file(&uploaded.id)];
    message.threads = vec![ThreadRef {
        attachment: 0,
        thread: "t1".into(),
    }];
    let error = post(&ctx, &conn, &ada, message).unwrap_err();
    assert!(matches!(
        error.downcast_ref::<thread_lines::PostRefusal>(),
        Some(thread_lines::PostRefusal::InvalidAttachment)
    ));
    assert!(store
        .read(|db| records::messages(db, "chat"))
        .unwrap()
        .is_empty());
    bridge.abort();
}

use yrs::updates::decoder::Decode;
use yrs::{GetString, Transact, Update};

fn text_from_yjs_update(bytes: &[u8]) -> String {
    let doc = super::new_doc("");
    let update = Update::decode_v1(bytes).expect("decode Yjs v1 update");
    doc.transact_mut()
        .apply_update(update)
        .expect("apply Yjs update");

    let text = doc.get_or_insert_text("text");
    let txn = doc.transact();
    text.get_string(&txn)
}

#[test]
fn test_apply_yjs_update_emoji_insert() {
    let text = text_from_yjs_update(include_bytes!("fixtures/emoji_insert.bin"));
    assert_eq!(text, "a😀Xb");
}

#[test]
fn test_apply_yjs_update_two_clients() {
    let text = text_from_yjs_update(include_bytes!("fixtures/two_clients.bin"));
    assert_eq!(text, "big world");
}

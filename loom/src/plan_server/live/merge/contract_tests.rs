//! Contracts for `live::merge`: a disk merge through a yrs snapshot fork keeps concurrent typing
//! and untouched positions, and documents index text in UTF-16 code units like yjs.

use super::{merge_disk, new_doc, Base};
use yrs::updates::decoder::Decode;
use yrs::{
    Assoc, ClientID, Doc, GetString, IndexedSequence, OffsetKind, Options, ReadTxn, Text, Transact,
    Update,
};

fn apply(doc: &Doc, update: &[u8]) {
    let update = Update::decode_v1(update).expect("decode update");
    doc.transact_mut()
        .apply_update(update)
        .expect("apply update");
}

fn text_of(doc: &Doc) -> String {
    let text = doc.get_or_insert_text("text");
    let txn = doc.transact();
    text.get_string(&txn)
}

/// A second client (yjs-style UTF-16 offsets) holding `doc`'s state, inserts `chunk` at `index`
/// and sends its update to `doc`.
fn peer_insert(doc: &Doc, client: u64, index: u32, chunk: &str) {
    let peer = Doc::with_options(Options {
        client_id: ClientID::new(client),
        offset_kind: OffsetKind::Utf16,
        ..Default::default()
    });
    let full = doc
        .transact()
        .encode_state_as_update_v1(&Default::default());
    apply(&peer, &full);
    let sv = doc.transact().state_vector();
    let text = peer.get_or_insert_text("text");
    {
        let mut txn = peer.transact_mut();
        text.insert(&mut txn, index, chunk);
    }
    let diff = peer.transact().encode_diff_v1(&sv);
    apply(doc, &diff);
}

#[test]
fn disk_merge_keeps_typing_inside_rewritten_passage() {
    let original = "Alpha one.\n\nBeta two three.\n";
    let doc = new_doc(original);
    let base = Base::capture(&doc);
    let after_two = (original.find("Beta two").expect("present") + "Beta two".len()) as u32;
    peer_insert(&doc, 7, after_two, "XYZ");
    assert_eq!(text_of(&doc), "Alpha one.\n\nBeta twoXYZ three.\n");

    let disk = "Alpha one.\n\nBeta rewritten entirely.\n";
    let merged = merge_disk(&doc, &base, disk, 9).expect("merge_disk");
    apply(&doc, &merged.update);

    let text = text_of(&doc);
    assert!(text.contains("XYZ"), "concurrent typing lost: {text:?}");
    assert!(
        text.contains("rewritten entirely"),
        "disk edit lost: {text:?}"
    );
    assert!(
        text.starts_with("Alpha one.\n\n"),
        "untouched text changed: {text:?}"
    );
    assert_eq!(text.matches("Alpha one.").count(), 1, "{text:?}");
    assert!(
        !merged.collisions.is_empty(),
        "the rewrite collides with XYZ"
    );
}

#[test]
fn disk_merge_leaves_untouched_text_alone() {
    let original = "First paragraph has words.\n\nSecond paragraph stays.\n\nThe third one ends.\n";
    let doc = new_doc(original);
    let text = doc.get_or_insert_text("text");
    let third = original.find("third").expect("present") as u32;
    let sticky = text
        .sticky_index(&doc.transact(), third, Assoc::After)
        .expect("sticky index");
    let base = Base::capture(&doc);

    let disk = "First paragraph has letters.\n\nSecond paragraph stays.\n\nThe third one ends.\n";
    let merged = merge_disk(&doc, &base, disk, 9).expect("merge_disk");
    apply(&doc, &merged.update);

    let now = text_of(&doc);
    assert_eq!(now, disk);
    let offset = sticky
        .get_offset(&doc.transact())
        .expect("sticky index resolves");
    assert_eq!(offset.index as usize, now.find("third").expect("present"));
    assert!(merged.collisions.is_empty(), "{:?}", merged.collisions);
}

#[test]
fn new_doc_indexes_in_utf16() {
    let doc = new_doc("a😀b");
    let text = doc.get_or_insert_text("text");
    {
        let mut txn = doc.transact_mut();
        // 3 is the JavaScript string index after the emoji (a = 1 unit, 😀 = 2 units).
        text.insert(&mut txn, 3, "X");
    }
    assert_eq!(text_of(&doc), "a😀Xb");
}

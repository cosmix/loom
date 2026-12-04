use super::{merge_disk, new_doc, Base};
use yrs::updates::decoder::Decode;
use yrs::{
    Assoc, ClientID, Doc, GetString, IndexedSequence, OffsetKind, Options, ReadTxn, Text, Transact,
    Update,
};

pub(super) fn peer(client: u64) -> Doc {
    Doc::with_options(Options {
        client_id: ClientID::new(client),
        offset_kind: OffsetKind::Utf16,
        skip_gc: true,
        ..Default::default()
    })
}

pub(super) fn full_state(doc: &Doc) -> Vec<u8> {
    doc.transact()
        .encode_state_as_update_v1(&Default::default())
}

pub(super) fn apply(doc: &Doc, bytes: &[u8]) {
    let update = Update::decode_v1(bytes).unwrap();
    doc.transact_mut().apply_update(update).unwrap();
}

pub(super) fn contents(doc: &Doc) -> String {
    let root = doc.get_or_insert_text("text");
    root.get_string(&doc.transact())
}

pub(super) fn insert(doc: &Doc, offset: u32, chunk: &str) -> Vec<u8> {
    let root = doc.get_or_insert_text("text");
    let mut txn = doc.transact_mut();
    root.insert(&mut txn, offset, chunk);
    txn.encode_update_v1()
}

#[test]
fn test_build_doc_from_lf_text() {
    for input in ["", "one\n\ntwo\n", "λιμάνι 😀"] {
        let doc = new_doc(input);
        assert!(doc.skip_gc());
        let txn = doc.transact();
        let root = txn.get_text("text").unwrap();
        assert_eq!(root.get_string(&txn), input);
        assert_eq!(root.len(&txn) as usize, input.encode_utf16().count());
    }
}

#[test]
fn test_capture_after_live_deletion() {
    let doc = new_doc("obsolete\nbody\n");
    let root = doc.get_or_insert_text("text");
    root.remove_range(&mut doc.transact_mut(), 0, 9);
    let base = Base::capture(&doc);
    insert(&doc, 5, "tail\n");
    let merged = merge_disk(&doc, &base, "new\nbody\n", 11).unwrap();
    assert_eq!(contents(&doc), "new\nbody\ntail\n");
    assert!(merged.collisions.is_empty());
}

#[test]
fn test_merge_with_client_clock_gap() {
    for prefix in ["", "P"] {
        let live = peer(1);
        let author = peer(2);
        apply(&author, &insert(&live, 0, "abcd"));
        if !prefix.is_empty() {
            apply(&live, &insert(&author, 4, prefix));
        }

        let missing = insert(&author, 0, "M");
        // G sits between b and c, so neither origin depends on M.
        apply(&live, &insert(&author, 3, "G"));
        assert_eq!(contents(&live), format!("abGcd{prefix}"));
        let clock = live.transact().state_vector().get(&author.client_id());
        assert_eq!(clock as usize, prefix.len());

        let disk = format!("abG!cd{prefix}");
        let before = contents(&live);
        let state = full_state(&live);
        // A merge across the gap may refuse, leaving the live document as it
        // was, or succeed only if every visible character survives and the
        // branch still converges once M arrives.
        match merge_disk(&live, &Base::capture(&live), &disk, 3) {
            Err(error) => {
                assert!(
                    format!("{error:#}").contains("out of causal order"),
                    "{error:#}"
                );
                assert_eq!(contents(&live), before);
                assert_eq!(full_state(&live), state);
            }
            Ok(merged) => {
                assert_eq!(contents(&live), disk);
                apply(&author, &merged.update);
                apply(&live, &missing);
                assert_eq!(contents(&live), format!("M{disk}"));
                assert_eq!(contents(&live), contents(&author));
            }
        }
    }
}

// "d" arrives before its right origin "a"; "c" stays pending behind the
// missing "b". yrs 0.28.2 re-encodes this document without "d", so a fork
// built from it would delete "d" in the merged text. The merge must refuse.
#[test]
fn test_merge_refuses_base_it_cannot_rebuild() {
    let live = new_doc("s\n");
    let author = peer(2);
    apply(&author, &full_state(&live));
    let a = insert(&author, 0, "a");
    insert(&author, 1, "b");
    let c = insert(&author, 2, "c");
    let d = insert(&author, 0, "d");
    for update in [&d, &a, &c] {
        apply(&live, update);
    }
    assert_eq!(contents(&live), "das\n");

    let state = full_state(&live);
    let Err(error) = merge_disk(&live, &Base::capture(&live), "das\n!\n", 5) else {
        panic!("merge dropped text: {:?}", contents(&live));
    };
    assert!(
        format!("{error:#}").contains("out of causal order"),
        "{error:#}"
    );
    assert_eq!(full_state(&live), state);
}

#[test]
fn test_merge_rejects_non_text_content() {
    let doc = new_doc("hello world\n");
    let root = doc.get_or_insert_text("text");
    root.insert_embed(&mut doc.transact_mut(), 0, yrs::Any::from(1.0));
    let state = full_state(&doc);
    let Err(error) = merge_disk(&doc, &Base::capture(&doc), "hello there\n", 11) else {
        panic!("merged a base containing an embed");
    };
    assert!(error.to_string().contains("non-text content"), "{error:#}");
    assert_eq!(full_state(&doc), state);
}

#[test]
fn test_merge_rejects_reused_client() {
    let doc = new_doc("one two\n");
    let base = Base::capture(&doc);
    merge_disk(&doc, &base, "one two three\n", 42).unwrap();
    let state = full_state(&doc);
    assert!(merge_disk(&doc, &base, "zero one two\n", 42).is_err());
    assert_eq!(full_state(&doc), state);
}

#[test]
fn test_merge_rejects_unrelated_base() {
    let base = Base::capture(&new_doc("abc\n"));
    let doc = new_doc("abc\n");
    let state = full_state(&doc);
    assert!(merge_disk(&doc, &base, "abcd\n", 42).is_err());
    assert_eq!(full_state(&doc), state);
    assert!(!doc.transact().has_missing_updates());
}

#[test]
fn test_merge_without_concurrent_edits() {
    let doc = new_doc("α😀 old\nquiet\n東京 end\n");
    let replica = peer(8);
    apply(&replica, &full_state(&doc));
    let disk = "α😀 🏔\nquiet\n東京 fin\n";
    let merged = merge_disk(&doc, &Base::capture(&doc), disk, 12).unwrap();
    assert_eq!(contents(&doc), disk);
    assert!(merged.collisions.is_empty());
    apply(&replica, &merged.update);
    assert_eq!(contents(&replica), disk);
    let state = full_state(&doc);
    apply(&doc, &merged.update);
    assert_eq!(full_state(&doc), state);
}

#[test]
fn test_merge_with_insert_before_or_after_hunk() {
    for (offset, expected) in [(0, "+top\nnew\nend"), (11, "top\nnew\nend+")] {
        let doc = new_doc("top\nold\nend");
        let base = Base::capture(&doc);
        insert(&doc, offset, "+");
        let merged = merge_disk(&doc, &base, "top\nnew\nend", 13).unwrap();
        assert!(merged.collisions.is_empty());
        assert_eq!(contents(&doc), expected);
    }
}

#[test]
fn test_merge_with_insert_inside_replacement() {
    let doc = new_doc("λ\nabcdef\nend");
    let base = Base::capture(&doc);
    insert(&doc, 5, "😀");
    let merged = merge_disk(&doc, &base, "λ\nXYZ\nend", 14).unwrap();
    let text = contents(&doc);
    let passage = text
        .strip_prefix("λ\n")
        .unwrap()
        .strip_suffix("\nend")
        .unwrap();
    assert!(matches!(passage, "😀XYZ" | "XYZ😀"), "{text:?}");
    let start = "λ\n".len();
    assert_eq!(merged.collisions.len(), 1);
    assert_eq!(merged.collisions[0], start..start + passage.len());
}

#[test]
fn test_merge_with_deleted_paragraph() {
    let doc = new_doc("first\n\nobsolete\n\nlast\n");
    let base = Base::capture(&doc);
    insert(&doc, 10, "TYPED");
    let disk = "first\n\nlast\n";
    let merged = merge_disk(&doc, &base, disk, 15).unwrap();
    let text = contents(&doc);
    assert!(merged
        .collisions
        .iter()
        .any(|r| text[r.clone()].contains("TYPED")));
    assert_eq!(text.replacen("TYPED", "", 1), disk);
}

#[test]
fn test_merge_reports_rewrite_collision_after_prior_disk_change() {
    let original = "heading\n\nred blue green\n\nlast\n";
    let doc = peer(1);
    insert(&doc, 0, original);
    let base = Base::capture(&doc);
    let typist = peer(2);
    apply(&typist, &full_state(&doc));
    let offset = original.find("blue").unwrap() + "blue".len();
    apply(&doc, &insert(&typist, offset as u32, " TYPED"));

    let first = merge_disk(&doc, &base, "heading\n\nred blue green\n\nfooter\n", 21).unwrap();
    assert!(first.collisions.is_empty());
    let before = contents(&doc);
    let second = merge_disk(
        &doc,
        &first.disk_base,
        "heading\n\ncyan magenta yellow\n\nfooter\n",
        22,
    )
    .unwrap();
    let text = contents(&doc);
    assert_eq!(second.collisions.len(), 1);
    let collision = &second.collisions[0];
    assert!(text[collision.clone()].contains("TYPED"), "{text:?}");
    assert_eq!(second.live_edits[0].len(), 1);
    assert!(before[second.live_edits[0][0].clone()].contains("TYPED"));
    assert_eq!(text.matches("footer").count(), 1, "{text:?}");
}

#[test]
fn test_merge_whole_file_replacement_preserves_unchanged_run() {
    let doc = new_doc("OLD\nkeep this line\nEND\n");
    let root = doc.get_or_insert_text("text");
    let anchor = root.sticky_index(&doc.transact(), 9, Assoc::After).unwrap();
    let disk = "updated header\nkeep this line\nupdated footer\n";
    merge_disk(&doc, &Base::capture(&doc), disk, 16).unwrap();
    assert_eq!(contents(&doc), disk);
    let offset = anchor.get_offset(&doc.transact()).unwrap();
    assert_eq!(offset.index as usize, disk.find("this").unwrap());
}

#[test]
fn test_merge_twice_from_one_base_with_fresh_clients() {
    let doc = new_doc("body\n");
    let base = Base::capture(&doc);
    let replica = peer(9);
    apply(&replica, &full_state(&doc));
    let first = merge_disk(&doc, &base, "head\nbody\n", 17).unwrap();
    let second = merge_disk(&doc, &base, "body\ntail\n", 18).unwrap();
    apply(&replica, &second.update);
    apply(&replica, &first.update);
    assert_eq!(contents(&doc), "head\nbody\ntail\n");
    assert_eq!(contents(&replica), contents(&doc));
}

#[test]
fn test_merge_normalizes_disk_line_endings() {
    for disk in ["a\r\nb\r\n", "a\rb\r"] {
        let doc = new_doc("a\n");
        merge_disk(&doc, &Base::capture(&doc), disk, 19).unwrap();
        assert_eq!(contents(&doc), "a\nb\n");
    }
}

// The live document squashes the typist's two runs into one block that keeps
// its right origin. A base cut inside that block must still decode.
#[test]
fn test_merge_after_typing_continues_past_base() {
    let live = new_doc("abcd\n");
    let typist = peer(4);
    apply(&typist, &full_state(&live));
    apply(&live, &insert(&typist, 2, "XY"));
    let base = Base::capture(&live);
    apply(&live, &insert(&typist, 4, "Z"));
    assert_eq!(contents(&live), "abXYZcd\n");

    let merged = merge_disk(&live, &base, "abXYcd\nend\n", 20).unwrap();
    assert_eq!(contents(&live), "abXYZcd\nend\n");
    apply(&typist, &merged.update);
    assert_eq!(contents(&typist), contents(&live));
}

// A replica whose clock stops inside a squashed block catches up from a diff,
// and the full state rebuilds the same text in a fresh document.
#[test]
fn test_diff_from_inside_squashed_block() {
    let live = new_doc("abcd\n");
    let typist = peer(5);
    let replica = peer(6);
    apply(&typist, &full_state(&live));
    apply(&replica, &full_state(&live));
    let first = insert(&typist, 2, "XY");
    apply(&live, &first);
    apply(&replica, &first);
    apply(&live, &insert(&typist, 4, "Z"));

    let clock = replica.transact().state_vector();
    apply(&replica, &live.transact().encode_diff_v1(&clock));
    assert_eq!(contents(&replica), "abXYZcd\n");
    let fresh = peer(7);
    apply(&fresh, &full_state(&live));
    assert_eq!(contents(&fresh), "abXYZcd\n");
}

#[test]
fn test_merge_rejects_client_at_53_bit_limit() {
    let doc = new_doc("base");
    let state = full_state(&doc);
    assert!(merge_disk(&doc, &Base::capture(&doc), "changed", 1 << 53).is_err());
    assert_eq!(full_state(&doc), state);
}

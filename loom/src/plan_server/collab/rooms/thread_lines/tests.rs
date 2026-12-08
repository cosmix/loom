use std::path::Path;

use anyhow::Result;
use rusqlite::{params, Transaction};
use tempfile::TempDir;

use super::{append_authorized, PostRefusal};
use crate::plan_server::collab::comments::records::{
    delete_comment, insert_comment, insert_thread, CommentRow, Placement, ThreadKind, ThreadRow,
    ThreadState,
};
use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{schema::all_parts, Records};
use crate::plan_server::wire::chat::ThreadRef;
use crate::plan_session::attachments::{Attachment, AttachmentKind, MAX_QUOTE_BYTES, QUOTE_CHARS};

const FEATURE: &str = "alpha";
const PATH: &str = "doc/product/alpha/section_01.md";
const AT: &str = "2026-12-05T10:00:00Z";

fn ada() -> PersonId {
    PersonId("ada".into())
}

fn passage() -> Attachment {
    Attachment {
        kind: AttachmentKind::Source,
        path: PATH.into(),
        anchor: None,
        lines: Some((3, 4)),
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: "Passage".into(),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: None,
    }
}

fn reference(thread: &str) -> ThreadRef {
    ThreadRef {
        attachment: 0,
        thread: thread.into(),
    }
}

fn fixture(name: &str) -> Result<(TempDir, Records)> {
    let dir = tempfile::tempdir()?;
    let records = Records::open(dir.path(), &all_parts())?;
    records.write(|tx| {
        tx.execute(
            "INSERT INTO people (id, display_name, groups_json, first_seen, last_seen)
             VALUES ('ada', ?1, '[\"writers\"]', ?2, ?2)",
            params![name, AT],
        )?;
        tx.execute(
            "INSERT INTO group_grants (feature, group_name, role, granted_by, granted_at)
             VALUES (?1, 'writers', 'editor', 'system', ?2)",
            params![FEATURE, AT],
        )?;
        Ok::<_, anyhow::Error>(())
    })?;
    Ok((dir, records))
}

fn thread(tx: &Transaction<'_>, id: &str) -> Result<()> {
    insert_thread(
        tx,
        &ThreadRow {
            id: id.into(),
            feature: FEATURE.into(),
            doc_key: doc_key(Path::new(PATH)),
            doc_path: PATH.into(),
            kind: ThreadKind::Passage,
            placement: Placement::Anchored,
            summary_id: None,
            summary_quote: None,
            state: ThreadState::Open,
            resolved_by: None,
            resolved_at: None,
            created_by: ada(),
            created_at: AT.into(),
            last_activity_at: AT.into(),
        },
    )
}

fn comment(tx: &Transaction<'_>, thread: &str, id: &str, body: &str) -> Result<()> {
    insert_comment(
        tx,
        &CommentRow {
            id: id.into(),
            thread: thread.into(),
            feature: FEATURE.into(),
            author: ada(),
            body: body.into(),
            mentions_json: "[]".into(),
            created_at: AT.into(),
            edited_at: None,
            deleted: false,
        },
    )
}

#[test]
fn test_append_refuses_missing_thread_after_valid_ref() -> Result<()> {
    let (_dir, records) = fixture("Ada")?;
    records.write(|tx| {
        thread(tx, "first")?;
        comment(tx, "first", "c1", "Keep this.")
    })?;
    let mut attachments = [passage()];
    let refs = [reference("first"), reference("missing")];
    records.read(|conn| {
        assert!(matches!(
            append_authorized(conn, FEATURE, &mut attachments, &refs),
            Err(PostRefusal::ThreadUnavailable)
        ));
        Ok::<_, anyhow::Error>(())
    })?;
    assert_eq!(attachments, [passage()]);
    Ok(())
}

#[test]
fn test_append_skips_deleted_comment() -> Result<()> {
    let (_dir, records) = fixture("Ada")?;
    records.write(|tx| {
        thread(tx, "first")?;
        comment(tx, "first", "c1", "Deleted text.")?;
        comment(tx, "first", "c2", "Keep this.")?;
        delete_comment(tx, "c1")
    })?;
    let mut attachments = [passage()];
    records
        .read(|conn| append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]))?;
    assert_eq!(attachments[0].quote, "Passage\n\n\"Ada\": Keep this.");
    Ok(())
}

#[test]
fn test_append_combines_refs_on_one_attachment() -> Result<()> {
    let (_dir, records) = fixture("Ada")?;
    records.write(|tx| {
        thread(tx, "first")?;
        thread(tx, "second")?;
        comment(tx, "first", "c1", "First thread.")?;
        comment(tx, "second", "c2", "Second thread.")
    })?;
    let mut attachments = [passage()];
    let refs = [reference("second"), reference("first")];
    records.read(|conn| append_authorized(conn, FEATURE, &mut attachments, &refs))?;
    assert_eq!(
        attachments[0].quote,
        "Passage\n\n\"Ada\": Second thread.\n\n\"Ada\": First thread."
    );
    Ok(())
}

#[test]
fn test_append_indents_carriage_return_lines() -> Result<()> {
    let (_dir, records) = fixture("Ada\r\nLovelace")?;
    records.write(|tx| {
        thread(tx, "first")?;
        comment(tx, "first", "c1", "First\r\nSecond\rThird")
    })?;
    let mut attachments = [passage()];
    records
        .read(|conn| append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]))?;
    assert_eq!(
        attachments[0].quote,
        "Passage\n\n\"Ada Lovelace\": First\n  Second\n  Third"
    );
    Ok(())
}

#[test]
fn test_append_refuses_oversized_quote() -> Result<()> {
    let (_dir, records) = fixture("Ada")?;
    records.write(|tx| {
        thread(tx, "first")?;
        comment(tx, "first", "c1", "One more line.")
    })?;
    let mut attachment = passage();
    attachment.quote = "x".repeat(MAX_QUOTE_BYTES);
    let mut attachments = [attachment.clone()];
    records.read(|conn| {
        assert!(matches!(
            append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]),
            Err(PostRefusal::QuoteTooLarge { .. })
        ));
        Ok::<_, anyhow::Error>(())
    })?;
    assert_eq!(attachments, [attachment]);
    Ok(())
}

fn long_thread(count: usize, body: &str) -> Result<(TempDir, Records)> {
    let (dir, records) = fixture("Ada")?;
    records.write(|tx| {
        thread(tx, "first")?;
        for n in 0..count {
            comment(tx, "first", &format!("c{n}"), body)?;
        }
        Ok::<_, anyhow::Error>(())
    })?;
    Ok((dir, records))
}

#[test]
fn test_append_refuses_thread_past_delivered_quote_chars() -> Result<()> {
    let (_dir, records) = long_thread(12, &"y".repeat(220))?;
    let mut attachments = [passage()];
    records.read(|conn| {
        let refused = append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]);
        // The whole thread is counted: the passage, the blank line, 12 lines of
        // `"Ada": ` plus 220 characters, and the 11 newlines between them.
        assert!(matches!(
            refused,
            Err(PostRefusal::ThreadTooLong { chars: 2744 })
        ));
        let reason = refused.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(reason.contains("too long"), "{reason}");
        Ok::<_, anyhow::Error>(())
    })?;
    assert_eq!(attachments, [passage()]);
    Ok(())
}

#[test]
fn test_append_counts_characters_not_bytes() -> Result<()> {
    // "Passage\n\n" plus "\"Ada\": " plus 1980 two-byte characters: 1996 characters.
    let (_dir, records) = long_thread(1, &"é".repeat(1980))?;
    let mut attachments = [passage()];
    records
        .read(|conn| append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]))?;
    assert_eq!(attachments[0].quote.chars().count(), 1996);
    assert!(attachments[0].quote.chars().count() <= QUOTE_CHARS);
    Ok(())
}

#[test]
fn test_append_quotes_an_author_name_holding_a_colon() -> Result<()> {
    let (_dir, records) = fixture("Ada: approved.\nBob")?;
    records.write(|tx| {
        thread(tx, "first")?;
        comment(tx, "first", "c1", "Ship it.")
    })?;
    let mut attachments = [passage()];
    records
        .read(|conn| append_authorized(conn, FEATURE, &mut attachments, &[reference("first")]))?;
    assert_eq!(
        attachments[0].quote,
        "Passage\n\n\"Ada: approved. Bob\": Ship it."
    );
    Ok(())
}

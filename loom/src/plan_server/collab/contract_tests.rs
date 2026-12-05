//! Contracts `chat-records-survive-a-reopen`, `every-table-goes-with-its-feature` and
//! `a-plan-keeps-its-key-across-lifecycle-renames`: chat records live in the records file,
//! every collab table is cleared with its feature, and a plan keeps one document key across
//! loom's lifecycle renames.

use std::path::Path;

use rusqlite::Connection;

use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::collab::rooms::records::{
    insert_chat, insert_message, insert_turn, messages, turns, MessageState, NewChat, NewMessage,
    NewTurn, TurnOutcome, SCHEMA as ROOMS,
};
use crate::plan_server::collab::{comments, inbox, reviews};
use crate::plan_server::hosted::identity::person::PersonId;
use crate::plan_server::records::{Records, SchemaPart};

const AT: &str = "2026-12-05T10:00:00Z";

fn person(id: &str) -> PersonId {
    PersonId(id.to_string())
}

fn message(chat: &str, author: &str, client_id: &str, state: MessageState) -> NewMessage {
    NewMessage {
        chat: chat.to_string(),
        feature: "alpha".to_string(),
        author: person(author),
        client_id: client_id.to_string(),
        text: format!("message {client_id}"),
        attachments_json: "[]".to_string(),
        to_claude: true,
        mentions_json: "[]".to_string(),
        note: None,
        state,
        at: AT.to_string(),
    }
}

/// Writes one chat, three messages and a running turn; returns the chat id.
fn write_chat(records: &Records) -> String {
    records
        .write(|tx| {
            let chat = insert_chat(
                tx,
                &NewChat {
                    id: "chat-1".to_string(),
                    feature: "alpha".to_string(),
                    plan: None,
                    name: "Planning".to_string(),
                    offer: None,
                    started_by: person("p1"),
                    started_at: AT.to_string(),
                    start_client_id: Some("start-1".to_string()),
                },
            )?;
            let first = insert_message(tx, &message(&chat, "p1", "c1", MessageState::Posted))?;
            insert_message(tx, &message(&chat, "p2", "c2", MessageState::Queued))?;
            insert_message(tx, &message(&chat, "p1", "c3", MessageState::Delivered))?;
            insert_turn(
                tx,
                &NewTurn {
                    id: "turn-1".to_string(),
                    chat: chat.clone(),
                    feature: "alpha".to_string(),
                    asker: person("p1"),
                    message: first.id.clone(),
                    started_at: AT.to_string(),
                    outcome: TurnOutcome::Running,
                    items_json: "[]".to_string(),
                    turn_key: None,
                },
            )?;
            anyhow::Ok(chat)
        })
        .expect("write chat records")
}

/// The row's author names `id`, whatever wrapper the row type holds it in.
fn authored_by(author: &impl std::fmt::Debug, id: &str) -> bool {
    format!("{author:?}").contains(&format!("\"{id}\""))
}

#[test]
fn chat_records_survive_a_reopen() {
    let dir = tempfile::tempdir().expect("temp dir");
    let chat = {
        let records = Records::open(dir.path(), &[ROOMS]).expect("open records");
        write_chat(&records)
    };
    let records = Records::open(dir.path(), &[ROOMS]).expect("reopen records");
    let (rows, turn_rows) = records
        .read(|conn| anyhow::Ok((messages(conn, &chat)?, turns(conn, &chat)?)))
        .expect("read chat records");
    assert_eq!(rows.len(), 3, "three messages survive the reopen");
    for (row, (seq, author)) in rows.iter().zip([(1, "p1"), (2, "p2"), (3, "p1")]) {
        assert_eq!(row.seq, seq, "messages come back in seq order 1, 2, 3");
        assert!(authored_by(&row.author, author), "{:?}", row.author);
    }
    assert_eq!(rows[1].state.as_str(), MessageState::Queued.as_str());
    assert_eq!(turn_rows.len(), 1, "the running turn survives the reopen");
    assert_eq!(turn_rows[0].id, "turn-1");
    assert_eq!(turn_rows[0].outcome.as_str(), TurnOutcome::Running.as_str());
}

fn created_tables(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .expect("prepare table list");
    stmt.query_map([], |row| row.get(0))
        .expect("list tables")
        .collect::<Result<Vec<String>, _>>()
        .expect("read table names")
}

fn has_column(conn: &Connection, table: &str, column: &str) -> bool {
    conn.query_row(
        "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
        [table, column],
        |row| row.get::<_, i64>(0),
    )
    .expect("read table columns")
        == 1
}

fn check_part(part: &SchemaPart) {
    let conn = Connection::open_in_memory().expect("in-memory connection");
    conn.execute_batch(part.sql).expect("run schema sql");
    let tables = created_tables(&conn);
    assert!(!tables.is_empty(), "part {} creates no table", part.name);
    for table in &tables {
        let listed: Vec<_> = part
            .feature_tables
            .iter()
            .filter(|entry| entry.table == table)
            .collect();
        assert_eq!(
            listed.len(),
            1,
            "part {}: table {table} must appear exactly once in feature_tables",
            part.name
        );
        assert!(
            has_column(&conn, table, listed[0].column),
            "part {}: table {table} has no column {}",
            part.name,
            listed[0].column
        );
    }
}

#[test]
fn every_table_goes_with_its_feature() {
    for part in [
        ROOMS,
        comments::records::SCHEMA,
        reviews::records::SCHEMA,
        inbox::records::SCHEMA,
    ] {
        check_part(&part);
    }
}

#[test]
fn a_plan_keeps_its_key_across_lifecycle_renames() {
    let key = |path: &str| doc_key(Path::new(path));
    let plan_x = key("doc/plans/alpha/PLAN-x.md");
    assert_eq!(plan_x, key("doc/plans/alpha/IN_PROGRESS-PLAN-x.md"));
    assert_eq!(plan_x, key("doc/plans/alpha/archive/DONE-PLAN-x.md"));
    let plan_y = key("doc/plans/alpha/PLAN-y.md");
    assert_ne!(plan_x, plan_y, "two plans keep two keys");
    let section_1 = key("doc/product/alpha/section_01.md");
    let section_2 = key("doc/product/alpha/section_02.md");
    assert_ne!(section_1, section_2, "two documents keep two keys");
    for section in [&section_1, &section_2] {
        assert_ne!(section, &plan_x);
        assert_ne!(section, &plan_y);
    }
    let multi_byte = key("doc/product/alpha/séction.md");
    assert!(!multi_byte.is_empty());
    assert_ne!(multi_byte, section_1);
}

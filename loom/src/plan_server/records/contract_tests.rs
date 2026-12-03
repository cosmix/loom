//! Contracts `records-schema-change-resets-only-its-part` and `records-kept-until-cleared`:
//! a schema change resets only the part that changed, after a private copy of the whole
//! database, and nothing but `deletion::clear_rows` removes a feature's rows.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use super::deletion::clear_rows;
use super::{FeatureTable, Records, SchemaPart};

const PART_A: SchemaPart = SchemaPart {
    name: "contract_a",
    sql: "CREATE TABLE contract_a_items (feature TEXT NOT NULL, note TEXT NOT NULL);",
    feature_tables: &[FeatureTable {
        table: "contract_a_items",
        column: "feature",
    }],
};

const PART_B: SchemaPart = SchemaPart {
    name: "contract_b",
    sql: "CREATE TABLE contract_b_items (feature TEXT NOT NULL, note TEXT NOT NULL);",
    feature_tables: &[FeatureTable {
        table: "contract_b_items",
        column: "feature",
    }],
};

/// `PART_B` with changed SQL: same name and table, one more column.
const PART_B2: SchemaPart = SchemaPart {
    name: "contract_b",
    sql: "CREATE TABLE contract_b_items (feature TEXT NOT NULL, note TEXT NOT NULL, \
          weight INTEGER NOT NULL DEFAULT 0);",
    feature_tables: &[FeatureTable {
        table: "contract_b_items",
        column: "feature",
    }],
};

const PART_C: SchemaPart = SchemaPart {
    name: "contract_c",
    sql: "CREATE TABLE contract_c_items (feature TEXT NOT NULL);",
    feature_tables: &[FeatureTable {
        table: "contract_c_items",
        column: "feature",
    }],
};

/// Two parts keyed by feature under different column names, so a clear that assumes a
/// column called `feature` misses the second.
const PART_P: SchemaPart = SchemaPart {
    name: "contract_p",
    sql: "CREATE TABLE contract_p_rows (feature TEXT NOT NULL, body TEXT NOT NULL);",
    feature_tables: &[FeatureTable {
        table: "contract_p_rows",
        column: "feature",
    }],
};

const PART_Q: SchemaPart = SchemaPart {
    name: "contract_q",
    sql: "CREATE TABLE contract_q_rows (owner_feature TEXT NOT NULL, body TEXT NOT NULL);",
    feature_tables: &[FeatureTable {
        table: "contract_q_rows",
        column: "owner_feature",
    }],
};

fn open(dir: &Path, parts: &[SchemaPart]) -> Records {
    Records::open(dir, parts).expect("open the records store")
}

fn insert(records: &Records, table: &str, column: &str, feature: &str, body: &str) {
    let sql = format!(
        "INSERT INTO {table} ({column}, {}) VALUES (?1, ?2)",
        body_column(table)
    );
    records
        .write(|tx| tx.execute(&sql, rusqlite::params![feature, body]))
        .expect("insert a row");
}

fn body_column(table: &str) -> &'static str {
    if table.starts_with("contract_a") || table.starts_with("contract_b") {
        "note"
    } else {
        "body"
    }
}

fn count(records: &Records, sql: &str) -> i64 {
    records
        .read(|conn| conn.query_row(sql, [], |row| row.get::<_, i64>(0)))
        .unwrap_or_else(|error| panic!("{sql}: {error:#}"))
}

fn copies(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir)
        .expect("list the records directory")
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("records.sqlite.") && name.ends_with(".old"))
        })
        .collect()
}

fn table_exists(records: &Records, table: &str) -> bool {
    count(
        records,
        &format!("SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = '{table}'"),
    ) == 1
}

/// The copy is private and holds both rows as they were before the reset.
fn assert_copy_holds_originals(copy: &Path) {
    let mode = std::fs::metadata(copy)
        .expect("copy metadata")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o600,
        "copy {} has mode {:o}",
        copy.display(),
        mode & 0o777
    );
    let conn = Connection::open(copy).expect("open the copy");
    for (table, note) in [("contract_a_items", "a-row"), ("contract_b_items", "b-row")] {
        let found: i64 = conn
            .query_row(
                &format!("SELECT count(*) FROM {table} WHERE note = ?1"),
                [note],
                |row| row.get(0),
            )
            .unwrap_or_else(|error| panic!("{table} in the copy: {error}"));
        assert_eq!(found, 1, "{table} row {note} in the copy");
    }
}

/// Reopening with a new part creates it, keeps every row and writes no copy.
fn assert_adding_a_part_resets_nothing(dir: &Path) {
    let records = open(dir, &[PART_A, PART_B2, PART_C]);
    assert!(table_exists(&records, "contract_c_items"), "C is created");
    assert_eq!(
        count(&records, "SELECT count(*) FROM contract_a_items"),
        1,
        "A's row still kept"
    );
    assert!(
        records.reset_parts().is_empty(),
        "adding a part resets nothing"
    );
    assert!(records.backup().is_none(), "adding a part writes no copy");
    assert_eq!(copies(dir).len(), 1, "no new copy");
}

#[test]
fn records_schema_change_resets_only_its_part() {
    let dir = tempfile::tempdir().expect("records directory");
    let records = open(dir.path(), &[PART_A, PART_B]);
    insert(&records, "contract_a_items", "feature", "alpha", "a-row");
    insert(&records, "contract_b_items", "feature", "alpha", "b-row");
    drop(records);

    let records = open(dir.path(), &[PART_A, PART_B2]);
    assert_eq!(
        count(&records, "SELECT count(*) FROM contract_a_items"),
        1,
        "A's row kept"
    );
    assert_eq!(
        count(&records, "SELECT count(*) FROM contract_b_items"),
        0,
        "B' starts empty"
    );
    assert_eq!(
        count(
            &records,
            "SELECT count(*) FROM contract_b_items WHERE weight = 0"
        ),
        0,
        "B' is the new table, with its new column"
    );
    assert_eq!(records.reset_parts(), ["contract_b".to_string()]);
    let backup = records
        .backup()
        .expect("a reset names its copy")
        .to_path_buf();
    assert!(backup.is_absolute(), "{}", backup.display());
    let found = copies(dir.path());
    assert_eq!(found.len(), 1, "one copy: {found:?}");
    assert_eq!(
        std::fs::canonicalize(&found[0]).unwrap(),
        std::fs::canonicalize(&backup).unwrap()
    );
    assert_copy_holds_originals(&backup);
    drop(records);

    assert_adding_a_part_resets_nothing(dir.path());
}

fn seed_two_features(records: &Records) {
    insert(records, "contract_p_rows", "feature", "alpha", "p1");
    insert(records, "contract_p_rows", "feature", "alpha", "p2");
    insert(records, "contract_p_rows", "feature", "beta", "p3");
    insert(records, "contract_q_rows", "owner_feature", "alpha", "q1");
    insert(records, "contract_q_rows", "owner_feature", "beta", "q2");
    insert(records, "contract_q_rows", "owner_feature", "beta", "q3");
}

fn rows_of(records: &Records, table: &str, column: &str, feature: &str) -> i64 {
    count(
        records,
        &format!("SELECT count(*) FROM {table} WHERE {column} = '{feature}'"),
    )
}

#[test]
fn records_kept_until_cleared() {
    let parts = [PART_P, PART_Q];
    let dir = tempfile::tempdir().expect("records directory");
    let records = open(dir.path(), &parts);
    seed_two_features(&records);
    drop(records);

    let records = open(dir.path(), &parts);
    assert_eq!(rows_of(&records, "contract_p_rows", "feature", "alpha"), 2);
    assert_eq!(
        rows_of(&records, "contract_q_rows", "owner_feature", "alpha"),
        1
    );
    assert_eq!(rows_of(&records, "contract_p_rows", "feature", "beta"), 1);
    assert_eq!(
        rows_of(&records, "contract_q_rows", "owner_feature", "beta"),
        2
    );

    let cleared = clear_rows(&records, &parts, "alpha").expect("clear alpha");
    assert_eq!(cleared, 3, "clear_rows counts every alpha row it deleted");
    assert_eq!(rows_of(&records, "contract_p_rows", "feature", "alpha"), 0);
    assert_eq!(
        rows_of(&records, "contract_q_rows", "owner_feature", "alpha"),
        0
    );
    assert_eq!(
        rows_of(&records, "contract_p_rows", "feature", "beta"),
        1,
        "beta kept"
    );
    assert_eq!(
        rows_of(&records, "contract_q_rows", "owner_feature", "beta"),
        2,
        "beta kept"
    );
}

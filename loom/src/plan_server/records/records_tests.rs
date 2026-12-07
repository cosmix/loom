use std::os::unix::fs::symlink;

use super::*;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::tests::support::{project, serve_hosted, skip};

const NOTES: SchemaPart = SchemaPart {
    name: "notes",
    sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT)",
    feature_tables: &[],
};
const NOTES_CHANGED: SchemaPart = SchemaPart {
    sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY, text TEXT, extra TEXT)",
    ..NOTES
};

fn notes(dir: &Path) -> Records {
    Records::open(dir, &[NOTES]).expect("open notes store")
}

fn insert_note(records: &Records) {
    records
        .write(|tx| tx.execute("INSERT INTO notes (text) VALUES ('keep me')", []))
        .expect("insert note");
}

fn count_notes(records: &Records) -> i64 {
    records
        .read(|conn| conn.query_row("SELECT count(*) FROM notes", [], |row| row.get(0)))
        .expect("count notes")
}

fn meta(records: &Records, key: &str) -> String {
    records
        .read(|conn| {
            conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
                row.get(0)
            })
        })
        .expect("read schema metadata")
}

#[test]
fn test_open_refuses_database_symlink() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("elsewhere.sqlite");
    symlink(&target, dir.path().join(DATABASE)).unwrap();
    let error = Records::open(dir.path(), &[]).err().unwrap();
    assert!(error.to_string().contains("symlink"), "{error:#}");
    assert!(!target.exists());
}

#[test]
fn test_open_sets_private_file_modes_and_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    insert_note(&records);
    for path in std::iter::once(dir.path().join(DATABASE)).chain(sidecars(dir.path())) {
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
    let pragmas = records
        .read(|conn| -> rusqlite::Result<(String, i64, i64)> {
            Ok((
                conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?,
                conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?,
                conn.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?,
            ))
        })
        .unwrap();
    assert_eq!(pragmas, ("wal".into(), 1, 5000));
}

#[test]
fn test_backup_chooses_distinct_private_copies_in_same_second() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    insert_note(&records);
    // `Records::open` hands `back_up` its canonical directory: SQLite's
    // no-follow open refuses any symlinked ancestor, macOS's `/var` among them.
    let canonical = dir.path().canonicalize().unwrap();
    let now = DateTime::parse_from_rfc3339("2026-04-03T02:01:00Z")
        .unwrap()
        .with_timezone(&Utc);
    for name in [
        "records.sqlite.20260403T020100Z.old",
        "records.sqlite.20260403T020100Z-2.old",
        "records.sqlite.20260403T020100Z-3.old",
    ] {
        let path = records.read(|conn| back_up(conn, &canonical, now)).unwrap();
        assert_eq!(path.file_name().unwrap(), name);
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        let copy = Connection::open(path).unwrap();
        let text: String = copy
            .query_row("SELECT text FROM notes", [], |row| row.get(0))
            .unwrap();
        assert_eq!(text, "keep me");
    }
}

#[test]
fn test_open_preserves_rows_and_metadata_when_backup_fails() {
    let dir = tempfile::tempdir().unwrap();
    // Keep this connection open so the reopen can read the existing WAL and SHM.
    let records = notes(dir.path());
    insert_note(&records);
    let old_hash = meta(&records, "part:notes");
    let old_tables = meta(&records, "tables:notes");

    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    if fs::File::create(dir.path().join("write-probe")).is_ok() {
        // A privileged test process can write to a directory without write permission.
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        return;
    }
    let reopened = Records::open(dir.path(), &[NOTES_CHANGED]);
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let error = reopened.err().expect("backup should fail");
    assert!(error.to_string().contains("back up records"), "{error:#}");
    drop(records);

    let records = notes(dir.path());
    assert_eq!(count_notes(&records), 1);
    assert_eq!(meta(&records, "part:notes"), old_hash);
    assert_eq!(meta(&records, "tables:notes"), old_tables);
    assert!(records.reset_parts().is_empty());
}

#[test]
fn test_reset_excludes_sqlite_sequence_from_owned_tables() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    insert_note(&records);
    assert_eq!(meta(&records, "tables:notes"), "notes");
    drop(records);

    let records = Records::open(dir.path(), &[NOTES_CHANGED]).unwrap();
    assert_eq!(records.reset_parts(), ["notes"]);
    assert_eq!(count_notes(&records), 0);
    assert!(records.backup().is_some());
}

#[test]
fn test_reset_drops_and_recreates_views_triggers_and_indexes() {
    let part = SchemaPart {
        name: "note_details",
        sql: "CREATE TABLE note_details (name TEXT UNIQUE);
              CREATE VIEW notes_view AS SELECT text FROM notes;
              CREATE INDEX notes_text ON notes(text);
              CREATE TRIGGER notes_insert AFTER INSERT ON notes BEGIN
                  INSERT INTO note_details VALUES (NEW.text);
              END;",
        feature_tables: &[],
    };
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &[NOTES, part]).unwrap();
    insert_note(&records);
    drop(records);

    let records = notes(dir.path());
    assert_eq!(records.reset_parts(), [part.name]);
    assert_eq!(count_notes(&records), 1);
    let remaining: i64 = records
        .read(|conn| {
            conn.query_row(
                "SELECT count(*) FROM sqlite_master
                 WHERE name IN ('note_details', 'notes_view', 'notes_text', 'notes_insert')",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(remaining, 0);
    drop(records);

    let records = Records::open(dir.path(), &[NOTES, part]).unwrap();
    insert_note(&records);
    let text: String = records
        .read(|conn| conn.query_row("SELECT name FROM note_details", [], |row| row.get(0)))
        .unwrap();
    assert_eq!(text, "keep me");
}

#[test]
fn test_open_drops_removed_part_with_internal_foreign_keys() {
    let part = SchemaPart {
        name: "linked",
        sql: "CREATE TABLE a_parent (id INTEGER PRIMARY KEY);
              CREATE TABLE z_child (parent INTEGER REFERENCES a_parent(id) ON DELETE RESTRICT);",
        feature_tables: &[],
    };
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(dir.path(), &[part, NOTES]).unwrap();
    insert_note(&records);
    records
        .write(|tx| {
            tx.execute_batch("INSERT INTO a_parent VALUES (1); INSERT INTO z_child VALUES (1);")
        })
        .unwrap();
    drop(records);

    let records = notes(dir.path());
    assert_eq!(records.reset_parts(), ["linked"]);
    assert!(records.backup().is_some());
    assert_eq!(count_notes(&records), 1);
    let (tables, foreign_keys): (i64, i64) = records
        .read(|conn| -> rusqlite::Result<_> {
            Ok((
                conn.query_row(
                    "SELECT count(*) FROM sqlite_master WHERE name IN ('a_parent', 'z_child')",
                    [],
                    |row| row.get(0),
                )?,
                conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?,
            ))
        })
        .unwrap();
    assert_eq!((tables, foreign_keys), (0, 1));
}

#[test]
fn test_open_rejects_foreign_key_to_another_part() {
    let part = SchemaPart {
        name: "links",
        sql: "CREATE TABLE links (note_id REFERENCES notes(id))",
        feature_tables: &[],
    };
    let dir = tempfile::tempdir().unwrap();
    let error = Records::open(dir.path(), &[NOTES, part]).err().unwrap();
    assert!(
        format!("{error:#}").contains("references notes outside its schema part"),
        "{error:#}"
    );
    let conn = Connection::open(dir.path().join(DATABASE)).unwrap();
    let tables: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(tables, 0, "part creation and metadata rolled back");
}

#[test]
fn test_open_accepts_registered_parts_with_local_foreign_keys() {
    let dir = tempfile::tempdir().unwrap();
    Records::open(dir.path(), &schema::all_parts())
        .expect("registered schema parts are independent");
}

#[test]
fn test_write_rolls_back_on_anyhow_error() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    let error = records
        .write(|tx| -> anyhow::Result<()> {
            tx.execute("INSERT INTO notes (text) VALUES ('do not keep')", [])?;
            bail!("stop writing");
        })
        .unwrap_err();
    assert!(format!("{error:#}").contains("stop writing"));
    assert_eq!(count_notes(&records), 0);
}

#[test]
fn test_write_rolls_back_on_sqlite_error() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    records
        .write(|tx| {
            tx.execute("INSERT INTO notes (id) VALUES (1)", [])?;
            tx.execute("INSERT INTO notes (id) VALUES (1)", [])
        })
        .unwrap_err();
    assert_eq!(count_notes(&records), 0);
}

#[test]
fn test_write_recovers_after_panicking_writer() {
    let dir = tempfile::tempdir().unwrap();
    let records = notes(dir.path());
    let result = catch_unwind(AssertUnwindSafe(|| {
        records.write(|tx| -> rusqlite::Result<()> {
            tx.execute("INSERT INTO notes (text) VALUES ('do not keep')", [])?;
            panic!("stop writing");
        })
    }));
    assert!(result.is_err());
    assert_eq!(count_notes(&records), 0);
    insert_note(&records);
    assert_eq!(count_notes(&records), 1);
}

type Calls = Arc<Mutex<Vec<String>>>;

fn record_call(ctx: &PlanContext, name: &'static str, label: &'static str, calls: &Calls) {
    let calls = Arc::clone(calls);
    on_feature_deleted(
        ctx,
        name,
        Box::new(move |_, feature| calls.lock().unwrap().push(format!("{label}:{feature}"))),
    );
}

#[test]
fn test_feature_hooks_keep_order_on_replacement_panic_and_registration() {
    if skip("test_feature_hooks_keep_order_on_replacement_panic_and_registration") {
        return;
    }
    let project = project();
    let runtime = tempfile::tempdir().unwrap();
    let _config = crate::user_config::redirect_user_config(runtime.path().join("config.toml"));
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.runtime_dir = Some(runtime.path().to_path_buf());
    let server = serve_hosted(config);
    let ctx = &server.ctx;
    let calls = Calls::default();
    record_call(ctx, "first", "old", &calls);
    let captured = Arc::clone(&calls);
    on_feature_deleted(
        ctx,
        "register",
        Box::new(move |ctx, _| {
            record_call(ctx, "late", "late", &captured);
            panic!("stop this hook");
        }),
    );
    record_call(ctx, "last", "last", &calls);
    record_call(ctx, "first", "first", &calls);

    let records = Records::of(ctx).expect("hosted records");
    records.run_feature_deleted(ctx, "alpha");
    records.run_feature_deleted(ctx, "beta");
    drop(records);
    let drains = server.ctx.shutdown().begin(|_| {});
    server
        .stop_when_drained(drains)
        .expect("stop hosted planner");
    assert_eq!(
        *calls.lock().unwrap(),
        [
            "first:alpha",
            "last:alpha",
            "first:beta",
            "last:beta",
            "late:beta"
        ]
    );
}

use super::{deletion::clear_rows, schema, FeatureTable, Records, SchemaPart};
use crate::plan_server::hosted::identity::{Person, PersonId};

const ROWS: SchemaPart = SchemaPart {
    name: "test_rows",
    sql: r#"CREATE TABLE "feature ""rows" ("owned by" TEXT NOT NULL);"#,
    feature_tables: &[FeatureTable {
        table: "feature \"rows",
        column: "owned by",
    }],
};

fn insert_rows(records: &Records, feature: &str) {
    records
        .write(|tx| {
            tx.execute(
                r#"INSERT INTO "feature ""rows" ("owned by") VALUES (?1), ('beta')"#,
                [feature],
            )
        })
        .unwrap();
}

fn feature_names(records: &Records) -> Vec<String> {
    records
        .read(|conn| {
            let mut select =
                conn.prepare(r#"SELECT "owned by" FROM "feature ""rows" ORDER BY rowid"#)?;
            let rows = select.query_map([], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<_>>()
        })
        .unwrap()
}

#[test]
fn test_clear_rows_quotes_identifiers_and_binds_the_feature_name() {
    let dir = tempfile::tempdir().unwrap();
    let mut parts = schema::all_parts();
    parts.push(ROWS);
    let records = Records::open(dir.path(), &parts).unwrap();
    let feature = "alpha' OR 1 = 1 --";
    insert_rows(&records, feature);
    let person = Person {
        id: PersonId(feature.into()),
        display_name: "Ada".into(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    };
    super::people::upsert_person(&records, &person, chrono::Utc::now()).unwrap();

    assert_eq!(clear_rows(&records, &parts, feature).unwrap(), 1);
    assert_eq!(feature_names(&records), ["beta"]);
    assert_eq!(
        super::people::get(&records, &person.id).unwrap(),
        Some(person)
    );
    assert_eq!(clear_rows(&records, &parts, feature).unwrap(), 0);
}

#[test]
fn test_clear_rows_rolls_back_if_a_later_delete_fails() {
    let broken = SchemaPart {
        name: "test_broken",
        sql: "CREATE TABLE broken (feature TEXT NOT NULL);",
        feature_tables: &[FeatureTable {
            table: "broken",
            column: "missing",
        }],
    };
    let dir = tempfile::tempdir().unwrap();
    let parts = [ROWS, broken];
    let records = Records::open(dir.path(), &parts).unwrap();
    insert_rows(&records, "alpha");
    assert!(clear_rows(&records, &parts, "alpha").is_err());
    assert_eq!(feature_names(&records), ["alpha", "beta"]);
}

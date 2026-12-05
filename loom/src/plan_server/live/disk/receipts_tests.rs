use super::*;

fn open(dir: &std::path::Path) -> Records {
    Records::open(dir, &[SCHEMA]).unwrap()
}

fn insert(db: &Records, id: &str, applied_at: &str) {
    db.write(|tx| {
        tx.execute(
            "INSERT INTO live_offline_receipts VALUES (?1, 'ada', 'plans/a.md', '[]', ?2, 7)",
            params![id, applied_at],
        )
    })
    .unwrap();
}

fn ids(db: &Records) -> Vec<String> {
    db.read(|conn| {
        let mut stmt =
            conn.prepare("SELECT draft_id FROM live_offline_receipts ORDER BY draft_id")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        rows.collect::<Result<Vec<String>, _>>()
    })
    .unwrap()
}

#[test]
fn test_prune_drops_receipts_older_than_seven_days_and_keeps_newer() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(dir.path());
    insert(&db, "eight-days", "2026-01-02 00:00:00");
    insert(&db, "six-days", "2026-01-04 00:00:00");
    insert(&db, "today", "2026-01-10 00:00:00");

    let pruned = prune_before(&db, "2026-01-10 00:00:00").unwrap();

    assert_eq!(pruned, 1);
    assert_eq!(ids(&db), ["six-days", "today"]);
}

#[test]
fn test_lookup_answers_the_applied_overlaps_and_merge_time() {
    let dir = tempfile::tempdir().unwrap();
    let db = open(dir.path());
    let ada = PersonId("ada".into());
    assert!(matches!(lookup(&db, "d1", &ada).unwrap(), Receipt::New));
    reserve(&db, "d1", &ada, "plans/a.md").unwrap();
    assert!(matches!(lookup(&db, "d1", &ada).unwrap(), Receipt::Pending));
    assert!(matches!(
        lookup(&db, "d1", &PersonId("bo".into())).unwrap(),
        Receipt::AnotherPerson
    ));

    record(
        &db,
        "d1",
        &[NoticeRange { start: 2, end: 5 }],
        1_760_000_000_123,
    )
    .unwrap();

    match lookup(&db, "d1", &ada).unwrap() {
        Receipt::Applied {
            overlaps,
            merged_at_ms,
        } => {
            assert_eq!(overlaps, [NoticeRange { start: 2, end: 5 }]);
            assert_eq!(merged_at_ms, 1_760_000_000_123);
        }
        _ => panic!("the receipt was not applied"),
    }
}

use super::super::{anchor::Anchor, records, thread_tests::hosted, threads, views};
use super::*;
use crate::plan_server::collab::{doc_key::doc_key, inbox, reviews};
use crate::plan_server::hosted::identity::open::nickname_person;
use crate::plan_server::hosted::{access::FeatureRole, identity::PersonId};
use crate::plan_server::records::{people, Records};
use rusqlite::{Connection, Transaction};

const FROM: &str = "doc/plans/alpha/PLAN-work.md";
const TO: &str = "doc/plans/alpha/DONE-PLAN-work.md";
const OTHER: &str = "doc/product/alpha/index.md";
const SUMMARY_ID: &str = "overview/alpha/product";
const SUMMARY_QUOTE: &str = "The alpha summary cites these passages.";

fn thread(tx: &Transaction<'_>) -> Result<String> {
    thread_at(tx, FROM)
}

fn thread_at(tx: &Transaction<'_>, home: &str) -> Result<String> {
    let passages = [home, FROM, OTHER].map(|path| threads::Passage {
        doc_path: path.into(),
        version: Some("initial".into()),
        anchor: Anchor {
            quote: "🍐".into(),
            start: 0,
            end: 4,
        },
    });
    let new = threads::NewThread {
        feature: "alpha",
        doc_path: home,
        kind: records::ThreadKind::Passage,
        passages: &passages,
        summary_id: Some(SUMMARY_ID.into()),
        summary_quote: Some(SUMMARY_QUOTE.into()),
    };
    Ok(threads::start(
        tx,
        new,
        &PersonId("ada".into()),
        FeatureRole::Owner,
        "reply",
        "now",
    )?
    .0)
}

fn database() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    for schema in [
        records::SCHEMA,
        reviews::records::SCHEMA,
        inbox::records::SCHEMA,
    ] {
        conn.execute_batch(schema.sql)?;
    }
    Ok(conn)
}

#[test]
fn test_rename_restores_each_passage_after_removal() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    let id = thread(&tx)?;
    let first = &records::anchors_of(&tx, &id)?[0];
    records::set_anchor(
        &tx,
        &first.id,
        0,
        4,
        None,
        records::AnchorPlacement::PassageRemoved,
    )?;
    let key = doc_key(Path::new(FROM));
    tx.execute(
        "INSERT INTO last_seen VALUES ('ada','alpha',?1,?2,'v','now')",
        [&key, FROM],
    )?;
    let (prior, _) = store::remove(&tx, FROM)?;
    assert_eq!(
        records::thread(&tx, &id)?.unwrap().placement,
        records::Placement::Anchored
    );
    store::rename(&tx, FROM, TO, Some(&prior))?;
    let rows = records::anchors_of(&tx, &id)?;
    assert_eq!(
        [&rows[0].doc_path, &rows[1].doc_path, &rows[2].doc_path],
        [TO, TO, OTHER]
    );
    assert_eq!(rows[0].placement, records::AnchorPlacement::PassageRemoved);
    assert_eq!(rows[1].placement, records::AnchorPlacement::Anchored);
    assert_eq!(records::thread(&tx, &id)?.unwrap().doc_path, TO);
    assert_eq!(
        tx.query_row("SELECT doc_path FROM last_seen", [], |r| r
            .get::<_, String>(0))?,
        TO
    );
    Ok(())
}

#[test]
fn test_pin_only_tracks_live_offsets_in_written_document() -> Result<()> {
    let mut conn = Connection::open_in_memory()?;
    conn.execute_batch(records::SCHEMA.sql)?;
    let tx = conn.transaction()?;
    let thread = thread(&tx)?;
    let rows = store::passages(&tx, FROM)?;
    store::save(&tx, &rows[0].row, &Placement::Anchored { start: 4, end: 8 })?;
    let updated = store::passages(&tx, FROM)?;
    store::pin(&tx, OTHER, "unrelated", &updated)?;
    let version = || -> Result<Option<String>> {
        Ok(records::anchors_of(&tx, &thread)?
            .into_iter()
            .find(|a| a.id == rows[0].row.anchor)
            .unwrap()
            .anchor_version)
    };
    assert_eq!(version()?, None);
    store::pin(&tx, FROM, "written", &updated)?;
    assert_eq!(version()?.as_deref(), Some("written"));
    Ok(())
}

#[test]
fn test_gap_keeps_last_applied_sequence_per_document() {
    use crate::plan_server::live::author::Author;
    let batch = |path: &str, seq| EditBatch {
        path: path.into(),
        seq,
        author: Author::Repository,
        before_len: 4,
        after_len: 4,
        hunks: vec![],
    };
    let mut state = FollowState::default();
    let mut apply = |path, seq| apply_batch(&mut state, &[], &batch(path, seq));
    assert!(matches!(apply("a", 1), FollowOutcome::Moved(_)));
    assert!(matches!(apply("a", 3), FollowOutcome::Remap));
    assert!(matches!(apply("b", 1), FollowOutcome::Moved(_)));
    assert!(matches!(apply("a", 2), FollowOutcome::Moved(_)));
}

#[test]
fn test_move_transfers_home_threads_and_preserves_secondary_anchor_ownership() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    let home = thread(&tx)?;
    let secondary = thread_at(&tx, OTHER)?;
    tx.execute(
        "INSERT INTO suggestions SELECT 's',id,thread,feature,'a','b','pending',
         NULL,NULL,NULL FROM comments WHERE thread=?1",
        [&home],
    )?;
    let key = doc_key(Path::new(FROM));
    tx.execute(
        "INSERT INTO last_seen VALUES ('ada','alpha',?1,?2,'v','now')",
        [key.as_str(), FROM],
    )?;
    let mut from = FROM;
    for (to, feature) in [
        ("doc/plans/PLAN-work.md", ""),
        ("doc/plans/beta/PLAN-work.md", "beta"),
    ] {
        let renamed = store::rename(&tx, from, to, None)?;
        assert_eq!(renamed.gone.len(), 1);
        assert_eq!(renamed.gone[0].thread, home);
        assert!(renamed.threads.contains(&secondary));
        assert_eq!(records::thread(&tx, &home)?.unwrap().feature, feature);
        assert!(records::anchors_of(&tx, &home)?
            .iter()
            .all(|a| a.feature == feature));
        for table in ["comments", "suggestions"] {
            let sql = format!("SELECT feature FROM {table} WHERE thread=?1");
            assert_eq!(
                tx.query_row(&sql, [&home], |r| r.get::<_, String>(0))?,
                feature
            );
        }
        let seen = tx.query_row("SELECT feature,doc_path FROM last_seen", [], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        assert_eq!(seen, (feature.into(), to.into()));
        assert_eq!(records::thread(&tx, &secondary)?.unwrap().feature, "alpha");
        let anchors = records::anchors_of(&tx, &secondary)?;
        assert_eq!(anchors[1].doc_path, to);
        assert!(anchors.iter().all(|a| a.feature == "alpha"));
        from = to;
    }
    Ok(())
}

#[test]
fn test_move_shows_only_passages_in_the_current_feature() -> Result<()> {
    use crate::plan_server::wire::comments::Placement;

    let dir = tempfile::tempdir()?;
    let _config = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
    let ctx = hosted(dir.path());
    let db = Records::of(&ctx).unwrap();
    let ada = nickname_person(&PersonId("ada".into()), "Ada").unwrap();
    people::upsert_person(&db, &ada, chrono::Utc::now())?;
    let id = db.write(thread)?;
    let beta = "doc/plans/beta/PLAN-work.md";

    for (from, to, feature, anchors, docs, placement) in [
        (
            FROM,
            beta,
            "beta",
            vec![beta, beta],
            vec![beta],
            Placement::DocumentRemoved,
        ),
        (
            beta,
            FROM,
            "alpha",
            vec![FROM, FROM, OTHER],
            vec![OTHER, FROM],
            Placement::Anchored,
        ),
    ] {
        db.write(|tx| store::rename(tx, from, to, None))?;
        let view = views::thread_view(&ctx, &id)?;
        let paths: Vec<_> = view.anchors.iter().map(|a| a.doc_path.as_str()).collect();
        assert_eq!(paths, anchors);
        assert_eq!(view.placement, placement);
        let in_alpha = feature == "alpha";
        assert_eq!(view.summary_id.as_deref(), in_alpha.then_some(SUMMARY_ID));
        assert_eq!(
            view.summary_quote.as_deref(),
            in_alpha.then_some(SUMMARY_QUOTE)
        );
        let counts = db.read(|conn| views::counts(conn, feature))?;
        let paths: Vec<_> = counts.iter().map(|d| d.doc_path.as_str()).collect();
        assert_eq!(paths, docs);
        assert!(counts.iter().all(|d| d.open == 1));
    }
    Ok(())
}

use super::records;
use super::threads::*;
use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use rusqlite::Connection;
use std::path::Path;

const PATH: &str = "doc/product/alpha/section_01.md";
const NOW: &str = "2026-12-05T12:00:00Z";

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(records::SCHEMA.sql).unwrap();
    conn
}

fn author() -> PersonId {
    PersonId("author".into())
}

fn document() -> NewThread<'static> {
    NewThread {
        feature: "alpha",
        doc_path: PATH,
        kind: records::ThreadKind::Document,
        passages: &[],
        summary_id: None,
        summary_quote: None,
    }
}

#[test]
fn test_change_request_multibyte_body_limit() {
    let mut conn = db();
    let tx = conn.transaction().unwrap();
    let key = doc_key(Path::new(PATH));
    let body = "🙂".repeat(10_000);
    let insert = |body: &str| insert_change_request(&tx, "alpha", &key, PATH, &author(), body, NOW);
    let thread = insert(&body).unwrap();
    assert!(insert(&(body.clone() + "🙂")).is_err());
    assert!(insert("  ").is_err());
    assert_eq!(records::threads_of(&tx, "alpha", None).unwrap().len(), 1);
    assert_eq!(records::comments_of(&tx, &thread).unwrap()[0].body, body);
}

#[test]
fn test_delete_only_comment_removes_thread() {
    let mut conn = db();
    let tx = conn.transaction().unwrap();
    let (thread, comment) = start(
        &tx,
        document(),
        &author(),
        FeatureRole::Commenter,
        "First",
        NOW,
    )
    .unwrap();
    assert!(delete(
        &tx,
        &comment,
        &PersonId("other".into()),
        FeatureRole::Owner,
        NOW
    )
    .is_err());
    let deletion = delete(&tx, &comment, &author(), FeatureRole::Commenter, NOW).unwrap();
    assert!(deletion.gone);
    assert_eq!(deletion.thread, thread);
    assert_eq!(deletion.feature, "alpha");
    assert!(records::thread(&tx, &thread).unwrap().is_none());
    assert!(records::comments_of(&tx, &thread).unwrap().is_empty());
}

#[test]
fn test_delete_comment_preserves_replies() {
    let mut conn = db();
    let tx = conn.transaction().unwrap();
    let role = FeatureRole::Commenter;
    let (thread, comment) = start(&tx, document(), &author(), role, "First", NOW).unwrap();
    reply(
        &tx,
        &thread,
        &author(),
        role,
        "Reply",
        "2026-12-05T13:00:00Z",
    )
    .unwrap();
    assert!(!delete(&tx, &comment, &author(), role, NOW).unwrap().gone);
    let rows = records::comments_of(&tx, &thread).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[0].deleted);
    assert_eq!(rows[0].body, "Comment deleted");
    assert_eq!(rows[1].body, "Reply");
    assert!(edit(&tx, &comment, &author(), role, "Restore", NOW).is_err());
}

#[test]
fn test_start_counts_distinct_threads_across_documents() {
    let mut conn = db();
    let tx = conn.transaction().unwrap();
    let passages = [PATH, PATH, "doc/product/alpha/section_02.md"].map(|path| Passage {
        doc_path: path.into(),
        anchor: super::anchor::selection("🍐", "🍐", 0, 2).unwrap(),
        version: None,
    });
    let new = NewThread {
        kind: records::ThreadKind::Passage,
        passages: &passages,
        ..document()
    };
    let (thread, _) = start(&tx, new, &author(), FeatureRole::Commenter, "Comment", NOW).unwrap();
    assert_eq!(records::anchors_of(&tx, &thread).unwrap().len(), 3);
    let counts = super::views::counts(&tx, "alpha").unwrap();
    assert_eq!(counts.iter().map(|d| d.open).collect::<Vec<_>>(), [1, 1]);
    set_state(
        &tx,
        &thread,
        &author(),
        FeatureRole::Commenter,
        ThreadState::Resolved,
        NOW,
    )
    .unwrap();
    assert!(super::views::counts(&tx, "alpha")
        .unwrap()
        .iter()
        .all(|d| d.open == 0));
}

#[test]
fn test_start_refuses_project_wide_and_other_feature() {
    let mut conn = db();
    let tx = conn.transaction().unwrap();
    for path in ["doc/vision.md", "doc/product/beta/section_01.md"] {
        let new = NewThread {
            doc_path: path,
            ..document()
        };
        assert!(start(&tx, new, &author(), FeatureRole::Owner, "Comment", NOW).is_err());
    }
}

#[test]
fn test_mentions_match_whole_display_names() {
    let mut conn = db();
    conn.execute_batch("CREATE TABLE people (id TEXT, display_name TEXT)")
        .unwrap();
    for (id, name) in [("a", "Ada"), ("b", "Ada Lovelace"), ("c", "Sam")] {
        conn.execute("INSERT INTO people VALUES (?1, ?2)", [id, name])
            .unwrap();
    }
    let tx = conn.transaction().unwrap();
    let body = "@Ada Lovelace, @sam and @SAM. ada@Ada, @Samantha, @Nobody";
    let (thread, _) = start(
        &tx,
        document(),
        &author(),
        FeatureRole::Commenter,
        body,
        NOW,
    )
    .unwrap();
    let rows = records::comments_of(&tx, &thread).unwrap();
    assert_eq!(rows[0].mentions_json, r#"["b","c"]"#);
}

pub(super) fn hosted(root: &Path) -> std::sync::Arc<crate::plan_server::context::PlanContext> {
    use crate::plan_server::context::{BindInfo, PlanContext};
    use crate::plan_server::context_hosted::Hosted;
    use crate::plan_server::hosted::{config::HostedConfig, identity::IdentityGate};
    use crate::plan_server::prereq::ReadOnly;
    use crate::plan_server::records::{schema, Records};
    use crate::planning::runtime::runtime_paths_under;
    use std::{fs, sync::Arc};

    fs::create_dir_all(root.join("doc/product/alpha")).unwrap();
    fs::write(root.join("doc/product/alpha/index.md"), "# Alpha\n").unwrap();
    let config = HostedConfig::for_tests(root.to_owned());
    let ctx = Arc::new(
        PlanContext::unloaded(
            root.to_owned(),
            runtime_paths_under(root, root).unwrap(),
            BindInfo::hosted(config.listen, &config),
            Default::default(),
        )
        .unwrap(),
    );
    ctx.load_project(ReadOnly::from_problems(Vec::new()))
        .unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(Records::open(root, &schema::all_parts()).unwrap()),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    ctx
}

#[test]
fn test_publish_deletion_sends_thread_gone_and_counts() {
    use crate::plan_server::hosted::identity::open::nickname_person;
    use crate::plan_server::ids::BrowserId;
    use crate::plan_server::records::Records;
    use serde_json::{json, Value};

    let dir = tempfile::tempdir().unwrap();
    let _config = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
    let ctx = hosted(dir.path());
    let mut tab = ctx.conn_ctx(BrowserId::mint().unwrap());
    tab.person = Some(nickname_person(&author(), "Ada").unwrap().into());
    let frames = ctx.hub().register(&tab);
    let store = Records::of(&ctx).unwrap();
    let role = FeatureRole::Commenter;
    let (thread, comment) = store
        .write(|tx| start(tx, document(), &author(), role, "Text", NOW))
        .unwrap();
    let deletion = store
        .write(|tx| delete(tx, &comment, &author(), role, NOW))
        .unwrap();
    super::publish_deletion(&ctx, &deletion, Some(&author()));
    let next = || serde_json::from_str::<Value>(&frames.try_recv().unwrap()).unwrap();
    assert_eq!(
        next(),
        json!({"type":"comments", "event":"thread_gone", "feature":"alpha", "id":thread})
    );
    assert_eq!(
        next(),
        json!({"type":"comments", "event":"counts", "feature":"alpha", "docs":[]})
    );
}

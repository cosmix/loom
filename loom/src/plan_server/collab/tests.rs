use std::path::Path;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

use crate::fs::docs_root::DocsRoot;

use super::doc_key::{doc_key, live_path};
use super::events::{write_then_emit, CollabEvent, CollabEvents, CollabKind};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::IdentityGate;
use crate::plan_server::records::{Records, SchemaPart};
use crate::planning::runtime::runtime_paths_under;

#[test]
fn test_doc_key_preserves_plan_identity_across_lifecycle_and_homes() {
    for home in ["doc/plans", "doc/plans/feature"] {
        for dir in [home.to_owned(), format!("{home}/archive")] {
            for prefix in ["", "IN_PROGRESS-", "DONE-", "RETIRED-"] {
                let path = format!("{dir}/{prefix}PLAN-x.md");
                assert_eq!(doc_key(Path::new(&path)), "plan:x", "{path}");
            }
        }
    }
}

#[test]
fn test_doc_key_uses_path_for_plan_named_brief() {
    let path = "doc/plans/feature/briefs/PLAN-y.md";
    assert_eq!(doc_key(Path::new(path)), format!("path:{path}"));
}

#[cfg(unix)]
#[test]
fn test_doc_key_renders_non_utf8_paths_lossily() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let path = Path::new(OsStr::from_bytes(b"doc/plans/PLAN-\xff.md"));
    assert_eq!(doc_key(path), "path:doc/plans/PLAN-\u{fffd}.md");
}

#[test]
fn test_live_path_strips_doc_component() {
    assert_eq!(
        live_path(
            Path::new("doc/product/feature/section.md"),
            &DocsRoot::default()
        ),
        Some(Path::new("product/feature/section.md"))
    );
    for path in [
        "doc",
        "doc/",
        "docs/section.md",
        "product/section.md",
        "/doc/section.md",
    ] {
        assert_eq!(
            live_path(Path::new(path), &DocsRoot::default()),
            None,
            "{path}"
        );
    }
}

fn hosted_context() -> (TempDir, PlanContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let config = HostedConfig::for_tests(root.to_owned());
    let ctx = PlanContext::unloaded(
        root.to_owned(),
        runtime_paths_under(root, root).unwrap(),
        BindInfo::hosted(config.listen, &config),
        Default::default(),
    )
    .unwrap();
    let records = Records::open(
        root,
        &[SchemaPart {
            name: "test_items",
            sql: "CREATE TABLE test_items (
                id INTEGER PRIMARY KEY,
                parent INTEGER REFERENCES test_items(id) DEFERRABLE INITIALLY DEFERRED
            )",
            feature_tables: &[],
        }],
    )
    .unwrap();
    let hosted = Hosted {
        gate: IdentityGate::new(&config, None),
        config: Arc::new(config),
        records: Arc::new(records),
        leases: Default::default(),
    };
    assert!(ctx.hosted.set(hosted).is_ok());
    (dir, ctx)
}

fn room_event(chat: &str) -> CollabEvent {
    CollabEvent {
        feature: "feature".into(),
        actor: None,
        kind: CollabKind::RoomChanged { chat: chat.into() },
    }
}

fn count_items(ctx: &PlanContext) -> i64 {
    Records::of(ctx)
        .unwrap()
        .read(|conn| conn.query_row("SELECT COUNT(*) FROM test_items", [], |row| row.get(0)))
        .unwrap()
}

#[test]
fn test_emit_continues_after_subscriber_panics() {
    let (_dir, ctx) = hosted_context();
    let bus = CollabEvents::of(&ctx);
    let (send, received) = mpsc::channel();
    bus.subscribe(Box::new(|_, _| panic!("subscriber panic")));
    bus.subscribe(Box::new(move |_, _| send.send(()).unwrap()));

    CollabEvents::of(&ctx).emit(&ctx, room_event("room"));
    assert_eq!(received.try_recv(), Ok(()));
}

#[test]
fn test_write_then_emit_suppresses_events_when_write_fails() {
    let (_dir, ctx) = hosted_context();
    let (send, received) = mpsc::channel();
    CollabEvents::of(&ctx).subscribe(Box::new(move |_, _| send.send(()).unwrap()));

    let result = write_then_emit::<()>(&ctx, |tx| {
        tx.execute("INSERT INTO test_items (id) VALUES (?1)", [1])?;
        anyhow::bail!("abort write");
    });

    assert!(result.is_err());
    assert_eq!(received.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(count_items(&ctx), 0);
}

#[test]
fn test_write_then_emit_suppresses_events_when_commit_fails() {
    let (_dir, ctx) = hosted_context();
    let (send, received) = mpsc::channel();
    CollabEvents::of(&ctx).subscribe(Box::new(move |_, _| send.send(()).unwrap()));

    let result = write_then_emit(&ctx, |tx| {
        tx.execute(
            "INSERT INTO test_items (id, parent) VALUES (?1, ?2)",
            [1, 2],
        )?;
        Ok(((), vec![room_event("room")]))
    });

    assert_eq!(result.unwrap_err().to_string(), "commit records write");
    assert_eq!(received.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(count_items(&ctx), 0);
}

#[test]
fn test_write_then_emit_dispatches_in_order_after_records_unlock() {
    let (send, received) = mpsc::channel();
    let (done, completed) = mpsc::channel();
    // A deadline turns a non-reentrant records lock regression into a test failure.
    let worker = thread::spawn(move || {
        let (_dir, ctx) = hosted_context();
        CollabEvents::of(&ctx).subscribe(Box::new(move |ctx, event| {
            if let CollabKind::RoomChanged { chat } = &event.kind {
                send.send((chat.clone(), count_items(ctx), thread::current().id()))
                    .unwrap();
            }
        }));
        let result = write_then_emit(&ctx, |tx| {
            let inserted = tx.execute("INSERT INTO test_items (id) VALUES (?1)", [1])?;
            Ok((inserted, vec![room_event("first"), room_event("second")]))
        });
        done.send(result).unwrap();
    });

    let inserted = completed
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert_eq!(inserted, 1);
    let emitter = worker.thread().id();
    worker.join().unwrap();
    assert_eq!(
        received.into_iter().collect::<Vec<_>>(),
        [
            ("first".to_owned(), 1, emitter),
            ("second".to_owned(), 1, emitter),
        ]
    );
}

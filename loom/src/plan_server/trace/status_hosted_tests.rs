//! Hosted ledger saves: a text built from a ledger read must not overwrite a ledger a locked
//! writer (the sort, the CLI) replaced since, even while a live document holds the older text.

use std::fs;
use std::path::Path;

use serde_json::json;

use crate::plan_server::context::PlanContext;
use crate::plan_server::files::save::{save_gated, SaveOutcome, SaveRefusal, SaveRequest};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::{BrowserId, ConnId};
use crate::plan_server::live::docs::Peer;
use crate::plan_server::tests::support::{post_as, serve_hosted_with, skip, status};
use crate::plan_server::RunningServer;
use crate::planning::findings::write::set_statuses;
use crate::planning::findings::{parse, FindingStatus};
use crate::planning::project::Project;
use crate::planning::sections::normalized_hash;

const REL: &str = "plans/alpha/findings.md";
const TEXT: &str = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n\n\
                    ## F-2 Other\n\nStatus: open\n\nFix the other.\n";

/// A hosted server whose ledger is open as a live document, so the live text is `TEXT`.
fn hosted_with_open_ledger() -> RunningServer {
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let root = server.ctx.root().to_path_buf();
    fs::create_dir_all(root.join("doc/plans/alpha")).unwrap();
    fs::write(root.join("doc").join(REL), TEXT).unwrap();
    *server.ctx.project_mut() = Project::load(&root).unwrap();
    let live = server.ctx.services().live().unwrap();
    let peer = Peer {
        conn: ConnId(7),
        person: PersonId("ada".into()),
    };
    live.docs.open(&peer, REL).unwrap();
    server
}

/// A locked writer closes F-2 on disk, as the sort's result file does.
fn close_f2_on_disk(root: &Path) -> String {
    let status = FindingStatus::Closed("Done (src/a.rs:1)".into());
    set_statuses(root, "alpha", &["F-2".into()], &status, "claude").unwrap();
    disk_of(root)
}

#[test]
#[serial_test::serial]
fn hosted_gated_save_refuses_text_built_before_a_disk_write() {
    if skip("hosted_gated_save_refuses_text_built_before_a_disk_write") {
        return;
    }
    let server = hosted_with_open_ledger();
    let sorted = close_f2_on_disk(server.ctx.root());
    // The route read TEXT before the writer ran and built this text from it.
    let built = TEXT.replace("Rename the flag.", "Renamed.");
    let save = SaveRequest {
        path: REL,
        text: &built,
        opened_hash: &normalized_hash(TEXT),
        force: false,
    };
    let outcome = save_gated(&server.ctx, &BrowserId::mint().unwrap(), save);
    let after = disk_of(server.ctx.root());
    server.stop().unwrap();
    match outcome {
        Ok(SaveOutcome::Conflict { current_hash, .. }) => {
            assert_eq!(current_hash, normalized_hash(&sorted));
        }
        other => panic!("expected a conflict, got {other:?}"),
    }
    assert_eq!(after, sorted, "the stale text overwrote the sorted ledger");
}

#[test]
#[serial_test::serial]
fn hosted_status_with_the_pre_write_hash_conflicts_and_keeps_the_closure() {
    if skip("hosted_status_with_the_pre_write_hash_conflicts_and_keeps_the_closure") {
        return;
    }
    let server = hosted_with_open_ledger();
    let sorted = close_f2_on_disk(server.ctx.root());
    let body = json!({
        "feature": "alpha", "id": "F-1", "hash": normalized_hash(TEXT),
        "status": {"kind": "dropped", "detail": "noise"},
    });
    let response = post_as(
        &server,
        "ada",
        "/api/findings/status",
        "application/json",
        &body.to_string(),
    );
    let after = disk_of(server.ctx.root());
    server.stop().unwrap();
    assert_eq!(status(&response), 409, "{response}");
    assert_eq!(after, sorted);
    let ledger = parse(&after);
    assert!(matches!(
        ledger.findings[1].status,
        FindingStatus::Closed(_)
    ));
    assert_eq!(ledger.findings[1].decided_by.as_deref(), Some("claude"));
}

#[test]
fn a_gated_save_is_refused_while_the_server_is_stopping() {
    let dir = tempfile::tempdir().unwrap();
    super::route_tests::put(dir.path(), "doc/product/alpha/index.md", "# Alpha\n");
    super::route_tests::put(dir.path(), "doc/plans/alpha/findings.md", TEXT);
    let ctx = PlanContext::for_test(dir.path());
    ctx.shutdown().mark_stopping();
    let save = SaveRequest {
        path: REL,
        text: "# Findings\n",
        opened_hash: &normalized_hash(TEXT),
        force: false,
    };
    let outcome = save_gated(&ctx, &BrowserId::mint().unwrap(), save);
    assert!(
        matches!(outcome, Err(SaveRefusal::Authoring(_))),
        "{outcome:?}"
    );
    assert_eq!(disk_of(dir.path()), TEXT);
}

fn disk_of(root: &Path) -> String {
    fs::read_to_string(root.join("doc").join(REL)).unwrap()
}

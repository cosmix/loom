//! Contract `move-pins-and-is-all-or-nothing`: `POST /api/findings/move` writes every id or
//! none and pins what it moves, `POST /api/findings/group` renames, regrades and pins a group,
//! a drop needs no reason and a reopen pins (common.md D10).

use std::path::Path;
use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::group_route::group_route;
use super::move_route::move_route;
use super::route_tests::put;
use super::status_route::status_route;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, ApiResponse, QueryParams};
use crate::planning::findings::{parse, Finding, FindingStatus, Importance};
use crate::planning::sections::normalized_hash;
use crate::web_server::http::parse_head;

const LEDGER: &str = "doc/plans/alpha/findings.md";

const TEXT: &str = "# Findings

## G-1 First group

Importance: normal

The first group.

## G-2 Second group

Importance: normal

The second group.

## F-1 Entry one

Status: open

Text one.

## F-2 Entry two

Status: open

Text two.

## F-3 Entry three

Status: open

Text three.
";

/// The feature alpha and its ledger, served by a solo context.
pub(super) fn alpha() -> (TempDir, Arc<PlanContext>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(root, LEDGER, TEXT);
    let ctx = PlanContext::for_test(root);
    (dir, ctx)
}

/// Call `route` in process with `body` as a solo request to `path`.
pub(super) fn call(
    ctx: &Arc<PlanContext>,
    path: &str,
    route: fn(&ApiRequest<'_>) -> ApiResponse,
    body: Value,
) -> (u16, String) {
    let head = format!("POST {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
    let request = ApiRequest {
        ctx,
        head: &parse_head(head.as_bytes()).unwrap().unwrap(),
        person: None,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        sign_out_url: None,
        query: QueryParams::parse(None).unwrap(),
        body: body.to_string().into_bytes(),
    };
    let response = route(&request);
    let text = String::from_utf8_lossy(&response.body).into_owned();
    (response.status, text)
}

pub(super) fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join(LEDGER)).unwrap()
}

fn find<'a>(findings: &'a [Finding], id: &str) -> &'a Finding {
    let found = findings.iter().find(|f| f.id == id);
    found.unwrap_or_else(|| panic!("no entry {id}"))
}

/// Move `ids` to `group` with the hash of the ledger on disk.
fn moved(dir: &TempDir, ctx: &Arc<PlanContext>, ids: &[&str], group: &str) -> (u16, String) {
    let hash = normalized_hash(&read(dir.path()));
    let body = json!({"feature": "alpha", "ids": ids, "hash": hash, "group": group});
    call(ctx, "/api/findings/move", move_route, body)
}

/// Set F-3's status to `status` with the hash of the ledger on disk.
fn status(dir: &TempDir, ctx: &Arc<PlanContext>, status: Value) -> String {
    let hash = normalized_hash(&read(dir.path()));
    let body = json!({"feature": "alpha", "id": "F-3", "hash": hash, "status": status});
    let (code, text) = call(ctx, "/api/findings/status", status_route, body);
    assert_eq!(code, 200, "{text}");
    read(dir.path())
}

#[test]
fn move_pins_and_is_all_or_nothing() {
    let (dir, ctx) = alpha();
    let (code, text) = moved(&dir, &ctx, &["F-1", "F-2"], "G-1");
    assert_eq!(code, 200, "{text}");
    let after = read(dir.path());
    for id in ["F-1", "F-2"] {
        let entry = find(&parse(&after).findings, id).clone();
        assert_eq!(entry.group.as_deref(), Some("G-1"), "{after}");
        assert!(entry.pinned, "{after}");
    }
    let (code, text) = moved(&dir, &ctx, &["F-3", "F-99"], "G-2");
    assert_eq!(code, 400, "{text}");
    assert_eq!(read(dir.path()), after, "a refused move wrote the ledger");
    let (code, text) = moved(&dir, &ctx, &["F-3"], "G-9");
    assert_eq!(code, 400, "{text}");
    assert_eq!(
        read(dir.path()),
        after,
        "a move to no group wrote the ledger"
    );

    let hash = normalized_hash(&after);
    let body = json!({"feature": "alpha", "id": "G-2", "hash": hash, "title": "Renamed",
                      "importance": "low"});
    let (code, text) = call(&ctx, "/api/findings/group", group_route, body);
    assert_eq!(code, 200, "{text}");
    let ledger = parse(&read(dir.path()));
    let group = ledger.groups.iter().find(|g| g.id == "G-2").unwrap();
    assert_eq!(group.title, "Renamed");
    assert_eq!(group.importance, Importance::Low);
    assert!(group.pinned);

    let dropped = status(&dir, &ctx, json!({"kind": "dropped", "detail": ""}));
    let entry = find(&parse(&dropped).findings, "F-3").clone();
    assert_eq!(
        entry.status,
        FindingStatus::Dropped(String::new()),
        "{dropped}"
    );
    assert_eq!(entry.decided_by.as_deref(), Some("you"), "{dropped}");
    let reopened = status(&dir, &ctx, json!({"kind": "open"}));
    let entry = find(&parse(&reopened).findings, "F-3").clone();
    assert_eq!(entry.status, FindingStatus::Open, "{reopened}");
    assert!(entry.pinned, "{reopened}");
    assert_eq!(entry.decided_by, None, "{reopened}");
    let section = &reopened[reopened.find("## F-3").unwrap()..];
    assert!(!section.contains("Decided-by:"), "{reopened}");
}

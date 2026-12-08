//! `POST /api/findings/group`: the importance a pin stores is the one the trace showed.

use serde_json::json;

use super::route_tests::{put, read};
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::planning::findings::{parse, Importance};
use crate::planning::sections::normalized_hash;
use crate::web_server::http::parse_head;

const LEDGER: &str = "doc/plans/alpha/findings.md";

/// G-1 holds a high entry a plan resolves and a low one nothing does.
const TEXT: &str = "# Findings

## G-1 Mixed

Importance: normal

One planned, one open.

## F-1 Planned

Group: G-1
Importance: high
Status: open

Text one.

## F-2 Open

Group: G-1
Importance: low
Status: open

Text two.
";

#[test]
fn a_rename_pins_the_importance_of_the_entries_the_trace_reads_as_open() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(
        root,
        "doc/plans/alpha/PLAN-fix.md",
        "# Fix\n\nResolves: F-1\n",
    );
    put(root, LEDGER, TEXT);
    let ctx = PlanContext::for_test(root);
    let shown = ctx.project().feature("alpha").unwrap().trace.finding_groups[0]
        .group
        .importance;
    assert_eq!(shown, Importance::Low, "the fixture's plan resolves F-1");

    let body = json!({
        "feature": "alpha", "id": "G-1", "hash": normalized_hash(TEXT), "title": "Renamed",
    });
    let head = b"POST /api/findings/group HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let response = super::group_route::group_route(&ApiRequest {
        ctx: &ctx,
        head: &parse_head(head).unwrap().unwrap(),
        person: None,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        sign_out_url: None,
        query: QueryParams::parse(None).unwrap(),
        body: body.to_string().into_bytes(),
    });

    assert_eq!(response.status, 200);
    let ledger = parse(&read(&dir, LEDGER));
    assert_eq!(ledger.groups[0].title, "Renamed");
    assert_eq!(ledger.groups[0].importance, Importance::Low);
}

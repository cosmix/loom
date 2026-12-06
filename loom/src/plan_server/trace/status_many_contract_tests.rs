//! Contracts `bulk-dismiss-is-all-or-nothing` and `bulk-dismiss-refuses-bad-id-lists`:
//! `POST /api/findings/status-many` applies every id to one ledger read and saves once, so a
//! refused batch writes nothing, and it takes only 1 to 200 distinct ids.

use std::path::Path;
use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::route_tests::put;
use super::status_many_route::status_many_route;
use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::planning::sections::normalized_hash;
use crate::web_server::http::parse_head;

const LEDGER: &str = "doc/plans/alpha/findings.md";

/// A ledger of `count` open findings `F-1` to `F-<count>`.
fn ledger(count: usize) -> String {
    let mut text = String::from("# Findings\n");
    for n in 1..=count {
        text.push_str(&format!(
            "\n## F-{n} Flag {n}\n\nAbout: section_01#one\nStatus: open\n\nRename flag {n}.\n"
        ));
    }
    text
}

/// The feature `alpha` (a vision and one section) and its ledger, served by a solo context.
fn alpha(ledger_text: &str) -> (TempDir, Arc<PlanContext>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    put(
        root,
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(
        root,
        "doc/product/alpha/section_01.md",
        "# One\n\n## One\n\nText.\n",
    );
    put(root, LEDGER, ledger_text);
    let ctx = PlanContext::for_test(root);
    (dir, ctx)
}

/// `POST /api/findings/status-many` with `ids` and `hash`, dismissing with the reason `noise`.
fn post(ctx: &Arc<PlanContext>, ids: &[String], hash: &str) -> (u16, String) {
    let body = json!({
        "feature": "alpha",
        "ids": ids,
        "hash": hash,
        "status": { "kind": "dismissed", "detail": "noise" },
    });
    let head = b"POST /api/findings/status-many HTTP/1.1\r\nHost: localhost\r\n\r\n";
    let request = ApiRequest {
        ctx,
        head: &parse_head(head).unwrap().unwrap(),
        person: None,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        sign_out_url: None,
        query: QueryParams::parse(None).unwrap(),
        body: body.to_string().into_bytes(),
    };
    let response = status_many_route(&request);
    let text = String::from_utf8_lossy(&response.body).into_owned();
    (response.status, text)
}

fn ids(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn read(root: &Path) -> String {
    std::fs::read_to_string(root.join(LEDGER)).unwrap()
}

/// The `Status:` line of the entry `id` in `text`.
fn status_line(text: &str, id: &str) -> Option<String> {
    let heading = format!("## {id} ");
    let entry = text.split("\n## ").find_map(|part| {
        format!("## {part}")
            .starts_with(&heading)
            .then(|| part.to_owned())
    })?;
    let line = entry.lines().find(|line| line.starts_with("Status:"))?;
    Some(line.to_owned())
}

#[test]
fn bulk_dismissal_writes_every_id_or_none() {
    let (dir, ctx) = alpha(&ledger(3));
    let (code, body) = post(&ctx, &ids(&["F-1", "F-2"]), &normalized_hash(&ledger(3)));
    assert_eq!(code, 200, "{body}");
    let saved: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(saved["result"], "saved", "{body}");
    let after = read(dir.path());
    for id in ["F-1", "F-2"] {
        let line = status_line(&after, id);
        assert_eq!(line.as_deref(), Some("Status: dismissed: noise"), "{after}");
    }
    assert_eq!(
        status_line(&after, "F-3").as_deref(),
        Some("Status: open"),
        "{after}"
    );

    let (code, body) = post(&ctx, &ids(&["F-3", "F-99"]), &normalized_hash(&after));
    assert_eq!(code, 400, "{body}");
    assert_eq!(read(dir.path()), after, "a refused batch wrote the ledger");
}

#[test]
fn bulk_dismissal_refuses_duplicate_empty_and_oversized_id_lists() {
    // 201 entries, so the oversized list names only findings the ledger holds.
    let text = ledger(201);
    let (dir, ctx) = alpha(&text);
    let hash = normalized_hash(&text);
    let every: Vec<String> = (1..=201).map(|n| format!("F-{n}")).collect();
    let cases = [
        ("duplicate", ids(&["F-1", "F-1"])),
        ("empty", Vec::new()),
        ("201 ids", every),
    ];
    for (case, list) in cases {
        let (code, body) = post(&ctx, &list, &hash);
        assert_eq!(code, 400, "{case}: {body}");
        assert_eq!(read(dir.path()), text, "{case} wrote the ledger");
    }
}

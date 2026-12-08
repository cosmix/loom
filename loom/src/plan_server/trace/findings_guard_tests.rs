//! The guards of the findings routes (common.md D10): a drop acts on open entries only, a stale
//! hash writes nothing, a group has a size and a summary cap, a new group is pinned and graded
//! from its entries, a viewer is refused, and a person never takes the sort's name.

use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;

use super::group_route::group_route;
use super::move_contract_tests::{alpha, call, read};
use super::move_route::move_route;
use super::route_tests::{demo, put, read as read_file};
use super::status_many_route::status_many_route;
use super::status_route::{person_name, status_route};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::tests::support::{
    bootstrap, get, json_body, post_as, post_json, serve, serve_hosted_with, skip, status,
};
use crate::planning::findings::{parse, FindingStatus, Importance, MAX_GROUP_MEMBERS};
use crate::planning::sections::normalized_hash;

const LEDGER: &str = "doc/plans/alpha/findings.md";

const MIXED: &str = "# Findings

## F-1 Open entry

Status: open

Text one.

## F-2 Closed entry

Status: closed: Fixed (src/a.rs:1)
Decided-by: claude

Text two.

## F-3 Dropped entry

Status: dropped: noise
Decided-by: you

Text three.

## F-4 Duplicate entry

Status: duplicate of F-1
Decided-by: claude

Text four.
";

/// A solo context serving feature alpha with `ledger`.
fn served(ledger: &str) -> (TempDir, Arc<PlanContext>) {
    let dir = tempfile::tempdir().unwrap();
    put(
        dir.path(),
        "doc/product/alpha/index.md",
        "# Alpha\n\nA feature.\n",
    );
    put(dir.path(), LEDGER, ledger);
    let ctx = PlanContext::for_test(dir.path());
    (dir, ctx)
}

fn drop_body(ids: &[&str], hash: &str) -> Value {
    let status = json!({"kind": "dropped", "detail": "stale"});
    json!({"feature": "alpha", "ids": ids, "hash": hash, "status": status})
}

#[test]
fn a_drop_refuses_an_entry_that_is_not_open_and_writes_nothing() {
    let (dir, ctx) = served(MIXED);
    let hash = normalized_hash(MIXED);
    for id in ["F-2", "F-3", "F-4"] {
        let body = json!({
            "feature": "alpha", "id": id, "hash": hash,
            "status": {"kind": "dropped", "detail": "overwrite"},
        });
        let (code, text) = call(&ctx, "/api/findings/status", status_route, body);
        assert_eq!(code, 400, "{id}: {text}");
        assert!(text.contains("not open"), "{id}: {text}");
        assert_eq!(read(dir.path()), MIXED, "{id} was overwritten");
    }
    let body = json!({
        "feature": "alpha", "id": "F-1", "hash": hash,
        "status": {"kind": "dropped", "detail": "noise"},
    });
    let (code, text) = call(&ctx, "/api/findings/status", status_route, body);
    assert_eq!(code, 200, "{text}");
}

#[test]
fn a_bulk_drop_with_one_closed_entry_is_refused_whole() {
    let (dir, ctx) = served(MIXED);
    let body = drop_body(&["F-1", "F-2"], &normalized_hash(MIXED));
    let (code, text) = call(&ctx, "/api/findings/status-many", status_many_route, body);
    assert_eq!(code, 400, "{text}");
    assert_eq!(
        read(dir.path()),
        MIXED,
        "F-1 was dropped by a refused batch"
    );
}

#[test]
fn a_reopen_still_acts_on_a_closed_entry() {
    let (dir, ctx) = served(MIXED);
    let body = json!({
        "feature": "alpha", "ids": ["F-2", "F-3"], "hash": normalized_hash(MIXED),
        "status": {"kind": "open"},
    });
    let (code, text) = call(&ctx, "/api/findings/status-many", status_many_route, body);
    assert_eq!(code, 200, "{text}");
    let after = parse(&read(dir.path()));
    assert!(after.findings[1].status.is_open() && after.findings[1].pinned);
    assert_eq!(after.findings[2].status, FindingStatus::Open);
}

#[test]
fn move_and_group_conflict_on_a_stale_hash_and_write_nothing() {
    let (dir, ctx) = alpha();
    let before = read(dir.path());
    let stale = normalized_hash("# an older ledger\n");
    let moving = json!({"feature": "alpha", "ids": ["F-1"], "hash": stale, "group": "G-1"});
    let (code, text) = call(&ctx, "/api/findings/move", move_route, moving);
    assert_eq!(code, 409, "{text}");
    let regroup = json!({"feature": "alpha", "id": "G-1", "hash": stale, "title": "Renamed"});
    let (code, text) = call(&ctx, "/api/findings/group", group_route, regroup);
    assert_eq!(code, 409, "{text}");
    assert_eq!(read(dir.path()), before);
}

/// `members` entries in G-1 and one ungrouped `F-900`.
fn full_group(members: usize) -> String {
    let mut text = String::from("# Findings\n\n## G-1 Crowd\n\nImportance: normal\n\nMany.\n");
    for n in 1..=members {
        text.push_str(&format!(
            "\n## F-{n} Member {n}\n\nGroup: G-1\nStatus: open\n\nText.\n"
        ));
    }
    text.push_str("\n## F-900 Outsider\n\nStatus: open\n\nText.\n");
    text
}

#[test]
fn a_move_that_overfills_a_group_is_refused_and_writes_nothing() {
    let (dir, ctx) = served(&full_group(MAX_GROUP_MEMBERS));
    let before = read(dir.path());
    let body = json!({
        "feature": "alpha", "ids": ["F-900"], "hash": normalized_hash(&before), "group": "G-1",
    });
    let (code, text) = call(&ctx, "/api/findings/move", move_route, body);
    assert_eq!(code, 400, "{text}");
    assert!(text.contains("at most"), "{text}");
    assert_eq!(read(dir.path()), before);
}

#[test]
fn a_move_that_fills_a_group_exactly_is_accepted() {
    let (dir, ctx) = served(&full_group(MAX_GROUP_MEMBERS - 1));
    let body = json!({
        "feature": "alpha", "ids": ["F-900"], "hash": normalized_hash(&read(dir.path())),
        "group": "G-1",
    });
    let (code, text) = call(&ctx, "/api/findings/move", move_route, body);
    assert_eq!(code, 200, "{text}");
}

#[test]
fn a_new_group_is_pinned_and_takes_the_highest_importance_of_its_entries() {
    let ledger = "# Findings

## F-1 Low one

Importance: low
Status: open

Text.

## F-2 High one

Importance: high
Status: open

Text.

## F-3 Stays

Importance: normal
Status: open

Text.
";
    let (dir, ctx) = served(ledger);
    let body = json!({
        "feature": "alpha", "ids": ["F-1", "F-2"], "hash": normalized_hash(ledger),
        "group": "new", "title": "  Fresh\ngroup ",
    });
    let (code, text) = call(&ctx, "/api/findings/move", move_route, body);
    assert_eq!(code, 200, "{text}");
    let after = parse(&read(dir.path()));
    assert_eq!(after.groups.len(), 1);
    let group = &after.groups[0];
    assert_eq!(group.title, "Fresh group");
    assert!(group.pinned);
    assert_eq!(group.importance, Importance::High);
    for found in &after.findings[..2] {
        assert_eq!(found.group.as_deref(), Some(group.id.as_str()));
        assert!(found.pinned);
    }
    assert_eq!(after.findings[2].group, None);
}

#[test]
fn a_title_goes_with_a_new_group_and_only_with_one() {
    let (dir, ctx) = alpha();
    let before = read(dir.path());
    let hash = normalized_hash(&before);
    let cases = [
        json!({"group": "G-1", "title": "Named"}),
        json!({"group": "new"}),
        json!({"group": "new", "title": "  \n "}),
    ];
    for case in cases {
        let mut body = json!({"feature": "alpha", "ids": ["F-1"], "hash": hash});
        body.as_object_mut()
            .unwrap()
            .extend(case.as_object().unwrap().clone());
        let (code, text) = call(&ctx, "/api/findings/move", move_route, body);
        assert_eq!(code, 400, "{case}: {text}");
        assert_eq!(read(dir.path()), before, "{case}");
    }
}

#[test]
fn a_hosted_viewer_cannot_move_or_regroup() {
    if skip("a_hosted_viewer_cannot_move_or_regroup") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let ledger = server.ctx.root().join(LEDGER);
    std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    let text = "# Findings\n\n## G-1 Group\n\nImportance: normal\n\nSummary.\n\n\
                ## F-1 Entry\n\nStatus: open\n\nText.\n";
    std::fs::write(&ledger, text).unwrap();
    let hash = normalized_hash(text);
    let moving = json!({"feature": "alpha", "ids": ["F-1"], "hash": hash, "group": "G-1"});
    let regroup = json!({"feature": "alpha", "id": "G-1", "hash": hash, "title": "Renamed"});
    let post = |person: &str, path: &str, body: &Value| {
        post_as(&server, person, path, "application/json", &body.to_string())
    };
    let viewer = [
        post("carol", "/api/findings/move", &moving),
        post("carol", "/api/findings/group", &regroup),
    ];
    let after = std::fs::read_to_string(&ledger).unwrap();
    server.stop().unwrap();
    for response in &viewer {
        assert_eq!(status(response), 403, "{response}");
        assert_eq!(json_body(response)["error"], "forbidden_role");
    }
    assert_eq!(after, text, "a refused viewer wrote the ledger");
}

#[test]
fn a_group_summary_has_a_length_cap() {
    let (dir, ctx) = alpha();
    let hash = normalized_hash(&read(dir.path()));
    let edit = |summary: String| {
        let body = json!({"feature": "alpha", "id": "G-1", "hash": hash, "summary": summary});
        call(&ctx, "/api/findings/group", group_route, body)
    };
    let (code, text) = edit("x".repeat(601));
    assert_eq!(code, 400, "{text}");
    assert_eq!(
        normalized_hash(&read(dir.path())),
        hash,
        "a long summary was written"
    );
    let (code, text) = edit("x".repeat(600));
    assert_eq!(code, 200, "{text}");
    assert_eq!(parse(&read(dir.path())).groups[0].summary, "x".repeat(600));
}

#[test]
fn a_person_named_like_the_sort_gets_a_suffix() {
    assert_eq!(person_name("claude"), "claude (person)");
    assert_eq!(person_name("Claude (chat)"), "Claude (chat) (person)");
    assert_eq!(person_name("  CLAUDE"), "  CLAUDE (person)");
    assert_eq!(person_name("Ada Lovelace"), "Ada Lovelace");
}

#[test]
fn a_hosted_person_named_claude_is_recorded_with_the_suffix() {
    if skip("a_hosted_person_named_claude_is_recorded_with_the_suffix") {
        return;
    }
    let server = serve_hosted_with("claude", &[]);
    let ledger = server.ctx.root().join(LEDGER);
    std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    let text = "# Findings\n\n## F-1 Flag\n\nStatus: open\n\nRename the flag.\n";
    std::fs::write(&ledger, text).unwrap();
    let body = json!({
        "feature": "alpha", "id": "F-1", "hash": normalized_hash(text),
        "status": {"kind": "dropped", "detail": "noise"},
    });
    let root = server.ctx.root().to_path_buf();
    *server.ctx.project_mut() = crate::planning::project::Project::load(&root).unwrap();
    let response = post_as(
        &server,
        "claude",
        "/api/findings/status",
        "application/json",
        &body.to_string(),
    );
    let after = std::fs::read_to_string(&ledger).unwrap();
    server.stop().unwrap();
    assert_eq!(status(&response), 200, "{response}");
    assert_eq!(
        parse(&after).findings[0].decided_by.as_deref(),
        Some("claude@example.com (person)"),
        "{after}"
    );
}

#[test]
fn the_trace_ledger_hash_is_the_hash_a_save_compares() {
    if skip("the_trace_ledger_hash_is_the_hash_a_save_compares") {
        return;
    }
    let ledger = "# Findings\n\n## F-1 Flag\n\nStatus: open  \n\nRename the flag.\n";
    let dir = demo(&[("doc/plans/demo/findings.md", ledger)]);
    let server = serve(&dir);
    let cookies = bootstrap(&server);
    let trace = get(&server, "/api/trace/demo", &cookies);
    let doc = get(&server, "/api/doc?path=plans/demo/findings.md", &cookies);
    assert_eq!(status(&trace), 200, "{trace}");
    let hash = json_body(&trace)["ledger_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(json_body(&doc)["hash"], hash, "{doc}");
    let body = json!({
        "feature": "demo", "id": "F-1", "hash": hash,
        "status": {"kind": "dropped", "detail": "noise"},
    });
    let saved = post_json(&server, "/api/findings/status", &cookies, &body.to_string());
    let after = read_file(&dir, "doc/plans/demo/findings.md");
    server.stop().unwrap();
    assert_eq!(status(&saved), 200, "{saved}");
    assert!(after.contains("Status: dropped: noise"), "{after}");
    let none = demo(&[]);
    let bare = serve(&none);
    let bare_trace = get(&bare, "/api/trace/demo", &bootstrap(&bare));
    bare.stop().unwrap();
    assert_eq!(
        json_body(&bare_trace)["ledger_hash"],
        Value::Null,
        "{bare_trace}"
    );
}

use super::*;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::BrowserId;
use crate::plan_server::records::people;
use crate::plan_server::tests::support::{
    get_as, json_body, post_as, serve_hosted_with, skip, status,
};
use crate::plan_server::RunningServer;
use serde_json::{json, Value};

const DOC: &str = "doc/product/alpha/index.md";

fn start_doc(body: &str) -> Value {
    json!({ "feature": "alpha", "doc_path": DOC, "kind": "document", "anchors": [], "body": body })
}

fn post(server: &RunningServer, who: &str, action: &str, input: Value, expected: u16) -> Value {
    let path = format!("/api/comments/{action}");
    let res = post_as(server, who, &path, "application/json", &input.to_string());
    assert_eq!(
        status(&res),
        expected,
        "{who} {action}: {}",
        json_body(&res)
    );
    let body = json_body(&res);
    if expected == 403 {
        assert_eq!(body["error"], "forbidden_role");
    }
    body
}

#[test]
fn test_write_routes_refuse_insufficient_roles_and_other_authors() {
    if skip("test_write_routes_refuse_insufficient_roles_and_other_authors") {
        return;
    }
    let server = serve_hosted_with(
        "owner",
        &[
            ("author", FeatureRole::Commenter),
            ("commenter", FeatureRole::Commenter),
            ("editor", FeatureRole::Editor),
        ],
    );
    let thread = post(&server, "author", "thread", start_doc("question"), 200)["thread"].clone();
    let tid = &thread["id"];
    let cid = &thread["comments"][0]["id"];
    post(&server, "viewer", "thread", start_doc("new"), 403);
    post(
        &server,
        "viewer",
        "reply",
        json!({"thread":tid, "body":"reply"}),
        403,
    );
    for who in ["viewer", "commenter", "editor", "owner"] {
        post(
            &server,
            who,
            "edit",
            json!({"comment":cid, "body":"edit"}),
            403,
        );
        post(&server, who, "delete", json!({"comment":cid}), 403);
    }
    for action in ["resolve", "reopen"] {
        for who in ["viewer", "commenter"] {
            post(&server, who, action, json!({"thread":tid}), 403);
        }
        post(&server, "author", action, json!({"thread":tid}), 200);
    }
    let sid = seed_suggestion(&server);
    for who in ["viewer", "commenter"] {
        for action in ["suggestion/accept", "suggestion/reject"] {
            post(&server, who, action, json!({"id":sid}), 403);
        }
    }
    server.stop().unwrap();
}

fn seed_suggestion(server: &RunningServer) -> String {
    use anyhow::Context;
    let db = Records::of(&server.ctx).unwrap();
    db.write(|tx| {
        let p = threads::Passage {
            doc_path: DOC.into(),
            version: None,
            anchor: anchor::Anchor {
                quote: "alpha".into(),
                start: 2,
                end: 7,
            },
        };
        let row = threads::NewThread {
            feature: "alpha",
            doc_path: DOC,
            kind: records::ThreadKind::Passage,
            passages: &[p],
            summary_id: None,
            summary_quote: None,
        };
        let (_, comment) = threads::start(
            tx,
            row,
            &PersonId("author".into()),
            FeatureRole::Commenter,
            "try this",
            "now",
        )?;
        suggest::attach(tx, &comment, FeatureRole::Commenter, "alpha", "new")?;
        tx.query_row(
            "SELECT id FROM suggestions WHERE comment = ?1",
            [comment],
            |r| r.get(0),
        )
        .context("read suggestion id")
    })
    .unwrap()
}

#[test]
fn test_lowered_author_loses_own_comment_and_thread_actions() {
    if skip("test_lowered_author_loses_own_comment_and_thread_actions") {
        return;
    }
    let server = serve_hosted_with("owner", &[("author", FeatureRole::Commenter)]);
    let thread = post(&server, "author", "thread", start_doc("question"), 200)["thread"].clone();
    let change = json!({"feature":"alpha", "who":"author", "role":"viewer"});
    let res = post_as(
        &server,
        "owner",
        "/api/roles/set",
        "application/json",
        &change.to_string(),
    );
    assert_eq!(status(&res), 200);
    let comment = &thread["comments"][0]["id"];
    post(
        &server,
        "author",
        "edit",
        json!({"comment":comment, "body":"edit"}),
        403,
    );
    post(&server, "author", "delete", json!({"comment":comment}), 403);
    for action in ["resolve", "reopen"] {
        post(
            &server,
            "author",
            action,
            json!({"thread":thread["id"]}),
            403,
        );
    }
    server.stop().unwrap();
}

#[test]
fn test_post_limits_multibyte_text_and_json_bytes() {
    if skip("test_post_limits_multibyte_text_and_json_bytes") {
        return;
    }
    let server = serve_hosted_with("owner", &[]);
    let limit = "🙂".repeat(10_000);
    let valid = start_doc(&limit);
    let thread = post(&server, "owner", "thread", valid.clone(), 200)["thread"].clone();
    assert_eq!(thread["comments"][0]["body"], limit);
    let long = limit + "🙂";
    post(&server, "owner", "thread", start_doc(&long), 400);
    post(
        &server,
        "owner",
        "reply",
        json!({"thread":thread["id"], "body":long}),
        400,
    );
    post(
        &server,
        "owner",
        "edit",
        json!({"comment":thread["comments"][0]["id"], "body":long}),
        400,
    );
    let mut full = valid.to_string();
    full.extend(std::iter::repeat_n(' ', 65536 - full.len()));
    let send = |body: &str, mime: &str| {
        status(&post_as(
            &server,
            "owner",
            "/api/comments/thread",
            mime,
            body,
        ))
    };
    assert_eq!(send(&full, "application/json"), 200);
    assert_eq!(send(&(full + " "), "application/json"), 413);
    assert_eq!(send("{}", "text/plain"), 415);
    server.stop().unwrap();
}

#[test]
fn test_delete_only_comment_pushes_thread_gone_and_replies_survive_deletion() {
    if skip("test_delete_only_comment_pushes_thread_gone_and_replies_survive_deletion") {
        return;
    }
    let server = serve_hosted_with("owner", &[]);
    let make = || post(&server, "owner", "thread", start_doc("first"), 200)["thread"].clone();
    let first = make();
    let db = Records::of(&server.ctx).unwrap();
    let person = people::get(&db, &PersonId("owner".into()))
        .unwrap()
        .unwrap();
    let mut tab = server.ctx.conn_ctx(BrowserId::mint().unwrap());
    tab.person = Some(Arc::new(person));
    let frames = server.ctx.hub().register(&tab);
    let delete = |t: &Value| {
        post(
            &server,
            "owner",
            "delete",
            json!({"comment":t["comments"][0]["id"]}),
            200,
        )
    };
    assert_eq!(delete(&first), json!({"thread":null}));
    let gone = json!({"type":"comments","event":"thread_gone","feature":"alpha","id":first["id"]});
    assert!(frames
        .try_iter()
        .any(|f| serde_json::from_str::<Value>(&f).unwrap() == gone));
    let second = make();
    post(
        &server,
        "owner",
        "reply",
        json!({"thread":second["id"],"body":"second"}),
        200,
    );
    let kept = delete(&second);
    assert_eq!(kept["thread"]["comments"][0]["body"], "Comment deleted");
    assert_eq!(kept["thread"]["comments"][0]["deleted"], true);
    assert_eq!(kept["thread"]["comments"][1]["body"], "second");
    server.stop().unwrap();
}

#[test]
fn test_document_read_preserves_persisted_removal_at_existing_path() {
    if skip("test_document_read_preserves_persisted_removal_at_existing_path") {
        return;
    }
    let server = serve_hosted_with("owner", &[]);
    let thread =
        post(&server, "owner", "thread", start_doc("before removal"), 200)["thread"].clone();
    let db = Records::of(&server.ctx).unwrap();
    db.write(|tx| {
        tx.execute(
            "UPDATE comment_threads SET placement = 'document_removed' WHERE id = ?1",
            [thread["id"].as_str().unwrap()],
        )
    })
    .unwrap();
    let res = get_as(
        &server,
        "viewer",
        &format!("/api/comments?feature=alpha&doc={DOC}"),
    );
    assert_eq!(status(&res), 200);
    assert_eq!(
        json_body(&res)["threads"][0]["placement"],
        "document_removed"
    );
    assert_eq!(
        status(&get_as(
            &server,
            "viewer",
            &format!("/api/comments?feature=beta&doc={DOC}")
        )),
        404
    );
    let mut wrong = start_doc("wrong owner");
    wrong["feature"] = json!("beta");
    post(&server, "owner", "thread", wrong, 404);
    server.stop().unwrap();
}

#[test]
fn test_standalone_read_and_write_follow_planner_levels() {
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::tests::support::{project, serve_hosted};
    if skip("test_standalone_read_and_write_follow_planner_levels") {
        return;
    }
    let root = project();
    let path = "doc/plans/PLAN-demo.md";
    std::fs::create_dir(root.path().join("doc/plans")).unwrap();
    std::fs::write(root.path().join(path), "# Demo\n").unwrap();
    let mut config = HostedConfig::for_tests(root.path().into());
    config.runtime_dir = Some(root.path().join("runtime"));
    config.superowners = vec!["owner".into()];
    let server = serve_hosted(config);
    let mut input = start_doc("standalone");
    input["feature"] = json!("");
    input["doc_path"] = json!(path);
    post(&server, "viewer", "thread", input.clone(), 403);
    let thread = post(&server, "owner", "thread", input, 200)["thread"].clone();
    let res = get_as(
        &server,
        "viewer",
        &format!("/api/comments?feature=&doc={path}"),
    );
    assert_eq!(status(&res), 200);
    assert_eq!(json_body(&res)["threads"][0]["id"], thread["id"]);
    server.stop().unwrap();
}

#[test]
fn test_start_validates_selection_and_refuses_unknown_fields() {
    if skip("test_start_validates_selection_and_refuses_unknown_fields") {
        return;
    }
    let server = serve_hosted_with("owner", &[]);
    let mut start = start_doc("passage");
    start["kind"] = json!("passage");
    // The quote exists at 2..7, but the submitted range is stale.
    start["anchors"] = json!([{"doc_path":DOC,"quote":"alpha","start":0,"end":5}]);
    post(&server, "owner", "thread", start.clone(), 400);
    start["anchors"][0]["start"] = json!(2);
    start["anchors"][0]["end"] = json!(7);
    start["anchors"][0]["extra"] = json!(true);
    post(&server, "owner", "thread", start, 400);
    let res = get_as(&server, "viewer", "/api/comments?feature=alpha");
    assert_eq!(json_body(&res)["threads"], json!([]));
    server.stop().unwrap();
}

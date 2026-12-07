use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::timeline::SETTLED_SCAN_LIMIT;
use super::{EditCause, VersionId, VersionKind, Versions, PAGE_GROUPS};
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{AuthorSpan, Peer};
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::{
    get_as, json_body, post_as, serve_hosted_with, skip, status,
};
use crate::plan_server::RunningServer;
use crate::test_git::{git, RepoBuilder};

const ALPHA: &str = "product/alpha/index.md";
const PLAN: &str = "plans/alpha/PLAN-restore.md";

fn server(grants: &[(&str, FeatureRole)]) -> RunningServer {
    let server = serve_hosted_with("ada", grants);
    let root = server.ctx.root();
    RepoBuilder::default().no_seed().init_in(root);
    fs::write(root.join(".git/info/exclude"), "runtime/\n").unwrap();
    git(root, &["add", "--", "doc"]);
    git(root, &["commit", "-q", "-m", "history route fixture"]);
    server
}

fn write(server: &RunningServer, path: &str, text: &str) {
    let file = server.ctx.root().join("doc").join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn version(server: &RunningServer, path: &str, text: &str) -> VersionId {
    write(server, path, text);
    let store = Versions::for_tests(server.ctx.root(), Records::of(&server.ctx).unwrap());
    store
        .make(
            Path::new(path),
            VersionKind::Edit {
                cause: EditCause::Pause,
            },
        )
        .unwrap()
        .unwrap()
}

fn restore(server: &RunningServer, person: &str, body: Value) -> String {
    post_as(
        server,
        person,
        "/api/history/restore",
        "application/json",
        &body.to_string(),
    )
}

fn revert_block(server: &RunningServer, from: &VersionId, to: &VersionId, block: Value) -> String {
    restore(
        server,
        "ed",
        json!({
            "path": ALPHA, "version": from.0, "with_errors": false,
            "block": { "to": to.0, "before": block["before"], "after": block["after"] },
        }),
    )
}

fn expect_status(response: &str, expected: u16) -> Value {
    assert_eq!(status(response), expected, "{response}");
    json_body(response)
}

fn open(server: &RunningServer, path: &str, person: &str, conn: u64) {
    expect_status(&get_as(server, person, "/api/server"), 200);
    let live = server.ctx.services().live().unwrap();
    let peer = Peer {
        conn: ConnId(conn),
        person: PersonId(person.into()),
    };
    live.docs.open(&peer, path).unwrap();
}

fn wait_for_doc(server: &RunningServer, path: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while status(&get_as(server, "ada", &format!("/api/doc?path={path}"))) != 200 {
        assert!(Instant::now() < deadline, "discovery did not list {path}");
        thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn test_history_routes_for_viewer_without_grant() {
    if skip("test_history_routes_for_viewer_without_grant") {
        return;
    }
    let server = server(&[]);
    let id = version(&server, ALPHA, "# alpha\n\nprevious\n");
    for route in [
        format!("/api/history?path={ALPHA}"),
        format!("/api/history?path={ALPHA}&group={}", id.0),
        "/api/history/feature?feature=alpha".into(),
        format!("/api/history/compare?path={ALPHA}"),
        format!("/api/history/restore-preview?path={ALPHA}"),
        format!("/api/history/restore-preview?path={ALPHA}&version={}", id.0),
    ] {
        expect_status(&get_as(&server, "vic", &route), 200);
    }
    let response = restore(
        &server,
        "vic",
        json!({
            "path": ALPHA, "version": id.0, "with_errors": true,
        }),
    );
    assert_eq!(expect_status(&response, 403)["error"], "forbidden_role");
    server.stop().unwrap();
}

#[test]
fn test_history_pages_without_repeating_the_cursor() {
    if skip("test_history_pages_without_repeating_the_cursor") {
        return;
    }
    let server = server(&[]);
    for i in 0..=PAGE_GROUPS {
        version(&server, ALPHA, &format!("# alpha\n\nRevision {i}\n"));
    }
    for (route, feature) in [
        (format!("/api/history?path={ALPHA}"), false),
        ("/api/history/feature?feature=alpha".to_owned(), true),
    ] {
        let first = expect_status(&get_as(&server, "vic", &route), 200);
        let entries = first["versions"].as_array().unwrap();
        assert_eq!(entries.len(), PAGE_GROUPS);
        assert_eq!(first["more"], true);
        let row = entries.last().unwrap();
        let cursor = if feature {
            &row["version"]["id"]
        } else {
            &row["id"]
        };
        let next = format!("{route}&before={}", cursor.as_str().unwrap());
        let next = expect_status(&get_as(&server, "vic", &next), 200);
        for row in next["versions"].as_array().unwrap() {
            assert!(!entries.contains(row), "{row}");
        }
        assert!(!next["versions"].as_array().unwrap().is_empty());
        assert_eq!(next["more"], false);
    }
    server.stop().unwrap();
}

fn save_alpha_with_author(
    server: &RunningServer,
    store: &Versions,
    kind: VersionKind,
    text: &str,
    person: &str,
) -> VersionId {
    write(server, ALPHA, text);
    let spans = [AuthorSpan {
        len: text.len(),
        author: Author::Person(PersonId(person.into())),
    }];
    store
        .make_with_spans(Path::new(ALPHA), kind, &spans)
        .unwrap()
        .unwrap()
}

#[test]
fn test_history_filters_include_older_checkpoints_in_a_burst() {
    if skip("test_history_filters_include_older_checkpoints_in_a_burst") {
        return;
    }
    let server = server(&[]);
    let store = Versions::for_tests(server.ctx.root(), Records::of(&server.ctx).unwrap());
    let older = save_alpha_with_author(
        &server,
        &store,
        VersionKind::Edit {
            cause: EditCause::Interval,
        },
        "# alpha\n\nEarlier draft\n",
        "ed",
    );
    let newest = save_alpha_with_author(
        &server,
        &store,
        VersionKind::Edit {
            cause: EditCause::Pause,
        },
        "# alpha\n\nLater draft\n",
        "ada",
    );
    let route = format!("/api/history?path={ALPHA}");
    let get = |route: &str| expect_status(&get_as(&server, "ada", route), 200);
    let unfiltered = get(&route);
    assert_eq!(unfiltered["versions"][0]["id"], newest.0);
    assert_eq!(unfiltered["versions"][0]["checkpoints"], 2);
    for filter in ["person=ed", "kind=edit&person=ed"] {
        let filtered = get(&format!("{route}&{filter}"));
        let entries = filtered["versions"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["id"], older.0);
        assert_eq!(entries[0]["kind"], "edit");
        assert_eq!(entries[0]["checkpoints"], 2);
    }
    server.stop().unwrap();
}

#[test]
fn test_settle_stands_alone_and_resolves_named_comparison() {
    if skip("test_settle_stands_alone_and_resolves_named_comparison") {
        return;
    }
    let server = server(&[]);
    let store = Versions::for_tests(server.ctx.root(), Records::of(&server.ctx).unwrap());
    let settled_text = "# alpha\n\nSettled: 0123456789ab\n";
    let settled = save_alpha_with_author(
        &server,
        &store,
        VersionKind::Settle {
            by: PersonId("ada".into()),
            settled: true,
        },
        settled_text,
        "ed",
    );
    version(&server, ALPHA, "# alpha\n\nLater draft\n");
    let get = |route: &str| expect_status(&get_as(&server, "ada", route), 200);
    let filtered = get(&format!("/api/history?path={ALPHA}&kind=settle&person=ed"));
    assert_eq!(filtered["versions"][0]["id"], settled.0);
    assert_eq!(filtered["versions"][0]["checkpoints"], 1);
    for from in ["settled", &settled.0] {
        let comparison = get(&format!("/api/history/compare?path={ALPHA}&from={from}"));
        assert_eq!(comparison["from"], settled.0);
        assert_eq!(comparison["before"], settled_text);
    }
    server.stop().unwrap();
}

#[test]
fn test_settled_fallback_finds_a_matching_line_in_an_older_checkpoint() {
    if skip("test_settled_fallback_finds_a_matching_line_in_an_older_checkpoint") {
        return;
    }
    let server = server(&[]);
    let store = Versions::for_tests(server.ctx.root(), Records::of(&server.ctx).unwrap());
    let settled_text = "# alpha\n\nSettled: 0123456789ab\n";
    write(&server, ALPHA, settled_text);
    let marked = store
        .make(
            Path::new(ALPHA),
            VersionKind::Edit {
                cause: EditCause::Interval,
            },
        )
        .unwrap()
        .unwrap();
    version(&server, ALPHA, "# alpha\n\nSettled: ba9876543210\n");
    write(
        &server,
        ALPHA,
        "# alpha\n\nSettled: 0123456789ab\n\nCurrent text\n",
    );
    let route = format!("/api/history/compare?path={ALPHA}&from=settled");
    let comparison = expect_status(&get_as(&server, "ada", &route), 200);
    assert_eq!(comparison["from"], marked.0);
    assert_eq!(comparison["before"], settled_text);
    server.stop().unwrap();
}

#[test]
fn test_settled_fallback_uses_the_start_of_the_latest_matching_run() {
    if skip("test_settled_fallback_uses_the_start_of_the_latest_matching_run") {
        return;
    }
    let server = server(&[]);
    let mark = "# alpha\n\nSettled: 0123456789ab\n";
    version(&server, ALPHA, &format!("{mark}\nPrevious settle\n"));
    version(&server, ALPHA, "# alpha\n\nMark removed\n");
    let settled = version(&server, ALPHA, mark);
    version(&server, ALPHA, &format!("{mark}\nFirst edit\n"));
    let current = format!("{mark}\nSecond edit\n");
    version(&server, ALPHA, &current);

    let route = format!("/api/history/compare?path={ALPHA}&from=settled");
    let comparison = expect_status(&get_as(&server, "ada", &route), 200);
    assert_eq!(comparison["from"], settled.0);
    assert_eq!(comparison["before"], mark);
    assert_eq!(comparison["after"], current);
    assert!(!comparison["passages"].as_array().unwrap().is_empty());
    server.stop().unwrap();
}

#[test]
fn test_settled_fallback_refuses_a_run_beyond_the_blob_limit() {
    if skip("test_settled_fallback_refuses_a_run_beyond_the_blob_limit") {
        return;
    }
    let server = server(&[]);
    for edit in 0..=SETTLED_SCAN_LIMIT {
        version(
            &server,
            ALPHA,
            &format!("# alpha\n\nSettled: 0123456789ab\n\nEdit {edit}\n"),
        );
    }
    let route = format!("/api/history/compare?path={ALPHA}&from=settled");
    let response = expect_status(&get_as(&server, "ada", &route), 404);
    assert_eq!(response["message"], "No settled version.");
    server.stop().unwrap();
}

#[test]
fn test_settled_comparison_prefers_the_commit_that_introduced_the_mark() {
    if skip("test_settled_comparison_prefers_the_commit_that_introduced_the_mark") {
        return;
    }
    let server = server(&[]);
    let root = server.ctx.root();
    let path = format!("doc/{ALPHA}");
    let settled = "# alpha\n\nSettled: 0123456789ab\n";
    let commit = crate::test_git::commit_file(root, &path, settled, "settle alpha");
    crate::test_git::commit_file(
        root,
        &path,
        &format!("{settled}\nCommitted body edit\n"),
        "edit alpha",
    );
    version(&server, ALPHA, "# alpha\n\nMark temporarily removed\n");
    let current = format!("{settled}\nCurrent body edit\n");
    version(&server, ALPHA, &current);

    let route = format!("/api/history/compare?path={ALPHA}&from=settled");
    let comparison = expect_status(&get_as(&server, "ada", &route), 200);
    assert_eq!(comparison["from"], commit);
    assert_eq!(comparison["before"], settled);
    assert_eq!(comparison["after"], current);
    assert!(!comparison["passages"].as_array().unwrap().is_empty());
    server.stop().unwrap();
}

#[test]
fn test_feature_history_pages_a_multi_document_commit_as_one_group() {
    if skip("test_feature_history_pages_a_multi_document_commit_as_one_group") {
        return;
    }
    let server = server(&[]);
    let root = server.ctx.root();
    let initial = git(root, &["rev-parse", "HEAD"]);
    let notes = "product/alpha/notes.md";
    write(&server, ALPHA, "# alpha\n\nBranch revision\n");
    write(&server, notes, "# Notes\n");
    git(root, &["add", "--", "doc/product/alpha"]);
    git(root, &["commit", "-q", "-m", "change two alpha documents"]);
    let commit = git(root, &["rev-parse", "HEAD"]);
    for i in 1..PAGE_GROUPS {
        version(&server, ALPHA, &format!("# alpha\n\nRevision {i}\n"));
    }

    let route = "/api/history/feature?feature=alpha";
    let first = expect_status(&get_as(&server, "ada", route), 200);
    let entries = first["versions"].as_array().unwrap();
    assert_eq!(entries.len(), PAGE_GROUPS + 1);
    assert_eq!(first["more"], true);
    let shared = &entries[PAGE_GROUPS - 1..];
    assert_eq!(shared[0]["path"], ALPHA);
    assert_eq!(shared[1]["path"], notes);
    for entry in shared {
        assert_eq!(entry["version"]["id"], commit);
        assert_eq!(entry["version"]["checkpoints"], 1);
    }
    let cursor = entries.last().unwrap()["version"]["id"].as_str().unwrap();
    let next = expect_status(
        &get_as(&server, "ada", &format!("{route}&before={cursor}")),
        200,
    );
    let older = next["versions"].as_array().unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0]["version"]["id"], initial);
    assert_eq!(next["more"], false);
    server.stop().unwrap();
}

#[test]
fn test_compare_and_restore_refuse_oversized_text() {
    if skip("test_compare_and_restore_refuse_oversized_text") {
        return;
    }
    let server = server(&[]);
    let id = version(&server, ALPHA, "# alpha\n\nprevious\n");
    write(&server, ALPHA, &"x".repeat(MAX_EDIT_BYTES + 1));
    let compare = format!("/api/history/compare?path={ALPHA}&from={}", id.0);
    let comparison = get_as(&server, "vic", &compare);
    assert_eq!(expect_status(&comparison, 413)["error"], "too_large");
    let response = restore(
        &server,
        "ada",
        json!({
            "path": ALPHA, "version": id.0, "with_errors": true,
        }),
    );
    assert_eq!(expect_status(&response, 413)["error"], "too_large");
    server.stop().unwrap();
}

#[test]
fn test_restore_plan_requires_confirmation_for_errors() {
    if skip("test_restore_plan_requires_confirmation_for_errors") {
        return;
    }
    let server = server(&[("ed", FeatureRole::Editor)]);
    let invalid = concat!(
        "# Restore\n\n<!-- loom METADATA -->\n\n",
        "```yaml\nloom: [\n```\n\n<!-- END loom METADATA -->\n",
    );
    let old = version(&server, PLAN, invalid);
    let current = "# Restore\n\nDraft prose.\n";
    write(&server, PLAN, current);
    wait_for_doc(&server, PLAN);
    let preview = format!("/api/history/restore-preview?path={PLAN}&version={}", old.0);
    let response = get_as(&server, "vic", &preview);
    assert_eq!(expect_status(&response, 200)["has_errors"], true);
    let post = |with_errors| {
        restore(
            &server,
            "ed",
            json!({
                "path": PLAN, "version": old.0, "with_errors": with_errors,
            }),
        )
    };
    let file = server.ctx.root().join("doc").join(PLAN);
    assert_eq!(expect_status(&post(false), 422)["error"], "invalid_plan");
    assert_eq!(fs::read_to_string(&file).unwrap(), current);
    let restored = expect_status(&post(true), 200);
    assert_ne!(restored["version"], old.0);
    let group = format!(
        "/api/history?path={PLAN}&group={}",
        restored["version"].as_str().unwrap()
    );
    let history = expect_status(&get_as(&server, "ada", &group), 200);
    assert_eq!(
        history["versions"][0]["restored"],
        json!({"version":old.0,"block":false})
    );
    assert_eq!(fs::read_to_string(file).unwrap(), invalid);
    server.stop().unwrap();
}

#[test]
fn test_restore_block_after_its_range_moves_in_live_text() {
    if skip("test_restore_block_after_its_range_moves_in_live_text") {
        return;
    }
    let server = server(&[("ed", FeatureRole::Editor)]);
    let old = version(&server, ALPHA, "# alpha\n\nalpha beta gamma\n");
    let new = version(&server, ALPHA, "# alpha\n\nalpha BETA gamma\n");
    let route = format!(
        "/api/history/compare?path={ALPHA}&from={}&to={}",
        old.0, new.0
    );
    let compared = expect_status(&get_as(&server, "vic", &route), 200);
    let passage = &compared["passages"][0];
    assert!(passage["before"].is_array() && passage["after"].is_array());
    open(&server, ALPHA, "ed", 701);
    let live = server.ctx.services().live().unwrap();
    let path = Path::new(ALPHA);
    live.docs
        .apply_as(
            path,
            Author::Person(PersonId("ed".into())),
            "# alpha\n\nNEW alpha BETA gamma delta\n",
        )
        .unwrap();
    let revert = |block| revert_block(&server, &old, &new, block);
    let wrong_block = json!({ "before": [0, 0], "after": [0, 0] });
    let wrong = expect_status(&revert(wrong_block), 400);
    assert_eq!(wrong["message"], "No such block.");
    let revert_passage = || revert(passage.clone());
    expect_status(&revert_passage(), 200);
    assert_eq!(
        live.docs.text(path).unwrap(),
        "# alpha\n\nNEW alpha beta gamma delta\n"
    );
    let stale = expect_status(&revert_passage(), 409);
    assert_eq!(
        stale["message"],
        "This passage changed since the comparison."
    );
    server.stop().unwrap();
}

#[test]
fn test_restore_preview_names_open_people_once() {
    if skip("test_restore_preview_names_open_people_once") {
        return;
    }
    let server = server(&[]);
    open(&server, ALPHA, "ada", 701);
    open(&server, ALPHA, "bea", 702);
    open(&server, ALPHA, "bea", 703);
    let route = format!("/api/history/restore-preview?path={ALPHA}");
    let payload = expect_status(&get_as(&server, "vic", &route), 200);
    let people = payload["open_by"].as_array().unwrap();
    assert_eq!(people.len(), 2);
    for (person, id) in people.iter().zip(["ada", "bea"]) {
        assert_eq!(person["id"], id);
        assert_eq!(person["display_name"], format!("{id}@example.com"));
    }
    server.stop().unwrap();
}

#[test]
fn test_restore_recreates_missing_parents_and_refuses_symlinked_parents() {
    if skip("test_restore_recreates_missing_parents_and_refuses_symlinked_parents") {
        return;
    }
    let server = server(&[]);
    let path = "product/alpha/nested/notes.md";
    let old_text = "# Notes\n";
    let old = version(&server, path, old_text);
    let parent = server.ctx.root().join("doc/product/alpha/nested");
    let outside = server.ctx.root().join("outside");
    fs::remove_dir_all(&parent).unwrap();
    fs::create_dir(&outside).unwrap();
    symlink(&outside, &parent).unwrap();
    let post = || {
        restore(
            &server,
            "ada",
            json!({
                "path": path, "version": old.0, "with_errors": false,
            }),
        )
    };
    assert_eq!(expect_status(&post(), 400)["error"], "bad_request");
    assert!(!outside.join("notes.md").exists());
    fs::remove_file(&parent).unwrap();
    expect_status(&post(), 200);
    assert_eq!(
        fs::read_to_string(parent.join("notes.md")).unwrap(),
        old_text
    );
    server.stop().unwrap();
}

#[test]
fn test_current_block_revert_follows_expected_text() {
    if skip("test_current_block_revert_follows_expected_text") {
        return;
    }
    let server = server(&[]);
    let from = version(&server, ALPHA, "# Alpha\n\nKeep this line.\nA red bird.\n");
    write(&server, ALPHA, "# Alpha\n\nKeep this line.\nA blue bird.\n");
    let route = format!("/api/history/compare?path={ALPHA}&from={}", from.0);
    let comparison = expect_status(&get_as(&server, "ada", &route), 200);
    let passage = &comparison["passages"][0];
    let request = json!({"path":ALPHA,"version":from.0,"with_errors":false,
        "block":{"to":"current","before":passage["before"],"after":passage["after"],"expected":"blue"}});
    let submit = || restore(&server, "ada", request.clone());
    let prefix = "# Alpha\n\nAnother person's line.\nKeep this line.\n";
    write(&server, ALPHA, &format!("{prefix}A teal bird.\n"));
    assert_eq!(
        expect_status(&submit(), 409)["message"],
        "This passage changed since the comparison."
    );
    write(&server, ALPHA, &format!("{prefix}A blue bird.\n"));
    let reply = expect_status(&submit(), 200);
    let path = server.ctx.root().join("doc").join(ALPHA);
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        format!("{prefix}A red bird.\n")
    );
    let group = format!(
        "/api/history?path={ALPHA}&group={}",
        reply["version"].as_str().unwrap()
    );
    let history = expect_status(&get_as(&server, "ada", &group), 200);
    assert_eq!(
        history["versions"][0]["restored"],
        json!({"version":from.0,"block":true})
    );
    server.stop().unwrap();
}

#[test]
fn test_restore_rejects_an_invalid_scope_ref_before_writing() {
    if skip("test_restore_rejects_an_invalid_scope_ref_before_writing") {
        return;
    }
    let server = server(&[]);
    let path = format!("plans/PLAN-{}.md", "A".repeat(84));
    let root = server.ctx.root();
    let id = crate::test_git::commit_file(
        root,
        &format!("doc/{path}"),
        "# Original\n",
        "plan with an oversized version ref",
    );
    write(&server, &path, "# Current\n");
    wait_for_doc(&server, &path);
    let store = Versions::for_tests(root, Records::of(&server.ctx).unwrap());
    let docs = &server.ctx.services().live().unwrap().docs;
    let error = store
        .restore(
            docs,
            &PersonId("ada".into()),
            Path::new(&path),
            VersionId(id),
            None,
        )
        .unwrap_err();
    assert_eq!(error.to_string(), "version ref component exceeds 250 bytes");
    assert_eq!(
        fs::read_to_string(root.join("doc").join(path)).unwrap(),
        "# Current\n"
    );
    server.stop().unwrap();
}

// An unreadable historical author outside the requested windows makes accidental
// whole-history reads observable without timing assertions or process-wide tracing.
fn import_branch_history(root: &Path) {
    use std::{io::Write, process::Stdio};
    let mut child = crate::test_stand_in::StandIn::exits_alone(
        crate::test_git::git_command(root)
            .args(["fast-import", "--quiet"])
            .stdin(Stdio::piped()),
    );
    let mut input = child.child().stdin.take().unwrap();
    for n in 0..1100 {
        writeln!(input, "commit refs/heads/main").unwrap();
        input
            .write_all(if n == 500 {
                b"committer \xff"
            } else {
                b"committer Writer"
            })
            .unwrap();
        writeln!(input, " <writer@example.com> {} +0000", 1700000000 + n / 5).unwrap();
        let data = n.to_string();
        writeln!(input, "data {}\n{data}", data.len()).unwrap();
        writeln!(
            input,
            "M 100644 inline doc/{ALPHA}\ndata {}\n{data}\n",
            data.len()
        )
        .unwrap();
    }
    drop(input);
    assert!(child
        .wait_within(std::time::Duration::from_secs(60))
        .success());
}

#[test]
fn test_branch_pages_seek_past_more_than_one_log_batch() {
    use super::Page;
    use crate::{plan_server::records::schema, test_git::TestRepo};
    use std::sync::Arc;
    let repo = TestRepo::builder().no_seed().create();
    let root = repo.path();
    import_branch_history(root);
    let path = Path::new(ALPHA);
    let file = root.join("doc").join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "1099").unwrap();
    let db = tempfile::TempDir::new().unwrap();
    let versions = Versions::for_tests(
        root,
        Arc::new(Records::open(db.path(), &schema::all_parts()).unwrap()),
    );
    let cursor = VersionId(repo.git(&["rev-parse", "HEAD~598"]));
    let edits = Page {
        before: Some(cursor),
        kind: Some(super::KindFilter::Edit),
        person: None,
    };
    assert!(versions.timeline(path, edits).unwrap().is_empty());
    for feature in [false, true] {
        let read = |before: Option<VersionId>| {
            if feature {
                versions.feature_history("alpha", before).unwrap()
            } else {
                let page = Page {
                    before,
                    ..Page::default()
                };
                versions.timeline(path, page).unwrap()
            }
        };
        let first = read(None);
        assert_eq!(first.len(), PAGE_GROUPS);
        let next = read(Some(first.last().unwrap().id.clone()));
        assert_eq!(next.len(), PAGE_GROUPS);
        assert_eq!(next[0].commit.as_ref().unwrap().message, "1049");
        let deep = VersionId(repo.git(&["rev-parse", "HEAD~1050"]));
        let tail = read(Some(deep));
        assert_eq!(tail.len(), 49);
        assert_eq!(tail[0].commit.as_ref().unwrap().message, "48");
        assert_eq!(tail.last().unwrap().commit.as_ref().unwrap().message, "0");
    }
}

fn emit_before_merge(server: &RunningServer, text: &str) {
    let live = server.ctx.services().live().unwrap();
    live.events
        .emit(crate::plan_server::live::docs::LiveEvent::BeforeMerge {
            path: ALPHA.into(),
            text: text.into(),
            spans: vec![AuthorSpan {
                len: text.len(),
                author: Author::Person(PersonId("ed".into())),
            }],
        });
}

fn unix_ms() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    u64::try_from(now.unwrap().as_millis()).unwrap()
}

#[test]
fn test_compare_from_before_merge_resolves_the_capture_time() {
    if skip("test_compare_from_before_merge_resolves_the_capture_time") {
        return;
    }
    let server = server(&[]);
    let before_any = unix_ms() - 1;
    emit_before_merge(&server, "# alpha\n\nfirst merge base\n");
    let first_at = unix_ms();
    thread::sleep(Duration::from_millis(5));
    emit_before_merge(&server, "# alpha\n\nsecond merge base\n");
    let second_at = unix_ms();
    let route = |at: u64| format!("/api/history/compare?path={ALPHA}&from=before_merge:{at}");
    let deadline = Instant::now() + Duration::from_secs(5);
    // Versions are made off the emitting thread, in order: an answer for
    // `second_at` that still names the first base only means the second is not
    // made yet, so wait for the second base itself.
    let second = loop {
        let answer = get_as(&server, "vic", &route(second_at));
        if status(&answer) == 200 {
            let body = expect_status(&answer, 200);
            if body["before"] == "# alpha\n\nsecond merge base\n" {
                break body;
            }
        }
        assert!(
            Instant::now() < deadline,
            "the second BeforeMerge version was not made"
        );
        thread::sleep(Duration::from_millis(25));
    };
    let first = expect_status(&get_as(&server, "vic", &route(first_at)), 200);
    assert_eq!(first["before"], "# alpha\n\nfirst merge base\n");
    assert_ne!(first["from"], second["from"]);
    let none = expect_status(&get_as(&server, "vic", &route(before_any)), 404);
    assert_eq!(none["message"], "No version before that merge.");
    let bad = format!("/api/history/compare?path={ALPHA}&from=before_merge:soon");
    expect_status(&get_as(&server, "vic", &bad), 400);
    let hidden = "/api/history/compare?path=product/nope/index.md&from=before_merge:0";
    expect_status(&get_as(&server, "vic", hidden), 404);
    server.stop().unwrap();
}

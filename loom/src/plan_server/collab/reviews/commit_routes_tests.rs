use super::*;

const BETA: &str = "doc/product/beta/index.md";

#[test]
#[serial_test::serial]
fn test_commit_routes_commit_only_selected_feature_documents() {
    if skip("test_commit_routes_commit_only_selected_feature_documents") {
        return;
    }
    let server = fixture();
    let root = server.ctx.root();
    fs::write(root.join(DOC), "# New scope\n").unwrap();
    fs::write(root.join(BETA), "# New Beta\n").unwrap();
    fs::write(root.join("unrelated.txt"), "Keep staged\n").unwrap();
    git(root, &["add", "--", "unrelated.txt"]);
    let list = "/api/feature/changes?feature=alpha";
    let commit = "/api/feature/commit?feature=alpha";
    let head = git(root, &["rev-parse", "HEAD"]);
    assert_change_access(&server, list, commit);
    check(
        &post(
            &server,
            OWNER,
            commit,
            json!({ "paths": [DOC], "message": "" }),
        ),
        400,
    );
    check(
        &post(
            &server,
            OWNER,
            commit,
            json!({ "paths": [VISION], "message": "Unchanged" }),
        ),
        400,
    );
    check(
        &post(
            &server,
            OWNER,
            commit,
            json!({ "paths": [DOC, BETA], "message": "Both" }),
        ),
        400,
    );
    assert_eq!(git(root, &["rev-parse", "HEAD"]), head);
    assert_commit_isolated(&server, commit);
    server.stop().unwrap();
}

fn assert_change_access(server: &RunningServer, list: &str, commit: &str) {
    check(&get_as(server, "editor", list), 403);
    check(
        &post(
            server,
            "editor",
            commit,
            json!({ "paths": [DOC], "message": "Scope" }),
        ),
        403,
    );
    assert_eq!(
        check(&get_as(server, OWNER, list), 200)["paths"],
        json!([DOC])
    );
}

fn assert_commit_isolated(server: &RunningServer, path: &str) {
    let response = post(
        server,
        OWNER,
        path,
        json!({ "paths": [DOC], "message": "Scope" }),
    );
    let root = server.ctx.root();
    let reply = check(&response, 200);
    assert_eq!(reply["ok"], true, "{response}");
    assert_eq!(reply["commit"], git(root, &["rev-parse", "HEAD"]));
    assert!(reply["output"].is_string());
    assert_eq!(
        git(root, &["show", "-s", "--format=%ae", "HEAD"]),
        "owner@example.com"
    );
    assert_eq!(
        git(root, &["show", "-s", "--format=%ce", "HEAD"]),
        crate::test_git::DEFAULT_EMAIL
    );
    assert_eq!(
        git(root, &["show", "--format=", "--name-only", "HEAD"]),
        DOC
    );
    assert_eq!(git(root, &["diff", "--name-only"]), BETA);
    assert_eq!(
        git(root, &["diff", "--cached", "--name-only"]),
        "unrelated.txt"
    );
}

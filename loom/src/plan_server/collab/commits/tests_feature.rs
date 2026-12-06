use crate::fs::docs_root::DocsRoot;
use std::fs;

use super::{changed_documents, commit_feature_docs, CommitRequest};
use crate::test_git::TestRepo;

const ALPHA: &str = "doc/product/alpha/index.md";
const BETA: &str = "doc/product/beta/index.md";
const PLAN: &str = "doc/plans/alpha/PLAN-next.md";
const AUTHOR: &str = "Ada <ada@loom.invalid>";

fn repo() -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    let hooks = repo.path().join("hooks");
    fs::create_dir(&hooks).unwrap();
    repo.git(&["config", "core.hooksPath", hooks.to_str().unwrap()]);
    repo.commit_file(ALPHA, "# Alpha\n", "alpha");
    repo.commit_file(BETA, "# Beta\n", "beta");
    repo.commit_file("staged.txt", "original\n", "unrelated");
    repo
}

fn request(paths: &[&str]) -> CommitRequest {
    CommitRequest {
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        message: "Update alpha".to_owned(),
    }
}

#[test]
#[serial_test::serial]
fn test_commit_feature_preserves_other_features_and_staged_files() {
    let repo = repo();
    fs::write(repo.path().join(ALPHA), "# New Alpha\n").unwrap();
    fs::write(repo.path().join(BETA), "# New Beta\n").unwrap();
    fs::create_dir_all(repo.path().join("doc/plans/alpha")).unwrap();
    fs::write(repo.path().join(PLAN), "# Next\n").unwrap();
    fs::write(repo.path().join("staged.txt"), "staged change\n").unwrap();
    repo.git(&["add", "--", "staged.txt"]);

    let current = changed_documents(repo.path(), &DocsRoot::default(), "alpha").unwrap();
    let paths: Vec<_> = current.iter().map(|change| change.path.as_str()).collect();
    assert_eq!(paths.len(), 2);
    assert!(paths.contains(&ALPHA) && paths.contains(&PLAN));
    let head = repo.git(&["rev-parse", "HEAD"]);
    let refused = commit_feature_docs(
        repo.path(),
        &DocsRoot::default(),
        "alpha",
        &request(&[ALPHA, BETA]),
        AUTHOR,
    );
    assert!(matches!(refused, Err(response) if response.status == 400));
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);

    let reply = commit_feature_docs(
        repo.path(),
        &DocsRoot::default(),
        "alpha",
        &request(&[ALPHA, PLAN]),
        AUTHOR,
    )
    .unwrap();
    assert!(reply.ok, "{}", reply.output);
    assert_eq!(reply.commit, Some(repo.git(&["rev-parse", "HEAD"])));
    assert_eq!(
        repo.git(&["show", "--format=", "--name-only", "HEAD"]),
        format!("{PLAN}\n{ALPHA}")
    );
    assert_eq!(repo.git(&["diff", "--name-only"]), BETA);
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "staged.txt");
    assert!(
        changed_documents(repo.path(), &DocsRoot::default(), "alpha")
            .unwrap()
            .is_empty()
    );
}

#[test]
#[serial_test::serial]
fn test_commit_feature_refuses_file_replaced_by_directory() {
    let repo = repo();
    let path = repo.path().join(ALPHA);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    fs::write(path.join("unselected.md"), "# Unselected\n").unwrap();
    let refused = commit_feature_docs(
        repo.path(),
        &DocsRoot::default(),
        "alpha",
        &request(&[ALPHA]),
        AUTHOR,
    );
    assert!(matches!(refused, Err(response) if response.status == 400));
    assert!(repo.git(&["diff", "--cached", "--name-only"]).is_empty());
}

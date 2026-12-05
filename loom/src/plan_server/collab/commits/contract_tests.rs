//! Contract `a-settle-commit-names-the-person-as-author-only`: a commit made for a person names
//! them as author through `--author`, keeps the repository's own identity as committer, and
//! falls back to `<person id>@<host>` for a person without an email.

use std::fs;
use std::path::Path;

use super::{commit_as, CommitAuthor};
use crate::plan_server::hosted::identity::person::Person;
use crate::plan_server::hosted::identity::PersonId;
use crate::test_git::{git_checked, TestRepo};

const HOST: &str = "planner.corp.test";

fn git_text(root: &Path, args: &[&str]) -> String {
    String::from_utf8(git_checked(root, args).stdout)
        .expect("git output is UTF-8")
        .trim_end()
        .to_string()
}

fn put(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("a parent directory")).expect("create directories");
    fs::write(path, text).expect("write file");
}

/// A repository whose identity is Env Bot in its local config, with its own empty hooks
/// directory and no signing, holding two committed files.
fn repo() -> TestRepo {
    let repo = TestRepo::builder()
        .identity("Env Bot", "env@example.test")
        .no_seed()
        .create();
    let root = repo.path();
    let hooks = root.join("hooks");
    fs::create_dir(&hooks).expect("create hooks directory");
    git_checked(
        root,
        &[
            "config",
            "core.hooksPath",
            hooks.to_str().expect("UTF-8 path"),
        ],
    );
    git_checked(root, &["config", "commit.gpgsign", "false"]);
    put(root, "doc/a.md", "original\n");
    put(root, "doc/b.md", "original\n");
    git_checked(root, &["add", "--", "doc/a.md", "doc/b.md"]);
    git_checked(root, &["commit", "-q", "-m", "initial"]);
    repo
}

fn person(id: &str, name: &str, email: Option<&str>) -> Person {
    Person {
        id: PersonId(id.to_string()),
        display_name: name.to_string(),
        email: email.map(str::to_string),
        avatar: None,
        groups: Vec::new(),
    }
}

#[test]
#[serial_test::serial]
fn a_settle_commit_names_the_person_as_author_only() {
    let repo = repo();
    let root = repo.path();
    put(root, "doc/a.md", "settled\n");
    put(root, "doc/b.md", "unrelated edit\n");
    let dana = CommitAuthor::of(&person("u-9", "Dana Reyes", Some("dana@corp.test")), HOST);
    let id = commit_as(root, &[Path::new("doc/a.md")], &dana, "Settle section 01")
        .expect("the commit succeeds");
    assert_eq!(
        id,
        git_text(root, &["rev-parse", "HEAD"]),
        "the commit id is HEAD's"
    );
    assert_eq!(
        git_text(root, &["log", "-1", "--format=%an|%ae|%cn|%ce"]),
        "Dana Reyes|dana@corp.test|Env Bot|env@example.test",
        "the person is the author only; the committer stays the repository's identity"
    );
    assert_eq!(
        git_text(root, &["show", "--name-only", "--format=", "HEAD"]),
        "doc/a.md",
        "the commit holds only the named file"
    );

    put(root, "doc/a.md", "settled again\n");
    let no_email = CommitAuthor::of(&person("u-123", "Sam Ito", None), HOST);
    commit_as(root, &[Path::new("doc/a.md")], &no_email, "Settle again").expect("commit");
    assert_eq!(
        git_text(root, &["log", "-1", "--format=%an|%ae|%cn|%ce"]),
        "Sam Ito|u-123@planner.corp.test|Env Bot|env@example.test",
        "a person without an email is <id>@<host>"
    );
}

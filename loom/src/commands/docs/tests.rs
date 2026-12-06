//! Unit tests for `loom docs move`: the rewrites, the refusals the CLI
//! contracts do not cover, and both rollback paths.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::rewrite;
use super::transaction::inject_fault;
use super::{move_docs_root, refuse};
use crate::fs::docs_root::DocsRoot;
use crate::test_git::TestRepo;

const INDEX: &str = "doc/loom/knowledge/INDEX.md";

fn root(name: &str) -> DocsRoot {
    DocsRoot::parse(name).expect("valid root")
}

fn repo_with_tree() -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    repo.commit_file(INDEX, "# Knowledge Index\n", "add knowledge tree");
    repo
}

fn write(repo: &TestRepo, rel: &str, content: &str) {
    let path = repo.path().join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
    std::fs::write(path, content).expect("write file");
}

/// Clears an injected fault even when the test panics.
struct FaultGuard;

impl FaultGuard {
    fn at(point: &str) -> Self {
        inject_fault(Some(point));
        FaultGuard
    }
}

impl Drop for FaultGuard {
    fn drop(&mut self) {
        inject_fault(None);
    }
}

/// Every file below `dir`, relative path to bytes.
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path.strip_prefix(base).expect("under base").to_path_buf();
                out.insert(rel, std::fs::read(&path).expect("read file"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

#[test]
fn prose_roots_rewrite_keeps_other_entries_and_layout() {
    let text = "# retrieval\n[retrieval]\nprose_roots = [\"doc\", \"doc/plans\", \"docs-old\", \"src\"] # roots\nbudget = 3\n";
    let rewritten = rewrite::prose_roots(text, &root("doc"), &root("docs"))
        .expect("parses")
        .expect("changed");
    assert_eq!(
        rewritten,
        "# retrieval\n[retrieval]\nprose_roots = [\"docs\", \"docs/plans\", \"docs-old\", \"src\"] # roots\nbudget = 3\n"
    );
    let unset = "[retrieval]\nbudget = 3\n";
    assert!(rewrite::prose_roots(unset, &root("doc"), &root("docs"))
        .expect("parses")
        .is_none());
    assert!(rewrite::prose_roots("[retrieval\n", &root("doc"), &root("docs")).is_err());
}

#[test]
fn gitignore_rewrite_handles_negation_anchors_and_crlf() {
    let text = "# doc/ comment\r\n!/doc/plans/keep.md\r\n!doc/x\r\ndoc\r\n/doc\r\ndocument/\r\nsrc/doc/\r\ntarget/";
    let rewritten = rewrite::gitignore(text, &root("doc"), &root("docs")).expect("changed");
    assert_eq!(
        rewritten,
        "# doc/ comment\r\n!/docs/plans/keep.md\r\n!docs/x\r\ndocs\r\n/docs\r\ndocument/\r\nsrc/doc/\r\ntarget/"
    );
    assert!(rewrite::gitignore("target/\n", &root("doc"), &root("docs")).is_none());
}

#[test]
fn summary_front_matter_rewrites_of_and_cite_keys_only() {
    let text = "---\nkind: document\nof: doc/plans/PLAN-a.md\nfile: abc\ncites:\n  \"doc/plans/b.md\": \"doc/hash\"\n  \"src/x.rs\": \"h2\"\nmembers: {}\n---\nof: doc/plans/body.md\n";
    let rewritten = rewrite::summary_front(text, &root("doc"), &root("docs")).expect("changed");
    assert_eq!(
        rewritten,
        "---\nkind: document\nof: docs/plans/PLAN-a.md\nfile: abc\ncites:\n  \"docs/plans/b.md\": \"doc/hash\"\n  \"src/x.rs\": \"h2\"\nmembers: {}\n---\nof: doc/plans/body.md\n"
    );
    let quoted = "---\nof: \"doc/a b.md\"\n---\n";
    assert_eq!(
        rewrite::summary_front(quoted, &root("doc"), &root("docs")).expect("changed"),
        "---\nof: \"docs/a b.md\"\n---\n"
    );
}

#[test]
fn guard_refs_rewrite_changes_only_the_knowledge_allowance() {
    let text = "target main abc\nallow doc/loom/knowledge/\nallow doc/other/\n";
    assert_eq!(
        rewrite::guard_refs(text, &root("doc"), &root("docs")).expect("changed"),
        "target main abc\nallow docs/loom/knowledge/\nallow doc/other/\n"
    );
}

#[test]
fn move_into_existing_target_keeps_its_files() {
    let repo = repo_with_tree();
    repo.commit_file("docs/guide.md", "# Guide\n", "add guide");

    let report = move_docs_root(repo.path(), "docs").expect("move");

    assert_eq!(report.to, root("docs"));
    assert!(repo.path().join("docs/guide.md").is_file());
    assert!(repo.path().join("docs/loom/knowledge/INDEX.md").is_file());
    assert!(
        !repo.path().join("doc").exists(),
        "the emptied doc/ is removed"
    );
    assert!(
        report.staging_warning.is_none(),
        "{:?}",
        report.staging_warning
    );
}

#[test]
fn move_rewrites_summaries_and_guard_refs() {
    let repo = repo_with_tree();
    let summary = "---\nkind: document\nof: doc/plans/PLAN-a.md\ncites:\n  \"doc/plans/PLAN-a.md\": \"h\"\n---\n# A\n";
    repo.commit_file("doc/loom/summaries/plans/a.md", summary, "add summary");
    write(
        &repo,
        ".loom/work/target-guard.refs",
        "allow doc/loom/knowledge/\n",
    );

    move_docs_root(repo.path(), "docs").expect("move");

    let moved = std::fs::read_to_string(repo.path().join("docs/loom/summaries/plans/a.md"))
        .expect("summary moved");
    assert!(moved.contains("of: docs/plans/PLAN-a.md"), "{moved}");
    assert!(moved.contains("\"docs/plans/PLAN-a.md\": \"h\""), "{moved}");
    let refs =
        std::fs::read_to_string(repo.path().join(".loom/work/target-guard.refs")).expect("refs");
    assert_eq!(refs, "allow docs/loom/knowledge/\n");
}

#[test]
fn move_refuses_a_plan_in_progress() {
    let repo = repo_with_tree();
    write(
        &repo,
        ".loom/work/config.toml",
        "[plan]\nsource_path = \"doc/plans/PLAN-x.md\"\n",
    );

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(
        format!("{error:#}").contains("plan in progress"),
        "{error:#}"
    );
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
}

#[test]
fn move_refuses_a_running_planner_server() {
    let repo = repo_with_tree();
    let (paths, _) =
        crate::planning::runtime::server_runtime_paths(repo.path()).expect("runtime paths");
    std::fs::create_dir_all(paths.lock.parent().expect("lock dir")).expect("lock dir");
    let held = match crate::plan_server::lock::acquire(&paths.lock).expect("lock") {
        crate::plan_server::lock::Acquired::Held(guard) => guard,
        crate::plan_server::lock::Acquired::Running(_) => panic!("lock already held"),
    };

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");
    drop(held);

    assert!(format!("{error:#}").contains("loom plan"), "{error:#}");
    assert!(repo.path().join(INDEX).is_file());
    assert!(!repo.path().join("docs").exists());
    refuse::check_planner(repo.path()).expect("a released lock does not refuse");
}

#[test]
fn move_refuses_a_worktrees_regular_file() {
    let repo = repo_with_tree();
    write(&repo, ".worktrees/stray", "");

    let error = move_docs_root(repo.path(), "docs").expect_err("refused");

    assert!(format!("{error:#}").contains("worktree"), "{error:#}");
    assert!(repo.path().join(INDEX).is_file());
}

#[test]
fn move_refuses_the_current_root_in_another_case() {
    let repo = repo_with_tree();
    let error = move_docs_root(repo.path(), "DOC").expect_err("refused");
    assert!(format!("{error:#}").contains("letter case"), "{error:#}");
    let error = move_docs_root(repo.path(), "doc").expect_err("refused");
    assert!(format!("{error:#}").contains("already"), "{error:#}");
    let error = move_docs_root(repo.path(), "../x").expect_err("refused");
    assert!(
        format!("{error:#}").contains("invalid docs root"),
        "{error:#}"
    );
}

#[test]
fn failed_entry_rename_puts_moved_entries_back() {
    let repo = repo_with_tree();
    repo.commit_file("doc/plans/PLAN-a.md", "# Plan A\n", "add plan");
    repo.commit_file("docs/guide.md", "# Guide\n", "add guide");
    let before = snapshot(repo.path());

    let error = {
        let _fault = FaultGuard::at("rename:plans");
        move_docs_root(repo.path(), "docs").expect_err("rename fails")
    };

    assert!(format!("{error:#}").contains("put back"), "{error:#}");
    assert!(!repo.path().join("docs/loom").exists(), "loom/ went back");
    let after = snapshot(repo.path());
    let tree = |map: &BTreeMap<PathBuf, Vec<u8>>| {
        map.iter()
            .filter(|(path, _)| !path.starts_with(".git"))
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(tree(&before), tree(&after));
}

#[test]
fn failed_summary_rewrite_restores_files_and_tree() {
    let repo = repo_with_tree();
    repo.commit_file(".gitignore", "doc/plans/DONE-*\ntarget/\n", "ignore");
    repo.commit_file(
        "doc/loom/summaries/plans/a.md",
        "---\nof: doc/plans/PLAN-a.md\n---\n",
        "add summary",
    );
    write(
        &repo,
        ".loom/config.toml",
        "[retrieval]\nprose_roots = [\"doc\", \"src\"]\n",
    );
    let doc_before = snapshot(&repo.path().join("doc"));
    let gitignore = std::fs::read(repo.path().join(".gitignore")).expect("gitignore");
    let config = std::fs::read(repo.path().join(".loom/config.toml")).expect("config");

    let error = {
        let _fault = FaultGuard::at("write:summary");
        move_docs_root(repo.path(), "docs").expect_err("summary write fails")
    };

    let text = format!("{error:#}");
    assert!(
        text.contains("summary step") && text.contains("rolled back"),
        "{text}"
    );
    assert!(!repo.path().join("docs").exists(), "the rename was undone");
    assert_eq!(snapshot(&repo.path().join("doc")), doc_before);
    assert_eq!(
        std::fs::read(repo.path().join(".gitignore")).expect("gitignore"),
        gitignore
    );
    assert_eq!(
        std::fs::read(repo.path().join(".loom/config.toml")).expect("config"),
        config
    );
}

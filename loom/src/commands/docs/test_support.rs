//! Fixtures and fault hooks shared by the `loom docs move` unit tests.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use super::transaction::inject_fault;
use crate::fs::docs_root::DocsRoot;
use crate::test_git::TestRepo;

pub(super) const INDEX: &str = "doc/loom/knowledge/INDEX.md";

pub(super) fn root(name: &str) -> DocsRoot {
    DocsRoot::parse(name).expect("valid root")
}

pub(super) fn repo_with_tree() -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    repo.commit_file(INDEX, "# Knowledge Index\n", "add knowledge tree");
    repo
}

pub(super) fn write(repo: &TestRepo, rel: &str, content: &str) {
    let path = repo.path().join(rel);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
    std::fs::write(path, content).expect("write file");
}

pub(super) fn mode_of(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

/// Clears an injected fault even when the test panics.
pub(super) struct FaultGuard;

impl FaultGuard {
    pub(super) fn at(point: &str) -> Self {
        inject_fault(Some(point));
        FaultGuard
    }
}

impl Drop for FaultGuard {
    fn drop(&mut self) {
        inject_fault(None);
    }
}

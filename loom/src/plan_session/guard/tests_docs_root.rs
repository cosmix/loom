//! The guard's write table under a project whose docs root is `docs`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::tests::payload;
use super::{decide, load_policy, Decision, GuardPolicy};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::sandbox::{write_session_sandbox, SandboxInputs};
use crate::planning::runtime::runtime_paths_under;

fn docs_project() -> Result<(tempfile::TempDir, PathBuf, GuardPolicy)> {
    let temp = tempfile::tempdir()?;
    let base = temp.path().canonicalize()?;
    let root = base.join("project");
    for dir in [".git", "docs/product", "docs/plans", "docs/loom/knowledge"] {
        fs::create_dir_all(root.join(dir))?;
    }
    fs::write(root.join("docs/plans/IN_PROGRESS-PLAN-b.md"), "# b\n")?;
    let home = base.join("home");
    fs::create_dir(&home)?;
    let runtime = runtime_paths_under(&base.join("loomhome"), &root)?;
    let session = SessionDir::new(runtime.sessions.join("authoring"));
    fs::create_dir_all(session.path())?;
    let inputs = SandboxInputs {
        project_root: &root,
        runtime: &runtime,
        session_dir: &session,
        kind: &SessionKind::Authoring,
        loom_bin: Path::new("/opt/loom"),
        home: &home,
        sandbox: true,
    };
    write_session_sandbox(&inputs, &[])?;
    let policy = load_policy(session.path())?;
    Ok((temp, root, policy))
}

fn verdict(policy: &GuardPolicy, path: &Path) -> Decision {
    decide(policy, &payload("Write", path))
}

fn denied(policy: &GuardPolicy, path: &Path, expected: &str) -> bool {
    matches!(verdict(policy, path), Decision::Deny(reason) if reason.contains(expected))
}

#[test]
fn authoring_writes_follow_the_docs_root() -> Result<()> {
    let (_temp, root, policy) = docs_project()?;

    assert_eq!(
        verdict(&policy, &root.join("docs/product/x/index.md")),
        Decision::Defer
    );
    assert_eq!(
        verdict(&policy, &root.join("docs/plans/PLAN-new.md")),
        Decision::Defer
    );
    assert!(denied(
        &policy,
        &root.join("docs/loom/knowledge/x.md"),
        "docs/loom/knowledge is written with `loom knowledge`"
    ));
    assert!(denied(
        &policy,
        &root.join("docs/plans/IN_PROGRESS-PLAN-b.md"),
        "is locked (running plan)"
    ));
    assert!(denied(
        &policy,
        &root.join("doc/product/x/index.md"),
        "is outside the session's write set"
    ));
    Ok(())
}

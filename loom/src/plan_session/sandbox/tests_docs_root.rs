//! The session settings of a project whose docs root is `docs`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde_json::Value;

use super::{write_session_sandbox, SandboxInputs};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::planning::runtime::runtime_paths_under;

fn strings(settings: &Value, pointer: &str) -> Vec<String> {
    let list = settings.pointer(pointer).and_then(Value::as_array);
    let list = list.expect("settings list");
    list.iter()
        .map(|entry| entry.as_str().unwrap().to_owned())
        .collect()
}

/// The project root under `base` and the parsed authoring-session settings written for it.
fn authoring_settings(base: &Path) -> Result<(PathBuf, Value)> {
    let root = base.join("project");
    for dir in [
        "docs/product",
        "docs/plans",
        "docs/loom",
        "docs/notes",
        "src",
    ] {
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

    let files = write_session_sandbox(&inputs, &[])?;

    let settings: Value = serde_json::from_str(&fs::read_to_string(files.settings)?)?;
    Ok((root, settings))
}

#[test]
fn authoring_rules_and_write_lists_name_the_docs_root() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let (root, settings) = authoring_settings(&temp.path().canonicalize()?)?;
    let at = |rel: &str| format!("/{}", root.join(rel).display());
    let allow = strings(&settings, "/permissions/allow");
    assert!(allow.contains(&format!("Edit({}/**)", at("docs/product"))));
    assert!(allow.contains(&format!("Edit({}/**)", at("docs/plans"))));
    assert!(allow.contains(&format!("Edit({}/**)", at("docs/notes"))));
    assert!(!allow.iter().any(|rule| rule.contains("docs/loom")));
    let ask = strings(&settings, "/permissions/ask");
    assert!(ask.contains(&format!("Edit({}/**)", at("docs/loom"))));
    assert!(ask.contains(&format!("Edit({}/**)", at("src"))));
    assert!(!ask.iter().any(|rule| rule.ends_with("/docs/**)")));
    let deny = strings(&settings, "/permissions/deny");
    assert!(deny.contains(&format!("Edit({})", at("docs/plans/IN_PROGRESS-PLAN-b.md"))));
    let deny_write = strings(&settings, "/sandbox/filesystem/denyWrite");
    assert!(deny_write.contains(&root.join("src").display().to_string()));
    assert!(deny_write.contains(
        &root
            .join("docs/plans/IN_PROGRESS-PLAN-b.md")
            .display()
            .to_string()
    ));
    assert!(!deny_write.contains(&root.join("docs").display().to_string()));
    Ok(())
}

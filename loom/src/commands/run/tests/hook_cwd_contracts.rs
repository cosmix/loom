//! Contract for `loom run`'s hook preflight: the run hands the scan the
//! session's starting directory, the repository, so a hook program that reads
//! what it runs from its working directory is refused there, and a literal
//! `cd` to a fixed directory outside every writable root lifts the refusal.

use super::super::confinement::{confinement_findings, RunHost};
use crate::fs::stage_store::serialize_stage_to_markdown;
use crate::fs::work_dir::WorkDir;
use crate::models::stage::Stage;
use crate::sandbox::preflight::{HookFindings, HostFacts};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempfile::TempDir;

/// A work dir holding one stage with the default (confined) sandbox.
fn confined_work_dir(temp: &TempDir) -> WorkDir {
    let work_dir = WorkDir::new(temp.path()).unwrap();
    work_dir.initialize().unwrap();
    let mut stage = Stage::new("Only".to_string(), None);
    stage.id = "only".to_string();
    let stages = work_dir.root().join("stages");
    fs::create_dir_all(&stages).unwrap();
    fs::write(
        stages.join("0-only.md"),
        serialize_stage_to_markdown(&stage).unwrap(),
    )
    .unwrap();
    work_dir
}

/// `home/.claude/settings.json` registering `command` as a Stop hook.
fn write_home_hook(home: &Path, command: &str) {
    let settings = serde_json::json!({ "hooks": { "Stop": [
        { "matcher": "*", "hooks": [{ "type": "command", "command": command }] }
    ] } });
    let dir = home.join(".claude");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("settings.json"), settings.to_string()).unwrap();
}

/// Checks 1-5 on a host whose every fact passes and whose only writable root
/// is the repository; the operator's home settings hold `command`, and `npx`
/// sits on a PATH entry outside every writable root.
fn findings_for_home_hook(command: &str) -> HookFindings {
    let project = TempDir::new().unwrap();
    let work_dir = confined_work_dir(&project);
    let host = TempDir::new().unwrap();
    let hooks_dir = host.path().join("hooks");
    crate::fs::permissions::install_loom_hooks_to(&hooks_dir).unwrap();
    let loom_bin = host.path().join("loom");
    fs::write(&loom_bin, "").unwrap();
    let bin = host.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let npx = bin.join("npx");
    fs::write(&npx, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&npx, fs::Permissions::from_mode(0o755)).unwrap();
    let home = host.path().join("home");
    write_home_hook(&home, command);
    let repo_root = work_dir.project_root().unwrap();
    let path = vec![bin];
    confinement_findings(&RunHost {
        work_dir: work_dir.root(),
        repo_root,
        home: Some(home.as_path()),
        path: &path,
        facts: Ok(HostFacts {
            writable_roots: vec![repo_root.to_path_buf()],
            hooks_dir: Some(hooks_dir),
            loom_bin,
            hook_path: Vec::new(),
            python3: None,
            python_hooks: Vec::new(),
        }),
        accept_unix_socket_risk: false,
    })
    .unwrap()
}

#[test]
fn run_preflight_refuses_session_cwd_resolver() {
    let refused = findings_for_home_hook("npx tool");
    assert_eq!(
        refused.refusals.len(),
        1,
        "`npx` in the stage worktree refuses the run: {refused:?}"
    );
    assert!(
        refused.refusals[0].contains("node_modules/.bin"),
        "the refusal names the cwd file npx runs from: {refused:?}"
    );

    let moved = findings_for_home_hook("cd /opt/tools && npx tool");
    assert!(
        moved.refusals.is_empty(),
        "a literal cd outside every writable root lifts the refusal: {moved:?}"
    );
}

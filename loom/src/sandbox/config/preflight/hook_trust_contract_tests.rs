//! Contracts for the hook preflight's trust split and working-directory rule.
//!
//! Trust comes from the document a hook was read from: an unverifiable hook in
//! the operator's own settings warns, the same hook in the repository's
//! committed settings refuses, and a proven hazard refuses in either. A program
//! that reads what it runs from its working directory is refused while that
//! directory is, or may be, session-writable, unless a literal `cd` to a fixed
//! directory outside every writable root precedes it on a `;` or `&&` path.

use super::hook_commands::{HookDocument, HookTrust};
use super::{hook_documents, scan_hook_registrations, HookFindings, HookScan};
use serde_json::json;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const OPERATOR_LABEL: &str = "operator-home/.claude/settings.json";
const REPOSITORY_LABEL: &str = "repository/.claude/settings.json";

/// A repository and a second writable root (both session-writable), a
/// directory outside every root, a home directory and a PATH directory holding
/// every program the cases name, all under one resolved temp dir.
struct Scene {
    _temp: TempDir,
    repo: PathBuf,
    writable: PathBuf,
    outside: PathBuf,
    home: PathBuf,
    bin: PathBuf,
}

fn executable(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn scene() -> Scene {
    let temp = TempDir::new().unwrap();
    // Resolved: macOS temp dirs sit under the `/var` -> `/private/var` link.
    let base = temp.path().canonicalize().unwrap();
    let [repo, writable, outside, home, bin] =
        ["repo", "writable", "outside", "home", "bin"].map(|name| base.join(name));
    for dir in [&repo, &writable, &outside, &home, &bin] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for name in [
        "watch", "python3", "npx", "bunx", "uvx", "cargo", "make", "env",
    ] {
        executable(&bin.join(name));
    }
    Scene {
        _temp: temp,
        repo,
        writable,
        outside,
        home,
        bin,
    }
}

fn settings(command: &str) -> serde_json::Value {
    json!({ "hooks": { "Stop": [
        { "matcher": "*", "hooks": [{ "type": "command", "command": command }] }
    ] } })
}

fn operator(command: &str) -> HookDocument {
    HookDocument {
        label: OPERATOR_LABEL.to_string(),
        settings: settings(command),
        trust: HookTrust::Operator,
    }
}

fn repository(command: &str) -> HookDocument {
    HookDocument {
        label: REPOSITORY_LABEL.to_string(),
        settings: settings(command),
        trust: HookTrust::Repository,
    }
}

/// The scan a stage session's hooks get: the session starts in the
/// repository, which is a writable root.
fn scan(scene: &Scene, documents: &[HookDocument]) -> HookFindings {
    scan_hook_registrations(&HookScan {
        documents,
        repo_root: &scene.repo,
        home: Some(&scene.home),
        path: &[
            scene.bin.clone(),
            PathBuf::from("/bin"),
            PathBuf::from("/usr/bin"),
        ],
        writable_roots: &[scene.repo.clone(), scene.writable.clone()],
        session_cwd_root: Some(&scene.repo),
    })
}

fn operator_refusals(scene: &Scene, command: &str) -> Vec<String> {
    scan(scene, &[operator(command)]).refusals
}

#[test]
fn operator_hook_unverifiable_warns_not_refuses() {
    let scene = scene();
    for command in [
        "watch -n 1 /usr/bin/true",
        "python3 -c pass",
        "cd /somewhere && /usr/bin/true",
    ] {
        let findings = scan(&scene, &[operator(command)]);
        assert!(
            findings.refusals.is_empty(),
            "an operator hook loom cannot verify must not refuse: {command}: {findings:?}"
        );
        assert_eq!(
            findings.warnings.len(),
            1,
            "an operator hook loom cannot verify gets one warning: {command}: {findings:?}"
        );
        let warning = &findings.warnings[0];
        assert!(
            warning.contains(OPERATOR_LABEL) && warning.contains("unsandboxed"),
            "the warning names the document and that the hook runs unsandboxed: {warning}"
        );
    }
}

#[test]
fn operator_hook_proven_hazard_still_refused() {
    let scene = scene();
    for name in ["hook.sh", "script.sh", "status"] {
        executable(&scene.writable.join(name));
    }
    symlink(scene.writable.join("status"), scene.bin.join("status")).unwrap();
    let writable = scene.writable.display();
    for (command, target) in [
        (format!("cd /somewhere && {writable}/hook.sh"), "hook.sh"),
        (format!("watch -n 1 {writable}/script.sh"), "script.sh"),
        ("status --line".to_string(), "status"),
    ] {
        let refusals = operator_refusals(&scene, &command);
        assert!(
            refusals
                .iter()
                .any(|r| r.contains("session-writable root") && r.contains(target)),
            "a writable-root hit refuses whatever else the command holds: {command}: {refusals:?}"
        );
    }
}

#[test]
fn repository_hook_unverifiable_still_refused() {
    let scene = scene();
    let findings = scan(&scene, &[repository("watch -n 1 /usr/bin/true")]);
    assert!(
        findings
            .refusals
            .iter()
            .any(|r| r.contains("cannot be verified") && r.contains(REPOSITORY_LABEL)),
        "a committed repository hook loom cannot verify still refuses: {findings:?}"
    );
    assert!(
        findings.warnings.is_empty(),
        "the refused repository hook is not also downgraded to a warning: {findings:?}"
    );
}

/// The same hook in the project settings, the local settings no session
/// loads, and the operator's home settings.
fn write_three_documents(scene: &Scene) -> (PathBuf, PathBuf) {
    let body = settings("watch -n 1 /usr/bin/true").to_string();
    let project = scene.repo.join(".claude");
    let home = scene.home.join(".claude");
    for dir in [&project, &home] {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("settings.json"), &body).unwrap();
    }
    std::fs::write(project.join("settings.local.json"), &body).unwrap();
    (project.join("settings.json"), home.join("settings.json"))
}

#[test]
fn hook_trust_follows_document_source() {
    let scene = scene();
    let (project, home) = write_three_documents(&scene);
    let (project, home) = (project.display().to_string(), home.display().to_string());

    let documents = hook_documents(&scene.repo, Some(&scene.home));
    let labels: Vec<&str> = documents.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(documents.len(), 2, "project and home only: {labels:?}");
    for document in &documents {
        let expected = if document.label == project {
            HookTrust::Repository
        } else {
            assert_eq!(document.label, home, "{labels:?}");
            HookTrust::Operator
        };
        assert!(document.trust == expected, "{}", document.label);
    }

    let findings = scan(&scene, &documents);
    assert_eq!(findings.refusals.len(), 1, "{findings:?}");
    assert!(findings.refusals[0].contains(&project), "{findings:?}");
    assert_eq!(findings.warnings.len(), 1, "{findings:?}");
    assert!(findings.warnings[0].contains(&home), "{findings:?}");
    let mut all = findings.refusals.iter().chain(&findings.warnings);
    assert!(
        all.all(|f| !f.contains("settings.local.json")),
        "no session loads the local scope: {findings:?}"
    );
}

#[test]
fn cwd_directed_resolver_in_session_cwd_refused() {
    let scene = scene();
    for (command, program, file) in [
        ("npx tool", "npx", "node_modules/.bin"),
        ("bunx tool", "bunx", "node_modules/.bin"),
        ("uvx tool", "uvx", "uv.toml"),
        ("cargo run", "cargo", "rust-toolchain.toml"),
        ("make all", "make", "Makefile"),
        ("/usr/bin/npx tool", "npx", "node_modules/.bin"),
        ("env npx tool", "npx", "node_modules/.bin"),
    ] {
        let refusals = operator_refusals(&scene, command);
        let named = format!("`{program}`");
        assert!(
            refusals
                .iter()
                .any(|r| r.contains(&named) && r.contains(file)),
            "`{program}` in the session-writable cwd refuses naming {file}: {command}: {refusals:?}"
        );
    }
}

/// Hooks whose program runs where a literal `cd` put it, outside every
/// writable root.
fn moved_out_of_the_writable_cwd() -> [&'static str; 3] {
    [
        "cd /opt/tools && npx tool",
        "cd /opt/tools; cargo run",
        "sh -c 'cd /opt/tools && make'",
    ]
}

/// Hooks whose program still runs where the session can write, or may.
fn still_in_a_writable_cwd(scene: &Scene) -> Vec<String> {
    let sub = scene.writable.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let link = scene.outside.join("tools-link");
    symlink(&sub, &link).unwrap();
    vec![
        format!("cd {} && npx tool", sub.display()),
        "cd sub && npx tool".to_string(),
        "cd \"$DIR\" && npx tool".to_string(),
        "cd /opt/tools || npx tool".to_string(),
        "cd /opt/tools | npx tool".to_string(),
        format!("cd {} && npx tool", link.display()),
    ]
}

#[test]
fn literal_cd_to_a_fixed_directory_moves_the_cwd() {
    let scene = scene();
    for command in moved_out_of_the_writable_cwd() {
        let refusals = operator_refusals(&scene, command);
        assert!(
            refusals.is_empty(),
            "a literal cd outside every writable root moves the cwd: {command}: {refusals:?}"
        );
    }
    for command in still_in_a_writable_cwd(&scene) {
        let refusals = operator_refusals(&scene, &command);
        assert!(
            refusals.iter().any(|r| r.contains("node_modules/.bin")),
            "the program still reads a session-writable cwd: {command}: {refusals:?}"
        );
    }
}

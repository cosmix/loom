//! Hard-linked hook targets, and loom hook registrations read from the
//! project's own settings documents.

use super::*;

#[test]
fn check_5_warns_about_a_hard_linked_hook_without_refusing_it() {
    let scene = scene();
    let hook = scene.outside.join("notify.sh");
    executable(&hook);
    std::fs::hard_link(&hook, scene.outside.join("second-name")).unwrap();

    let findings = scan(&scene, &[document("Stop", &hook.display().to_string())]);

    assert!(findings.refusals.is_empty(), "{findings:?}");
    assert_eq!(findings.warnings.len(), 1, "{findings:?}");
    assert!(
        findings.warnings[0].contains("2 hard links"),
        "{findings:?}"
    );
}

/// A settings file registering one `PreToolUse` hook that runs `script`.
fn register(claude_dir: &Path, name: &str, script: &Path) -> String {
    std::fs::create_dir_all(claude_dir).unwrap();
    let command = format!("/bin/bash {}", script.display());
    let settings = document("PreToolUse", &command).settings.to_string();
    let path = claude_dir.join(name);
    std::fs::write(&path, settings).unwrap();
    path.display().to_string()
}

#[test]
fn a_loom_hook_registration_resolving_inside_the_repository_is_refused() {
    let scene = scene();
    let in_repo = scene.repo.join("loom-hooks").join("loom-relay-stop.sh");
    let installed = scene.outside.join("hooks").join("loom-relay-stop.sh");
    executable(&in_repo);
    executable(&installed);
    let project_dir = scene.repo.join(".claude");
    let project = register(&project_dir, "settings.json", &installed);
    register(&project_dir, "settings.local.json", &in_repo);
    let home = register(
        &scene.temp.path().join(".claude"),
        "settings.json",
        &in_repo,
    );

    let documents = hook_documents(&scene.repo, Some(scene.temp.path()));
    let read: Vec<_> = documents
        .iter()
        .map(|d| (d.label.clone(), d.trust))
        .collect();
    assert_eq!(
        read,
        [
            (project, HookTrust::Repository),
            (home.clone(), HookTrust::Operator)
        ],
        "the local settings file is not read"
    );
    let findings = scan(&scene, &documents);

    assert_eq!(findings.refusals.len(), 1, "{findings:?}");
    let refusal = &findings.refusals[0];
    assert!(refusal.starts_with("loom hook `PreToolUse`"), "{refusal}");
    assert!(refusal.contains(&home), "{refusal}");
    assert!(refusal.contains("inside the repository"), "{refusal}");
}

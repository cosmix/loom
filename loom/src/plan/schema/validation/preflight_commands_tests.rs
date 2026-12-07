use std::fs;

use super::warn;

fn warnings(command: &str) -> Vec<String> {
    let root = tempfile::tempdir().expect("temp dir");
    fs::create_dir(root.path().join("web")).expect("web dir");
    fs::write(root.path().join("web/package.json"), "{}").expect("manifest");
    let mut out = Vec::new();
    warn("s", command, root.path(), &mut out);
    out
}

#[test]
fn bun_in_a_subdirectory_finds_its_manifest() {
    assert!(warnings("cd web && bun run test").is_empty());
    assert!(warnings("bun run --cwd web typecheck").is_empty());
    assert!(warnings("bun run --cwd=web lint").is_empty());
}

#[test]
fn bun_running_a_script_file_needs_no_manifest() {
    assert!(warnings("bun web/node_modules/.bin/markdownlint-cli2 README.md").is_empty());
}

#[test]
fn bun_without_a_manifest_still_warns() {
    assert_eq!(warnings("bun run test").len(), 1);
    assert_eq!(warnings("cd docs && bun run test").len(), 1);
    assert_eq!(warnings("bun run --cwd docs test").len(), 1);
}

use super::{committed_content, completion_scaffold};
use crate::models::stage::Stage;
pub(super) use crate::test_git::git;
use crate::test_git::TestRepo;

// Use public Git operations through a disposable repository; no process cwd or
// environment changes, so these tests can run alongside completion fixtures.
pub(super) fn fixture() -> (tempfile::TempDir, Stage, std::path::PathBuf) {
    let repo = tempfile::TempDir::new().unwrap();
    TestRepo::builder().no_seed().init_in(repo.path());
    git(repo.path(), &["commit", "--allow-empty", "-qm", "seed"]);
    git(
        repo.path(),
        &["worktree", "add", "-b", "loom/api", ".worktrees/api"],
    );
    let checkout = repo.path().join(".worktrees/api");
    let stage = Stage {
        id: "api".into(),
        worktree: Some("api".into()),
        ..Default::default()
    };
    (repo, stage, checkout)
}

pub(super) fn write(root: &std::path::Path, path: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "input").unwrap();
}

pub(super) fn commit(checkout: &std::path::Path, message: &str) {
    git(checkout, &["commit", "-qm", message]);
}

/// Commit `rules` as the checkout's root `.gitignore`.
pub(super) fn ignore(checkout: &std::path::Path, rules: &str) {
    std::fs::write(checkout.join(".gitignore"), rules).unwrap();
    git(checkout, &["add", ".gitignore"]);
    commit(checkout, "ignore generated output");
}

/// The tree is clean and committed, so nothing else refuses it.
#[test]
fn an_open_merge_is_refused_with_the_way_out() {
    let (repo, stage, checkout) = fixture();
    committed_content(&stage, repo.path()).unwrap();
    let head = git(&checkout, &["rev-parse", "HEAD"]);
    let git_dir = git(&checkout, &["rev-parse", "--absolute-git-dir"]);
    std::fs::write(
        std::path::Path::new(&git_dir).join("MERGE_HEAD"),
        head + "\n",
    )
    .unwrap();

    let error = committed_content(&stage, repo.path()).unwrap_err();

    let message = format!("{error:#}");
    assert!(message.contains("a merge is in progress"), "{message}");
    git(&checkout, &["merge", "--quit"]);
    committed_content(&stage, repo.path()).unwrap();
}

#[test]
fn ignored_inputs_and_arbitrary_scaffold_children_are_refused() {
    for path in [
        "required.env",
        ".claude/required-input",
        ".loom/required-input",
        "CLAUDE.md",
        ".loom/work",
        ".mcp.json",
        "apps/api/.bashrc",
        "apps/web/src/ignored.ts",
        "packages/ui/package.json",
        "deps/product-media-kit/tool/input.py",
        "src/node_modules_backup/index.js",
    ] {
        let (repo, stage, checkout) = fixture();
        std::fs::write(repo.path().join(".git/info/exclude"), "*\n").unwrap();
        write(&checkout, path);
        let error = committed_content(&stage, repo.path()).unwrap_err();
        assert!(
            error.to_string().contains("untracked completion input"),
            "{error:#}"
        );
    }
}

#[test]
fn loom_state_is_accepted_without_project_ignore_rules() {
    let (repo, stage, checkout) = fixture();
    for path in [
        ".loom/cache/map",
        ".claude/settings.json",
        ".claude/settings.local.json",
        ".loom/memory-spool.jsonl",
        ".loom/stage-request-spool.jsonl",
        ".loom/telemetry-spool.jsonl",
    ] {
        write(&checkout, path);
    }
    std::fs::write(repo.path().join(".git/info/exclude"), "*\n").unwrap();
    committed_content(&stage, repo.path()).unwrap();
}

#[test]
fn sandbox_mount_remnants_are_accepted_without_changing_commit_identity() {
    let (repo, stage, checkout) = fixture();
    let before = committed_content(&stage, repo.path()).unwrap();
    for name in crate::git::tool_artifacts::NAMES {
        if matches!(name, ".idea" | ".vscode") {
            std::fs::create_dir(checkout.join(name)).unwrap();
        } else {
            std::fs::write(checkout.join(name), "").unwrap();
        }
    }
    assert_eq!(committed_content(&stage, repo.path()).unwrap(), before);
    assert!(crate::git::branch::list_working_tree_changes(&checkout)
        .unwrap()
        .is_empty());
}

#[test]
fn sandbox_lookalikes_and_populated_configs_are_refused() {
    if crate::process::sandbox_probe::skip_unless(
        crate::process::sandbox_probe::unix_socket_bindable(&std::env::temp_dir()),
        "handoff::completion::content::tests::sandbox_lookalikes_and_populated_configs_are_refused",
        "the socket case needs to bind an AF_UNIX listener",
    ) {
        return;
    }
    for path in [
        ".mcp.json",
        ".gitmodules",
        "apps/.bashrc",
        ".vscode/settings.json",
    ] {
        let (repo, stage, checkout) = fixture();
        write(&checkout, path);
        assert!(committed_content(&stage, repo.path()).is_err(), "{path}");
    }
    let (repo, stage, checkout) = fixture();
    std::os::unix::fs::symlink("/dev/null", checkout.join(".bashrc")).unwrap();
    assert!(committed_content(&stage, repo.path()).is_err());
    std::fs::remove_file(checkout.join(".bashrc")).unwrap();
    nix::unistd::mkfifo(&checkout.join(".bashrc"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    assert!(committed_content(&stage, repo.path()).is_err());
    std::fs::remove_file(checkout.join(".bashrc")).unwrap();
    // A socket path must fit `sun_path` (104 bytes on macOS, 108 on Linux);
    // a long scratch TMPDIR, as under the host-job lane, cannot bind one.
    if checkout.join(".bashrc").as_os_str().len() < 104 {
        let _socket = std::os::unix::net::UnixListener::bind(checkout.join(".bashrc")).unwrap();
        assert!(committed_content(&stage, repo.path()).is_err());
    }
}

#[test]
fn declared_empty_mount_directories_are_inputs() {
    let (repo, mut stage, checkout) = fixture();
    stage.files.push(".vscode".into());
    std::fs::create_dir(checkout.join(".vscode")).unwrap();
    assert!(committed_content(&stage, repo.path()).is_err());
}

#[test]
fn committed_protected_configs_and_editor_directories_are_accepted() {
    let (repo, stage, checkout) = fixture();
    write(&checkout, ".mcp.json");
    write(&checkout, ".vscode/settings.json");
    git(&checkout, &["add", ".mcp.json", ".vscode/settings.json"]);
    commit(&checkout, "configs");
    committed_content(&stage, repo.path()).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn sandbox_null_device_preserves_declared_input_precedence() {
    use std::process::Command;
    const ROOT_ENV: &str = "LOOM_TEST_COMPLETION_NULL_ROOT";
    if let Some(root) = std::env::var_os(ROOT_ENV) {
        assert_null_mount(&std::path::PathBuf::from(root));
        return;
    }
    if !Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--", "true"])
        .output()
        .is_ok_and(|output| output.status.success())
    {
        eprintln!("skipping null-device mount test: bubblewrap unavailable");
        return;
    }
    let (repo, _, checkout) = fixture();
    std::fs::write(checkout.join(".bashrc"), "").unwrap();
    let output = Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--dev", "/dev", "--bind"]).arg(repo.path()).arg(repo.path())
        .args(["--ro-bind", "/dev/null"]).arg(checkout.join(".bashrc"))
        .arg("--").arg(std::env::current_exe().unwrap())
        .args(["--exact", "handoff::completion::content::tests::sandbox_null_device_preserves_declared_input_precedence", "--nocapture"])
        .env(ROOT_ENV, repo.path()).output().unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[cfg(target_os = "linux")]
fn assert_null_mount(root: &std::path::Path) {
    use std::os::unix::fs::FileTypeExt;
    let mut stage = Stage {
        id: "api".into(),
        worktree: Some("api".into()),
        ..Default::default()
    };
    let placeholder = root.join(".worktrees/api/.bashrc");
    assert!(std::fs::symlink_metadata(placeholder)
        .unwrap()
        .file_type()
        .is_char_device());
    committed_content(&stage, root).unwrap();
    stage.artifacts.push(".bashrc".into());
    assert!(committed_content(&stage, root).is_err());
}

#[test]
fn explicit_required_inputs_override_generated_output_paths() {
    for path in [
        "target/required-input",
        ".loom/cache/required-input",
        ".claude/settings.json",
        ".bashrc",
        "node_modules/required-input",
        ".venv/required-input",
        ".pytest_cache/required-input",
    ] {
        let (repo, mut stage, checkout) = fixture();
        ignore(
            &checkout,
            "target/\nnode_modules/\n.venv/\n.pytest_cache/\n",
        );
        stage.artifacts.push(path.into());
        write(&checkout, path);
        if path == ".bashrc" {
            std::fs::write(checkout.join(path), "").unwrap();
        }
        assert!(committed_content(&stage, repo.path()).is_err());
    }
}

#[test]
fn every_declared_input_owner_overrides_package_cache_directories() {
    for declaration in 0..7 {
        let (repo, mut stage, checkout) = fixture();
        ignore(&checkout, ".ruff_cache/\n");
        stage.working_dir = Some("apps/api".into());
        let pattern = ".ruff_cache".to_owned();
        match declaration {
            0 => stage.files.push(pattern),
            1 => stage.artifacts.push(pattern),
            2 => stage.harness.push(pattern),
            3 => stage.ratchet_files.push(pattern),
            4 => stage.contracts.push(
                serde_json::from_value(serde_json::json!({
                    "id": "cache", "file": pattern, "test": "cache",
                    "scenario": "cache input", "rejects": "missing input"
                }))
                .unwrap(),
            ),
            5 => stage.wiring.push(
                serde_json::from_value(serde_json::json!({
                    "source": pattern, "pattern": "input", "description": "input"
                }))
                .unwrap(),
            ),
            _ => {
                stage.regression_test = Some(
                    serde_json::from_value(serde_json::json!({
                        "file": pattern
                    }))
                    .unwrap(),
                )
            }
        }
        write(&checkout, "apps/api/.ruff_cache/required-input");
        let error = committed_content(&stage, repo.path()).unwrap_err();
        assert!(
            error.to_string().contains("untracked completion input"),
            "{declaration}: {error:#}"
        );
    }
}

#[test]
fn declarations_naming_an_ignored_directory_include_its_descendants() {
    for pattern in [
        "apps/**/.venv/**",
        "./apps/api/.venv/../.venv",
        "apps/*/.venv",
        "apps/api/.venv/lib/*.py",
    ] {
        let (repo, mut stage, checkout) = fixture();
        ignore(&checkout, ".venv/\n");
        stage.files.push(pattern.into());
        write(&checkout, "apps/api/.venv/lib/input.py");
        assert!(committed_content(&stage, repo.path()).is_err(), "{pattern}");
    }
}

#[test]
fn declared_globs_and_working_directory_override_generated_outputs() {
    let (repo, mut stage, checkout) = fixture();
    ignore(&checkout, "target/\n");
    stage.working_dir = Some("loom".into());
    stage.files.push("target/**".into());
    write(&checkout, "loom/target/required-input");
    assert!(committed_content(&stage, repo.path()).is_err());
}

#[test]
fn tracked_generated_outputs_are_never_exempt() {
    for path in [
        "target/input",
        "node_modules/input",
        ".gitmodules",
        ".gitignore",
    ] {
        for staged in [false, true] {
            tracked_change_is_refused(path, staged);
        }
    }
}

fn tracked_change_is_refused(path: &str, staged: bool) {
    let (repo, stage, checkout) = fixture();
    write(&checkout, path);
    if path == ".gitmodules" {
        std::fs::write(
            checkout.join(path),
            "[submodule \"example\"]\n\tpath = example\n\turl = example\n",
        )
        .unwrap();
    }
    git(&checkout, &["add", path]);
    commit(&checkout, "input");
    std::fs::write(
        checkout.join(path),
        if path == ".gitmodules" { "" } else { "changed" },
    )
    .unwrap();
    if staged {
        git(&checkout, &["add", path]);
    }
    assert!(committed_content(&stage, repo.path())
        .unwrap_err()
        .to_string()
        .contains("worktree differs"));
}

#[test]
fn scaffold_links_require_symlinks_and_branch_identity_is_exact() {
    let (repo, stage, checkout) = fixture();
    std::fs::create_dir_all(checkout.join(".loom")).unwrap();
    std::os::unix::fs::symlink("../../../.loom/work", checkout.join(".loom/work")).unwrap();
    assert!(completion_scaffold(".loom/work", &checkout));
    git(&checkout, &["checkout", "-b", "unrelated"]);
    assert!(committed_content(&stage, repo.path())
        .unwrap_err()
        .to_string()
        .contains("stage branch"));
}

#[test]
fn test_request_names_are_completion_scaffold_and_project_files_are_not() {
    let (_repo, _stage, checkout) = fixture();
    let id = "0123456789abcdef0123456789abcdef";
    let result_path = format!(".loom-test/{id}.result.json");
    assert!(completion_scaffold(&result_path, &checkout));
    assert!(!completion_scaffold(".loom-test/notes.txt", &checkout));
}

//! Contracts for the compatibility removals: a repository whose only state
//! directory is the retired `.work/` layout is treated as uninitialized.

use std::path::Path;
use std::process::{Command, Output};

fn git_repo() -> tempfile::TempDir {
    let repo = tempfile::TempDir::new().expect("temp repo");
    let status = Command::new("git")
        .args(["init", "-q"])
        .current_dir(repo.path())
        .status()
        .expect("run git init");
    assert!(status.success(), "git init failed");
    repo
}

fn seed_legacy_work_dir(repo: &Path) {
    let work = repo.join(".work");
    for dir in ["stages", "sessions", "signals"] {
        std::fs::create_dir_all(work.join(dir)).expect("create .work subdirectory");
    }
    std::fs::write(work.join("config.toml"), "").expect("write .work/config.toml");
}

/// Runs `loom status` in `repo` with an environment that is identical for every
/// call: no inherited `LOOM_*` variable and a shared, empty home.
fn loom_status(repo: &Path, home: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
    command
        .arg("status")
        .current_dir(repo)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("NO_COLOR", "1")
        .output()
        .expect("run loom status")
}

/// Stderr with the repository's own path replaced, so two repositories compare.
fn normalized_stderr(output: &Output, repo: &Path) -> String {
    let mut text = String::from_utf8_lossy(&output.stderr).into_owned();
    let canonical = repo.canonicalize().expect("canonical repo path");
    text = text.replace(canonical.to_string_lossy().as_ref(), "<repo>");
    text.replace(repo.to_string_lossy().as_ref(), "<repo>")
}

#[test]
fn legacy_dot_work_directory_is_not_adopted_as_state_root() {
    let home = tempfile::TempDir::new().expect("temp home");
    let legacy = git_repo();
    seed_legacy_work_dir(legacy.path());
    let bare = git_repo();

    let legacy_out = loom_status(legacy.path(), home.path());
    let bare_out = loom_status(bare.path(), home.path());

    assert_eq!(
        legacy_out.status.code(),
        bare_out.status.code(),
        "loom status exits the same with only .work/ as without any state directory\n\
         legacy: {legacy_out:?}\nbare: {bare_out:?}"
    );
    assert_eq!(
        normalized_stderr(&legacy_out, legacy.path()),
        normalized_stderr(&bare_out, bare.path()),
        "loom status prints the same stderr with only .work/ as without any state directory"
    );
}

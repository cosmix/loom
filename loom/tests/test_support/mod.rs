//! Shared subprocess policy for repository fixtures.
#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

pub mod git_repo;

/// Same behavior as the library's `crate::test_support::write_executable`,
/// which integration test crates cannot import.
pub fn write_executable(path: &Path, body: &str) {
    std::fs::write(path, body).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("chmod {}: {err}", path.display()));
}

pub fn write_main_checkout_identity(repo: &Path, work_dir: &Path) {
    use std::os::unix::fs::MetadataExt;

    let checkout = repo.canonicalize().expect("canonical checkout");
    let git_dir = checkout
        .join(".git")
        .canonicalize()
        .expect("canonical git dir");
    let directory = |path: &Path| {
        let meta = std::fs::metadata(path).expect("checkout identity directory");
        serde_json::json!({
            "path": path,
            "device": meta.dev(),
            "inode": meta.ino(),
        })
    };
    let identity = serde_json::json!({
        "checkout": directory(&checkout),
        "git_dir": directory(&git_dir),
        "common_dir": directory(&git_dir),
    });
    std::fs::create_dir_all(work_dir).expect("create Loom work dir");
    std::fs::write(
        work_dir.join("main-checkout-identity.json"),
        serde_json::to_vec(&identity).expect("serialize checkout identity"),
    )
    .expect("write checkout identity");
}

/// Point `LOOM_HOME` at one temp directory for the rest of this test binary. In-process code
/// that writes under the loom home would otherwise write the developer's real `~/.loom`, which
/// a sandboxed run cannot write. Call it before the first such write; it never changes after.
pub fn isolated_loom_home() {
    static HOME: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    HOME.get_or_init(|| {
        let home = tempfile::tempdir().expect("loom home tempdir");
        std::env::set_var("LOOM_HOME", home.path());
        home
    });
}

/// Write `<dir>/<name>`, a bash script that replaces itself with the built-in guard
/// `loom hook run <name>`, for a harness that runs hook files: the guard keeps the script's
/// process id, so a simulated process tree has the same shape. It scrubs nothing; the caller
/// controls the environment.
pub fn write_guard_shim(dir: &Path, name: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    let script = format!(
        "#!/usr/bin/env bash\nexec \"{}\" hook run {name}\n",
        env!("CARGO_BIN_EXE_loom")
    );
    write_executable(&path, &script);
    path
}

pub fn clear_loom_env(command: &mut Command) {
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LOOM_") {
            command.env_remove(key);
        }
    }
}

/// A command for the built binary with every inherited `LOOM_*` variable removed, so a
/// real session identity never reaches the child.
pub fn loom_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_loom"));
    clear_loom_env(&mut command);
    command
}

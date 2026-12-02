//! Tool regressions use isolated repositories and optional installed tool binaries.
use super::NetworkAccess;
use crate::models::stage::CommandConfinement;
use crate::test_git::{git, TestRepo};
use crate::verify::criteria::{run_spec_with_timeout, CommandSpec};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(super) fn launcher_available(name: &str) -> bool {
    !crate::process::sandbox_probe::skip_unless(
        crate::process::sandbox_probe::confined_commands_runnable(),
        name,
        "confined commands cannot start",
    )
}

#[test]
fn private_scratch_stays_outside_temporary_root_working_directories() {
    // A host job's profile grants only its own TMPDIR, so no other root is writable.
    let roots_writable = ["/tmp", "/var/tmp"]
        .iter()
        .all(|root| tempfile::tempdir_in(root).is_ok());
    if crate::process::sandbox_probe::skip_unless(
        roots_writable,
        "private_scratch_stays_outside_temporary_root_working_directories",
        "/tmp or /var/tmp is not writable here",
    ) {
        return;
    }
    let original = Command::new("/bin/bash");
    for root in [std::env::temp_dir(), PathBuf::from("/tmp")] {
        let cwd = root.canonicalize().unwrap();
        let scratch = super::CargoScratch::prepare(&original, &cwd, false, false).unwrap();
        let path = scratch.path().to_path_buf();
        assert!(!path.starts_with(&cwd), "{}", path.display());
        std::fs::write(path.join("writable"), "private").unwrap();
        drop(scratch);
        assert!(!path.exists());
    }
    assert!(super::CargoScratch::prepare(&original, Path::new("/"), false, false).is_err());
}

// A write to `$HOME/credentials` may land in bubblewrap's private /tmp, where
// a temporary home lives; the caller proves the host file untouched.
const CACHE_CANARY: &str = r#"
set -eu
case "$TMPDIR/" in "$PWD/"*) exit 1;; esac
for variable in XDG_CACHE_HOME UV_CACHE_DIR BUN_INSTALL_CACHE_DIR; do
    directory=${!variable}
    mkdir -p "$directory"
    printf private > "$directory/written"
done
for relative in .bun/install/cache .cache/uv .local/share/uv/python; do
    [[ $(cat "$HOME/$relative/sentinel") == installed ]]
    printf changed 2>/dev/null > "$HOME/$relative/sentinel" && exit 2
done
cat "$HOME/credentials" 2>/dev/null && exit 3
printf changed 2>/dev/null > "$HOME/credentials" || true
if : > "/dev/tcp/127.0.0.1/$1"; then
    [[ $2 == provision ]]
else
    [[ $2 == denied ]]
fi
printf CACHE_CANARY_PASSED
"#;

/// A home with installed tool caches and a credential beside them.
fn tool_home(root: &Path) -> PathBuf {
    let home = root.join("home");
    for relative in [".bun/install/cache", ".cache/uv", ".local/share/uv/python"] {
        let cache = home.join(relative);
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("sentinel"), "installed").unwrap();
    }
    std::fs::write(home.join("credentials"), "secret").unwrap();
    home
}

/// Run [`CACHE_CANARY`] from `cwd` with `home`, expecting `mode`'s network
/// policy; the private caches it wrote go with its scratch.
fn run_cache_canary(cwd: &Path, home: &Path, port: u16, network: NetworkAccess, mode: &str) {
    let mut original = Command::new("/bin/bash");
    original.current_dir(cwd).args([
        "--noprofile",
        "--norc",
        "-c",
        CACHE_CANARY,
        "canary",
        &port.to_string(),
        mode,
    ]);
    crate::process::apply_stage_environment(&mut original);
    original.env("HOME", home);
    let (mut wrapped, scratch, _) = super::wrap(&original, None, network, None, None).unwrap();
    let scratch_path = scratch.path().to_path_buf();
    scratch.populate().unwrap();
    let output = wrapped.output().unwrap();
    assert!(
        output.status.success(),
        "{mode}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CACHE_CANARY_PASSED"));
    for cache in ["cache", "uv-cache", "bun-cache"] {
        let written = scratch_path.join(cache).join("written").is_file();
        #[cfg(target_os = "linux")]
        let written = written
            || scratch
                .cache_overlays()
                .iter()
                .any(|(_, upper, _, target)| {
                    target == &scratch_path.join(cache) && upper.join("written").is_file()
                });
        assert!(written, "{cache}");
    }
    drop(scratch);
    assert!(!scratch_path.exists());
}

#[test]
fn private_caches_preserve_installed_reads_network_policy_and_cleanup() {
    if !launcher_available("private_caches_preserve_installed_reads_network_policy_and_cleanup") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    std::fs::create_dir(&cwd).unwrap();
    let home = tool_home(root.path());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    for (network, mode) in [
        (NetworkAccess::Denied, "denied"),
        (NetworkAccess::Provision, "provision"),
    ] {
        run_cache_canary(&cwd, &home, port, network, mode);
    }
    assert_eq!(
        std::fs::read_to_string(home.join("credentials")).unwrap(),
        "secret"
    );
}

#[test]
fn private_scratch_does_not_change_acceptance_cache_identity() {
    use crate::verify::criteria::confine::prepare_confined;
    if !launcher_available("private_scratch_does_not_change_acceptance_cache_identity") {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let spec = CommandSpec::program("/bin/bash", ["-c", "true"]);
    let first = prepare_confined(
        &spec,
        Some(root.path()),
        None,
        CommandConfinement::Confined,
        None,
    )
    .unwrap();
    let second = prepare_confined(
        &spec,
        Some(root.path()),
        None,
        CommandConfinement::Confined,
        None,
    )
    .unwrap();
    assert_eq!(
        first.containment_policy_revision(),
        second.containment_policy_revision()
    );
}

/// The Seatbelt profile names the scratch in every spelling; on macOS a
/// `/private/var` scratch also appears as `/var/...` and below the data volume.
#[test]
fn every_scratch_spelling_leaves_the_policy_revision() {
    use crate::os_confine::seatbelt::{quote, spellings};
    use crate::verify::criteria::confine::without_scratch;
    let scratch = Path::new("/private/var/x/.loom-command-a");
    let quoted: Vec<String> = spellings(scratch)
        .iter()
        .map(|spelling| quote(spelling).unwrap())
        .collect();
    let revision = without_scratch(quoted.concat(), scratch);
    assert!(
        !revision.contains(".loom-command-a"),
        "a scratch spelling survived: {revision}"
    );
}

/// The tool `test_name` exercises: `variable`'s path when set, else `name` on
/// PATH. A tool on neither is a plain skip even under
/// `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, which demands a working sandbox, not
/// every optional tool installed. A `variable` naming no file is a
/// misconfiguration and fails the test.
pub(super) fn optional_tool(test_name: &str, name: &str, variable: &str) -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(variable).map(PathBuf::from) {
        assert!(
            path.is_file(),
            "{variable} names no file: {}",
            path.display()
        );
        return Some(path);
    }
    let tool = which::which(name).ok().filter(|path| path.is_file());
    if tool.is_none() {
        eprintln!("SKIP {test_name}: `{name}` is not on PATH; set {variable} to exercise its real boundary");
    }
    tool
}

/// Copies an installed tool into a fixture. A sibling test thread that forks
/// while the copy's write fd is open holds a duplicate until its own exec, and
/// an exec of the copy in that window fails with `ETXTBSY`. One exec that
/// succeeds proves no writer remains, so every later exec of the copy is safe.
pub(super) fn install_tool(tool: &Path, binary: &Path) {
    const MAX_ATTEMPTS: u32 = 50;
    std::fs::copy(tool, binary).unwrap();
    for attempt in 1..=MAX_ATTEMPTS {
        match Command::new(binary).arg("--version").output() {
            Ok(_) => return,
            Err(error) if attempt < MAX_ATTEMPTS && error.raw_os_error() == Some(libc::ETXTBSY) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("{}: {error}", binary.display()),
        }
    }
}

#[test]
fn actual_uv_lock_check_uses_private_writable_cache_offline() {
    if !launcher_available("actual_uv_lock_check_uses_private_writable_cache_offline") {
        return;
    }
    let Some(tool) = optional_tool(
        "actual_uv_lock_check_uses_private_writable_cache_offline",
        "uv",
        "LOOM_TEST_UV_BIN",
    ) else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    std::fs::create_dir(&cwd).unwrap();
    let binary = cwd.join("uv");
    install_tool(&tool, &binary);
    std::fs::write(
        cwd.join("pyproject.toml"),
        "[project]\nname = \"cache-fixture\"\nversion = \"0.1.0\"\nrequires-python = \">=3.8\"\n",
    )
    .unwrap();
    let control = Command::new(&binary)
        .current_dir(&cwd)
        .args(["lock", "--offline", "--cache-dir"])
        .arg(root.path().join("control-cache"))
        .output()
        .unwrap();
    assert!(
        control.status.success(),
        "{}",
        String::from_utf8_lossy(&control.stderr)
    );
    let spec = CommandSpec::program(binary.to_string_lossy(), ["lock", "--offline", "--check"]);
    let result = run_spec_with_timeout(
        &spec,
        Some(&cwd),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap();
    assert!(result.success, "{}", result.stderr);
    assert!(!std::fs::read_dir(&cwd).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".loom-")));
}

#[cfg(unix)]
fn biome_fixture(root: &Path, tool: &Path) -> PathBuf {
    let repo = root.join("repo");
    std::fs::create_dir(&repo).unwrap();
    TestRepo::builder().no_seed().init_in(&repo);
    std::fs::write(
        repo.join("biome.json"),
        r#"{
      "vcs":{"enabled":true,"clientKind":"git","useIgnoreFile":true},
      "files":{"includes":["**","!**/node_modules","!**/.venv","!.loom"]},
      "formatter":{"enabled":false},"linter":{"enabled":false}
    }"#,
    )
    .unwrap();
    std::fs::write(
        repo.join(".gitignore"),
        "node_modules\n.venv\n.loom\n.worktrees\n",
    )
    .unwrap();
    std::fs::write(repo.join("source.js"), "const answer = 42;\n").unwrap();
    git(&repo, &["add", "."]);
    git(
        &repo,
        &["-c", "core.hooksPath=/dev/null", "commit", "-m", "fixture"],
    );
    let cwd = repo.join(".worktrees/stage");
    git(
        &repo,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "worktree",
            "add",
            cwd.to_str().unwrap(),
            "-b",
            "stage",
        ],
    );
    let state = root.join("private-state");
    std::fs::create_dir(&state).unwrap();
    std::fs::write(state.join("secret"), "private").unwrap();
    std::fs::create_dir(cwd.join(".loom")).unwrap();
    std::os::unix::fs::symlink(state, cwd.join(".loom/work")).unwrap();
    for generated in ["packages/one/node_modules", "packages/one/.venv"] {
        std::fs::create_dir_all(cwd.join(generated)).unwrap();
        std::fs::write(cwd.join(generated).join("broken.js"), "function {\n").unwrap();
    }
    install_tool(tool, &cwd.join("biome"));
    cwd
}

#[cfg(unix)]
#[test]
fn actual_biome_git_worktree_keeps_cargo_sources_outside_lint_coverage() {
    if !launcher_available("actual_biome_git_worktree_keeps_cargo_sources_outside_lint_coverage") {
        return;
    }
    let Some(tool) = optional_tool(
        "actual_biome_git_worktree_keeps_cargo_sources_outside_lint_coverage",
        "biome",
        "LOOM_TEST_BIOME_BIN",
    ) else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let cwd = biome_fixture(root.path(), &tool);
    let cargo = root.path().join("cargo");
    std::fs::create_dir_all(cargo.join("registry")).unwrap();
    std::fs::write(cargo.join("registry/.gitignore"), "ignored.js\n").unwrap();
    std::fs::write(cargo.join("registry/source.js"), "const cache = 1;\n").unwrap();
    let control = Command::new(cwd.join("biome"))
        .current_dir(&cwd)
        .args(["ci", "."])
        .output()
        .unwrap();
    assert!(control.status.success());
    let mut original = Command::new(cwd.join("biome"));
    original.current_dir(&cwd).args(["ci", "."]);
    crate::process::apply_stage_environment(&mut original);
    original.env("CARGO_HOME", cargo);
    let (mut command, scratch, _) =
        super::wrap(&original, None, NetworkAccess::Denied, None, None).unwrap();
    scratch.populate().unwrap();
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panic"));
    for result in [&control, &output] {
        assert!(String::from_utf8_lossy(&result.stdout).contains("Checked 2 files"));
    }
    assert!(!scratch.path().starts_with(&cwd));
    std::fs::write(cwd.join("source.js"), "function {\n").unwrap();
    assert!(
        !command.output().unwrap().status.success(),
        "source syntax errors must remain checked"
    );
}

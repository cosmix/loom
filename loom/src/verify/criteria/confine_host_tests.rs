use crate::models::stage::CommandConfinement;
use crate::verify::criteria::{run_spec_in_optional_tree, run_spec_with_timeout, CommandSpec};
use std::time::Duration;

// From `<tree>/pkg`: the sibling package reads, the tree root writes, and the
// file beside the tree stays unreadable. Writing it may succeed in bubblewrap's
// private /tmp, where a temporary tree lives; the host file staying untouched
// is the proof.
const TREE_CANARY: &str = "[ \"$(cat ../sibling/file)\" = shared ] && printf root > ../written \
    && ! cat ../../outside && { printf escaped > ../../outside || true; }";

#[test]
fn a_package_working_directory_uses_its_whole_tree_and_nothing_beside_it() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let parent = tempfile::tempdir().unwrap();
    let tree = parent.path().join("worktree");
    let package = tree.join("pkg");
    std::fs::create_dir_all(&package).unwrap();
    std::fs::create_dir(tree.join("sibling")).unwrap();
    std::fs::write(tree.join("sibling/file"), "shared").unwrap();
    let outside = parent.path().join("outside");
    std::fs::write(&outside, "untouched").unwrap();
    let result = run_spec_in_optional_tree(
        &CommandSpec::shell(TREE_CANARY),
        Some(&tree),
        Some(&package),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap();
    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    assert_eq!(
        std::fs::read_to_string(tree.join("written")).unwrap(),
        "root"
    );
    assert_eq!(std::fs::read_to_string(outside).unwrap(), "untouched");
}

#[test]
fn a_working_directory_outside_its_tree_is_refused() {
    let tree = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let error = run_spec_in_optional_tree(
        &CommandSpec::shell("true"),
        Some(tree.path()),
        Some(elsewhere.path()),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("is outside its working tree"), "{message}");
}

// Use installed bash builtins so the canary does not depend on startup of a
// newly linked/copied Mach-O test executable. Both modes exercise the same I/O.
const HOST_CANARY: &str = r#"
mode=$1
port=$2
printf 'HOST_CANARY_STARTED\n'
printf inside > allowed || exit 1
read_secret() { IFS= read -r -n 1 value < ../secret && [[ $value == u ]]; }
write_secret() { printf escaped > ../secret; }
connect_network() { : > /dev/tcp/127.0.0.1/$port; }
check() {
    if "$@"; then
        [[ $mode == control ]] || exit 2
    else
        [[ $mode == denied ]] || exit 3
    fi
    printf '%s_CHECKED\n' "$1"
}
check read_secret
# Denied, the write fails or lands in bubblewrap's private /tmp; the caller
# proves the host file untouched either way.
write_secret || [[ $mode == denied ]] || exit 3
check connect_network
printf 'HOST_CANARY_%s\n' "$mode"
"#;

#[test]
fn actual_host_launcher_denies_sibling_read_write_and_network() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    std::fs::create_dir(&cwd).unwrap();
    let secret = root.path().join("secret");
    std::fs::write(&secret, "untouched").unwrap();
    assert_eq!(std::fs::read_to_string(&secret).unwrap(), "untouched");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let control = run_canary(&cwd, address.port(), CommandConfinement::Inherit);
    assert!(control.success, "positive control: {control:?}");
    assert!(control.stdout.contains("HOST_CANARY_control"));
    assert_eq!(std::fs::read_to_string(&secret).unwrap(), "escaped");
    std::fs::write(&secret, "untouched").unwrap();
    let result = run_canary(&cwd, address.port(), CommandConfinement::Confined);
    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    assert!(result.stdout.contains("HOST_CANARY_STARTED"));
    assert!(result.stdout.contains("HOST_CANARY_denied"));
    assert_eq!(std::fs::read_to_string(secret).unwrap(), "untouched");
    assert_eq!(
        std::fs::read_to_string(cwd.join("allowed")).unwrap(),
        "inside"
    );
}

fn run_canary(
    cwd: &std::path::Path,
    port: u16,
    confinement: CommandConfinement,
) -> crate::verify::criteria::CriterionResult {
    let mode = match confinement {
        CommandConfinement::Inherit => "control",
        CommandConfinement::Confined => "denied",
    };
    let port = port.to_string();
    let spec = CommandSpec::program(
        "/bin/bash",
        [
            "--noprofile",
            "--norc",
            "-c",
            HOST_CANARY,
            "canary",
            mode,
            &port,
        ],
    );
    run_spec_with_timeout(&spec, Some(cwd), Duration::from_secs(15), confinement).unwrap()
}

#[test]
#[serial_test::serial]
fn actual_host_launcher_builds_cargo_offline_with_private_cache_state() {
    let _toolchain = crate::verify::test_support::ToolchainReadRoot::from_runner();
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    std::fs::create_dir(&cwd).unwrap();
    std::fs::create_dir(cwd.join("src")).unwrap();
    std::fs::write(
        cwd.join("Cargo.toml"),
        "[package]\nname = \"confined-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(cwd.join("src/main.rs"), "fn main() {}\n").unwrap();
    let result = run_spec_with_timeout(
        &CommandSpec::program("cargo", ["build", "--offline"]),
        Some(&cwd),
        Duration::from_secs(60),
        CommandConfinement::Confined,
    )
    .unwrap();
    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    assert!(cwd.join("target/debug/confined-fixture").is_file());
    assert!(!std::fs::read_dir(&cwd).unwrap().any(|entry| entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".loom-")));
}

#[cfg(unix)]
#[test]
fn private_cargo_home_uses_read_only_sources_and_hides_credentials() {
    use crate::verify::criteria::confine::{host, prepare_confined};
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    let cargo = root.path().join("cargo");
    std::fs::create_dir(&cwd).unwrap();
    std::fs::create_dir_all(cargo.join("registry")).unwrap();
    std::fs::write(cargo.join("registry/sentinel"), "untouched").unwrap();
    std::fs::write(cargo.join("credentials.toml"), "secret").unwrap();
    let line = format!(
        "cat \"$CARGO_HOME/registry/sentinel\" && ! echo changed > \"$CARGO_HOME/registry/sentinel\" && ! cat '{}' && {{ touch \"$CARGO_HOME/.package-cache\" \"$CARGO_HOME/.global-cache\" 2>/dev/null || true; }}",
        cargo.join("credentials.toml").display());
    let spec = CommandSpec::shell(line);
    let mut prepared =
        prepare_confined(&spec, Some(&cwd), None, CommandConfinement::Inherit, None).unwrap();
    crate::process::apply_stage_environment(&mut prepared.command);
    prepared.command.env("CARGO_HOME", &cargo);
    let (wrapped, scratch, _) = host::wrap(
        &prepared.command,
        None,
        host::NetworkAccess::Denied,
        None,
        None,
    )
    .unwrap();
    prepared.wrapped = Some(wrapped);
    prepared.scratch = Some(scratch);
    let result = crate::verify::criteria::executor::run_prepared_with_timeout(
        prepared,
        Duration::from_secs(15),
    )
    .unwrap();
    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    assert_eq!(
        std::fs::read_to_string(cargo.join("registry/sentinel")).unwrap(),
        "untouched"
    );
    assert!(!cargo.join(".package-cache").exists());
    assert!(!cargo.join(".global-cache").exists());
}

#[cfg(target_os = "linux")]
#[test]
fn provisioning_exposes_only_the_resolver_symlink_target_read_only() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path().join("worktree");
    let resolver = cwd.join("resolv.conf");
    let target = root.path().join("resolver-config");
    let secret = root.path().join("secret");
    std::fs::create_dir(&cwd).unwrap();
    std::fs::write(&target, "nameserver 127.0.0.53\n").unwrap();
    std::fs::write(&secret, "private").unwrap();
    std::os::unix::fs::symlink(&target, &resolver).unwrap();
    let mut original = std::process::Command::new("/bin/bash");
    original.current_dir(&cwd).args([
        "--noprofile", "--norc", "-c",
        "[[ $(cat resolv.conf) == 'nameserver 127.0.0.53' ]] && ! echo changed > resolv.conf && ! cat ../secret",
    ]);
    crate::process::apply_stage_environment(&mut original);
    let scratch = super::CargoScratch::prepare(&original, &cwd, true, false).unwrap();
    scratch.populate().unwrap();
    let wrapped = super::platform_command(
        &original,
        &cwd,
        &cwd,
        std::path::Path::new("/bin/bash"),
        &scratch,
        super::NetworkAccess::Provision,
        &Default::default(),
    )
    .unwrap();
    // Inject a resolver symlink outside /etc so this reproduces the missing
    // target even on hosts whose real resolv.conf is a regular file.
    let args: Vec<_> = wrapped.get_args().map(|arg| arg.to_os_string()).collect();
    let delimiter = args.iter().position(|arg| arg == "--remount-ro").unwrap();
    let mut wrapped = std::process::Command::new(wrapped.get_program());
    wrapped.args(&args[..delimiter]);
    super::bind_resolver_target(&mut wrapped, &resolver).unwrap();
    wrapped.args(&args[delimiter..]);
    let output = wrapped.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(target).unwrap(),
        "nameserver 127.0.0.53\n"
    );
}

// The host's resolver is commonly a symlink into the unbound /run; both modes
// see the file it names, as an unconfined command does.
#[cfg(target_os = "linux")]
#[test]
fn provisioning_and_confined_commands_read_the_host_dns_configuration() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let cwd = tempfile::tempdir().unwrap();
    let spec = CommandSpec::shell("cat /etc/resolv.conf");
    let timeout = Duration::from_secs(15);
    let provision =
        crate::verify::criteria::run_provision_with_timeout(&spec, cwd.path(), timeout, None)
            .unwrap();
    let confined = run_spec_with_timeout(
        &spec,
        Some(cwd.path()),
        timeout,
        CommandConfinement::Confined,
    )
    .unwrap();
    let host = std::fs::read_to_string("/etc/resolv.conf").unwrap();
    for result in [provision, confined] {
        assert!(result.success, "{}", result.stderr);
        assert_eq!(result.stdout, host);
    }
}

// Nested in a sandbox that hides /run, the resolver link dangles; a wrap in
// either mode still succeeds and binds nothing for it.
#[cfg(target_os = "linux")]
#[test]
fn a_dangling_resolver_symlink_binds_nothing() {
    let root = tempfile::tempdir().unwrap();
    let resolver = root.path().join("resolv.conf");
    std::os::unix::fs::symlink(root.path().join("missing/stub-resolv.conf"), &resolver).unwrap();
    let mut command = std::process::Command::new("bwrap");
    super::bind_resolver_target(&mut command, &resolver).unwrap();
    assert_eq!(command.get_args().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn temporary_directories_are_private_and_writable() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let cwd = tempfile::tempdir().unwrap();
    // Unique on the host, and unlike the working directory, never mounted.
    let name = format!(
        "{}-private",
        cwd.path().file_name().unwrap().to_str().unwrap()
    );
    let line = format!(
        "mkdir /tmp/{name} /var/tmp/{name} && [ \"$TMPDIR\" = /tmp ] && mktemp -d >/dev/null"
    );
    let result = run_spec_with_timeout(
        &CommandSpec::shell(line),
        Some(cwd.path()),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap();
    assert!(
        result.success,
        "stdout={} stderr={}",
        result.stdout, result.stderr
    );
    for root in ["/tmp", "/var/tmp"] {
        assert!(!std::path::Path::new(root).join(&name).exists(), "{root}");
    }
}

/// Set for the copy of the test binary that runs `loopback_probe_child`.
#[cfg(target_os = "linux")]
const LOOPBACK_PROBE_ENV: &str = "LOOM_LOOPBACK_PROBE";

/// The probe `a_confined_command_binds_and_connects_on_its_own_loopback` runs
/// confined: listen on loopback and connect to it. Run as an ordinary test,
/// with `LOOPBACK_PROBE_ENV` unset, it does nothing.
#[cfg(target_os = "linux")]
#[test]
fn loopback_probe_child() {
    if std::env::var_os(LOOPBACK_PROBE_ENV).is_none() {
        return;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
    let address = listener.local_addr().expect("listener address");
    std::net::TcpStream::connect(address).expect("connect");
    println!("LOOPBACK_OK");
}

/// Bubblewrap's private network namespace has its own loopback: a confined
/// command listens on `127.0.0.1` and connects to itself. Seatbelt grants that
/// only to a stage that sets `allow_local_binding`
/// (`confine_seatbelt_loopback_tests.rs`). The command is a copy of this test
/// binary in the working directory, because a confined command's read roots do
/// not include the build directory.
#[cfg(target_os = "linux")]
#[test]
fn a_confined_command_binds_and_connects_on_its_own_loopback() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let cwd = tempfile::tempdir().unwrap();
    let copy = cwd.path().join("loopback-probe");
    std::fs::copy(std::env::current_exe().unwrap(), &copy).unwrap();
    let line = format!(
        "{LOOPBACK_PROBE_ENV}=1 ./loopback-probe --exact \
         verify::criteria::confine::host::tests::loopback_probe_child --nocapture"
    );
    let result = run_spec_with_timeout(
        &CommandSpec::shell(line),
        Some(cwd.path()),
        Duration::from_secs(15),
        CommandConfinement::Confined,
    )
    .unwrap();
    assert!(
        result.success && result.stdout.contains("LOOPBACK_OK"),
        "the confined loopback listener takes a connect: {result:?}"
    );
}

//! Contracts of the provider-neutral boundary for agy: host qualification
//! never asks the Codex probes, the agy Seatbelt profile and Linux plan reach
//! no path of the agy root but the current run's, reclaiming an agy run root
//! moves no rollout, and the Codex Seatbelt profile is unchanged. Profiles and
//! argument lists are rendered, never launched.
use std::cell::RefCell;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tempfile::TempDir;

use super::private_root::reclaim_into;
use super::probe::{qualify_macos_host_from, MacHostProbes};
use super::seatbelt_host_files::HostFiles;
use super::seatbelt_profile::{
    agy_seatbelt_home, profile_with, SeatbeltBoundarySpec, SeatbeltHome,
};
use super::seatbelt_profile_contract_tests::{permits, rules, Target};
use super::Quiescence;
use crate::agy::launch::AGY_PROTECTED;
use crate::native_worker::ids::mint_invocation_id;
use crate::native_worker::model::MacIdentity;
use crate::process::sandbox_probe::require_directory_owners;

const MAC_PROBES: [&str; 3] = ["sandbox_exec", "payload_boundary", "codex_home_honoured"];
const BRIDGE_PORT: u16 = 43117;
const PROXY_SOCKET: &str = "/var/folders/zz/loom-contract/T/loom-proxy/proxy.sock";
const CODEX_PROTECTED: [&str; 4] = [".git", ".loom", ".claude", ".codex"];
/// The Codex profile of [`codex_fixture`], normalized by [`normalized`], as
/// rendered at the stage base (`SeatbeltBoundarySpec::codex_home`).
const CODEX_PROFILE_SHA256: &str =
    "04b87636799c60504a96b4899518aa377caad162581c56a61d61d7c18b13c2de";
const CODEX_PROFILE_BYTES: usize = 3557;

fn canonical_tempdir() -> (TempDir, PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix("agycontract")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .expect("a temp dir");
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    (dir, root)
}

fn write(path: &Path, text: &str) {
    crate::test_private_dirs::create_dirs(path.parent().expect("a parent"))
        .expect("a parent directory");
    std::fs::write(path, text).expect("a fixture file");
}

fn dirs(paths: &[PathBuf]) {
    for path in paths {
        crate::test_private_dirs::create_dirs(path).expect("a fixture directory");
    }
}

/// A macOS host whose probe `failing` (an index into [`MAC_PROBES`]) fails,
/// recording every probe it is asked.
struct FakeMac {
    failing: usize,
    asked: RefCell<Vec<&'static str>>,
}

impl FakeMac {
    fn failing(index: usize) -> Self {
        Self {
            failing: index,
            asked: RefCell::new(Vec::new()),
        }
    }

    fn answer(&self, index: usize) -> Result<(), String> {
        self.asked.borrow_mut().push(MAC_PROBES[index]);
        if index == self.failing {
            return Err(format!("fake refusal from {}", MAC_PROBES[index]));
        }
        Ok(())
    }
}

impl MacHostProbes for FakeMac {
    fn sandbox_exec(&self) -> Result<(), String> {
        self.answer(0)
    }

    fn payload_boundary(&self) -> Result<(), String> {
        self.answer(1)
    }

    fn codex_home_honoured(&self) -> Result<(), String> {
        self.answer(2)
    }
}

#[cfg(target_os = "linux")]
mod linux_host {
    use std::os::unix::process::ExitStatusExt;

    use super::super::probe::{HostProbes, Nesting};

    /// A Linux host whose probes pass, `--size` listed when `sized`; asking
    /// it for Codex's nesting probe fails the test.
    pub(super) struct FakeLinux {
        pub(super) sized: bool,
    }

    impl HostProbes for FakeLinux {
        fn bwrap_help(&self) -> Result<String, String> {
            let size = if self.sized {
                "    --size BYTES  ..."
            } else {
                ""
            };
            Ok(format!(
                "usage: bwrap [OPTIONS...]\n    --tmpfs DEST\n{size}\n"
            ))
        }

        fn boundary(&self) -> Result<(std::process::ExitStatus, u64), String> {
            Ok((std::process::ExitStatus::from_raw(0), 4_026_532_999))
        }

        fn own_pid_namespace(&self) -> Result<std::path::PathBuf, String> {
            Ok("pid:[4026531836]".into())
        }

        fn nesting(&self) -> Result<Nesting, String> {
            panic!("host qualification must never run the Codex nesting probe")
        }
    }
}

#[test]
fn host_qualification_skips_codex_probe() {
    let host = FakeMac::failing(2);
    assert_eq!(qualify_macos_host_from(&host), Ok(()));
    assert_eq!(*host.asked.borrow(), MAC_PROBES[..2].to_vec());
    let host = FakeMac::failing(1);
    assert_eq!(
        qualify_macos_host_from(&host),
        Err("fake refusal from payload_boundary".to_string())
    );
    assert_eq!(*host.asked.borrow(), MAC_PROBES[..2].to_vec());
    #[cfg(target_os = "linux")]
    {
        use super::probe::qualify_host_from;
        let sized = linux_host::FakeLinux { sized: true };
        assert_eq!(qualify_host_from(&sized), Ok(()));
        let unsized_host = linux_host::FakeLinux { sized: false };
        assert_eq!(
            qualify_host_from(&unsized_host),
            Err(
                "bubblewrap 0.10 or later required: the boundary bounds its /tmp and /var/tmp \
                 with --size"
                    .to_string()
            )
        );
    }
}

/// The agy layout below `root`: the login home, this run, another run, a
/// host HOME and a worktree; returns the run directory and the other run's
/// file.
fn agy_layout(root: &Path) -> (PathBuf, PathBuf) {
    let agy = root.join("loom/agy");
    let run_dir = agy.join("runs").join(mint_invocation_id().expect("an id"));
    let other = agy.join("runs").join(mint_invocation_id().expect("an id"));
    dirs(&[
        run_dir.join(".gemini/antigravity-cli"),
        run_dir.join("tmp"),
        root.join("home/.gemini"),
        root.join("worktree"),
    ]);
    write(
        &agy.join("home/.gemini/antigravity-cli/antigravity-oauth-token"),
        "login",
    );
    write(
        &other.join(".gemini/antigravity-cli/antigravity-oauth-token"),
        "other",
    );
    (
        run_dir,
        other.join(".gemini/antigravity-cli/antigravity-oauth-token"),
    )
}

fn agy_spec(root: &Path, run_dir: &Path, home: SeatbeltHome) -> SeatbeltBoundarySpec {
    let worktree = root.join("worktree");
    SeatbeltBoundarySpec {
        protected: AGY_PROTECTED
            .iter()
            .map(|name| worktree.join(name))
            .collect(),
        worktree,
        tmp: run_dir.join("tmp"),
        home,
        read_roots: vec![root.join("loom")],
        hidden: Vec::new(),
        proxy_socket: PathBuf::from(PROXY_SOCKET),
        bridge_port: BRIDGE_PORT,
        worktree_writable: true,
    }
}

#[test]
fn agy_profile_hides_login_home() {
    let (_dir, root) = canonical_tempdir();
    let (run_dir, other_run_file) = agy_layout(&root);
    let agy = root.join("loom/agy");
    let home = agy_seatbelt_home(&run_dir, Some(&root.join("home")), &agy);
    let SeatbeltHome::Agy { denied, .. } = &home else {
        panic!("an agy launch gets SeatbeltHome::Agy, not {home:?}");
    };
    for wanted in [
        root.join("home/.gemini"),
        root.join("home/.config/antigravity"),
        agy.clone(),
    ] {
        assert!(denied.contains(&wanted), "{} denied", wanted.display());
    }
    let spec = agy_spec(&root, &run_dir, home);
    let text = profile_with(&spec, &HostFiles::default()).expect("the agy profile renders");
    let rules = rules(&text);
    let login_token = agy.join("home/.gemini/antigravity-cli/antigravity-oauth-token");
    for hidden in [login_token, other_run_file, root.join("home/.gemini/x")] {
        let path = hidden.to_string_lossy();
        let granted = permits(&rules, "file-read-data", &Target::File(&path));
        assert!(!granted, "{path} must not be readable:\n{text}");
    }
    let own = [
        run_dir.join(".gemini/antigravity-cli/x"),
        run_dir.join("tmp/x"),
    ];
    for path in &own {
        let path = path.to_string_lossy();
        for op in ["file-read-data", "file-write-create", "file-write-data"] {
            let granted = permits(&rules, op, &Target::File(&path));
            assert!(granted, "{op} must be granted on {path}:\n{text}");
        }
    }
}

#[test]
fn agy_root_reclaim_moves_no_rollout() {
    require_directory_owners!("agy_root_reclaim_moves_no_rollout");
    let (_dir, root) = canonical_tempdir();
    let id = mint_invocation_id().expect("an invocation id");
    let run_root = root.join("agy/runs").join(&id);
    write(
        &run_root.join("codex-home/sessions/rollout-x.jsonl"),
        "{\"type\":\"session_meta\"}\n",
    );
    let host_sessions = root.join("host-sessions");
    dirs(std::slice::from_ref(&host_sessions));
    let mac = MacIdentity {
        invocation: id,
        session: 1,
        leader_start: "0".into(),
        boot_id: "boot".into(),
        scratch_root: run_root.clone(),
    };
    let verdict = reclaim_into(Some(&mac), Quiescence::Released, Some(&host_sessions));
    assert_eq!(verdict, Ok(Quiescence::Released));
    let moved: Vec<_> = std::fs::read_dir(&host_sessions)
        .expect("the host sessions tree")
        .collect();
    assert!(moved.is_empty(), "no rollout leaves an agy run root");
    assert!(
        std::fs::symlink_metadata(&run_root).is_err(),
        "the agy run root is removed after Released"
    );
}

/// The Codex fixture of `seatbelt_profile_contract_tests.rs`.
fn codex_fixture() -> (TempDir, PathBuf, SeatbeltBoundarySpec) {
    let (dir, root) = canonical_tempdir();
    let worktree = root.join("worktree");
    let codex_home = root.join("codex-home");
    let mut paths = vec![worktree.join("src"), codex_home.join("sessions")];
    paths.extend(CODEX_PROTECTED.iter().map(|name| worktree.join(name)));
    paths.extend([root.join("tmp"), root.join("toolchain")]);
    dirs(&paths);
    write(&codex_home.join("auth.json"), "{\"fixture\":true}\n");
    let spec = SeatbeltBoundarySpec {
        protected: CODEX_PROTECTED
            .iter()
            .map(|name| worktree.join(name))
            .collect(),
        worktree,
        tmp: root.join("tmp"),
        home: SeatbeltHome::Codex(codex_home),
        read_roots: vec![root.join("toolchain")],
        hidden: Vec::new(),
        proxy_socket: PathBuf::from(PROXY_SOCKET),
        bridge_port: BRIDGE_PORT,
        worktree_writable: true,
    };
    (dir, root, spec)
}

/// The top-level forms of an SBPL profile.
fn forms(text: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start, mut quoted) = (Vec::new(), 0usize, 0usize, false);
    for (index, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => {
                if depth == 0 {
                    start = index;
                }
                depth += 1;
            }
            ')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    out.push(&text[start..=index]);
                }
            }
            _ => {}
        }
    }
    out
}

/// `text` with the temp `root` spelled `/ROOT`, less what depends on where
/// the host keeps its temp directories: the `/private` twins of the root's
/// paths (present only under `/tmp` or `/var`) and every rule naming a path
/// outside the root (its ancestors' read literals and the Cargo manifests
/// found above it).
fn normalized(text: &str, root: &Path) -> String {
    let full = root.to_string_lossy().into_owned();
    let core = full.strip_prefix("/private").unwrap_or(&full);
    let text = text.replace(core, "/ROOT");
    let twin = regex::Regex::new(
        r#"\((?:subpath|literal|path-literal) "(?:/System/Volumes/Data)?/private/ROOT(?:/[^"]*)?"\)"#,
    )
    .expect("a regex");
    let quoted = regex::Regex::new(r#""(/[^"]*)""#).expect("a regex");
    let fixed = |path: &str| {
        path == "/"
            || path == "/dev/null"
            || path.starts_with("/ROOT")
            || path.starts_with("/System/Volumes/Data/ROOT")
            || path.contains("/loom-contract/T/loom-proxy/")
    };
    let mut kept = String::new();
    for form in forms(&text) {
        let trimmed = twin.replace_all(form, "");
        if trimmed != form && !trimmed.contains('"') {
            continue;
        }
        if quoted
            .captures_iter(&trimmed)
            .any(|found| !fixed(&found[1]))
        {
            continue;
        }
        kept.push_str(&trimmed);
    }
    kept
}

#[test]
fn codex_launch_unchanged() {
    let (_dir, root, spec) = codex_fixture();
    let text = profile_with(&spec, &HostFiles::default()).expect("the Codex profile renders");
    let text = normalized(&text, &root);
    assert_eq!(
        (hex::encode(Sha256::digest(text.as_bytes())), text.len()),
        (CODEX_PROFILE_SHA256.to_string(), CODEX_PROFILE_BYTES),
        "the Codex Seatbelt profile changed:\n{text}"
    );
}

#[cfg(target_os = "linux")]
mod linux_plan {
    use std::ffi::OsString;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};

    use super::super::linux::{self, Plan};
    use super::super::{BoundarySpec, HomeKind, PackageKind, ProviderLaunch};
    use super::{canonical_tempdir, dirs};
    use crate::agy::launch::{AGY_ENV, AGY_PROTECTED};
    use crate::native_worker::ids::mint_invocation_id;

    const BIND_FLAGS: [&str; 6] = [
        "--bind",
        "--ro-bind",
        "--bind-try",
        "--ro-bind-try",
        "--dev-bind",
        "--dev-bind-try",
    ];

    fn executable(path: &Path) {
        std::fs::copy("/bin/true", path).expect("a copy of /bin/true");
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(path, mode).expect("an executable");
    }

    fn agy_launch(program: PathBuf, run_dir: PathBuf) -> ProviderLaunch {
        ProviderLaunch {
            program,
            args: ["acp", "--dangerously-skip-permissions"]
                .map(OsString::from)
                .into(),
            package: PackageKind::Executable,
            home: HomeKind::Agy { run_dir },
            extra_env: AGY_ENV
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            protected: AGY_PROTECTED.iter().map(|name| name.to_string()).collect(),
            worktree_writable: true,
        }
    }

    /// `(source, destination)` of every bind before the `--` separator.
    fn binds(args: &[OsString]) -> Vec<(PathBuf, PathBuf)> {
        let end = args
            .iter()
            .position(|arg| arg == "--")
            .unwrap_or(args.len());
        let mut found = Vec::new();
        let mut index = 0;
        while index < end {
            let flag = args[index].to_string_lossy();
            if BIND_FLAGS.contains(&flag.as_ref()) && index + 2 < end {
                found.push((
                    args[index + 1].clone().into(),
                    args[index + 2].clone().into(),
                ));
                index += 3;
            } else {
                index += 1;
            }
        }
        found
    }

    fn spec(root: &Path, agy: &Path, id: &str) -> BoundarySpec {
        let run_dir = agy.join("runs").join(id);
        dirs(&[
            root.join("home"),
            agy.join("home/.gemini/antigravity-cli"),
            run_dir.join(".gemini/antigravity-cli"),
            root.join("worktree"),
            root.join("bin"),
            root.join("proxy"),
        ]);
        executable(&root.join("bin/agy"));
        executable(&root.join("bin/loom"));
        BoundarySpec {
            worktree: root.join("worktree"),
            launch: agy_launch(root.join("bin/agy"), run_dir),
            proxy_socket: root.join("proxy/proxy.sock"),
            loom_program: root.join("bin/loom"),
            stage_cache: None,
            invocation: id.to_string(),
        }
    }

    #[test]
    fn agy_linux_plan_binds_only_the_run_home() {
        assert!(which::which("bwrap").is_ok(), "bwrap must be on PATH");
        let (_dir, root) = canonical_tempdir();
        let (home, agy) = (root.join("home"), root.join("loom/agy"));
        let id = mint_invocation_id().expect("an invocation id");
        let spec = spec(&root, &agy, &id);
        let host: Vec<(OsString, OsString)> = vec![
            ("HOME".into(), home.clone().into()),
            ("PATH".into(), "/usr/bin:/bin".into()),
        ];
        let plan = Plan::real(&spec, &host).expect("an agy boundary plan");
        let (command, _scratch) = linux::command(&plan, &host, 3).expect("the bwrap command");
        let args: Vec<OsString> = command.get_args().map(OsString::from).collect();
        let binds = binds(&args);
        let run_dir = agy.join("runs").join(&id);
        let under_home: Vec<_> = binds
            .iter()
            .filter(|(_, dst)| dst.starts_with(&home))
            .collect();
        assert_eq!(
            under_home,
            vec![&(run_dir.join(".gemini"), home.join(".gemini"))],
            "the only bind into HOME is the run's .gemini: {args:?}"
        );
        for (source, _) in &binds {
            let exposed = source.starts_with(&agy) && !source.starts_with(&run_dir);
            assert!(
                !exposed,
                "{} of the agy root is bound: {args:?}",
                source.display()
            );
        }
    }
}

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::login::refuse_in_session;
use super::status::{render, Facts};
use crate::agy::home::tests::EnvGuard;
use crate::agy::{AgyLane, AGY_CLI_MISSING};
use crate::process::sandbox_probe::require_directory_owners;
use crate::test_private_dirs::{create_dirs, private_tempdir};

fn mode(path: &Path) -> u32 {
    std::fs::symlink_metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn login_is_refused_in_a_loom_session() {
    for (stage, session) in [(Some("s1"), None), (None, Some("session-1"))] {
        let error = refuse_in_session(stage, session).expect_err("a session is refused");
        assert_eq!(
            error.to_string(),
            "loom agy login is an operator command and cannot run inside a loom session \
             (LOOM_STAGE_ID or LOOM_SESSION_ID is set)"
        );
    }
    refuse_in_session(Some("  "), Some("")).expect("blank values name no session");
    refuse_in_session(None, None).expect("no session");
}

#[test]
#[serial_test::serial]
fn login_creates_a_missing_loom_user_dir() {
    require_directory_owners!("login_creates_a_missing_loom_user_dir");
    let dir = private_tempdir();
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    let (home, loom_home, bin) = (root.join("home"), root.join("home/loom"), root.join("bin"));
    for path in [&home, &bin] {
        create_dirs(path).expect("a fixture directory");
    }
    crate::test_support::write_executable(
        &bin.join("agy"),
        "#!/bin/sh\numask 077\nmkdir -p \"$HOME/.gemini/antigravity-cli\"\n\
         printf 'fake-token' > \"$HOME/.gemini/antigravity-cli/antigravity-oauth-token\"\nexit 0\n",
    );
    let host_path = std::env::var_os("PATH").unwrap_or_default();
    let mut entries = vec![bin.clone()];
    entries.extend(std::env::split_paths(&host_path));
    let path = std::env::join_paths(entries).expect("a PATH");
    let (home_os, loom_os) = (
        home.clone().into_os_string(),
        loom_home.clone().into_os_string(),
    );
    let _env = EnvGuard::set(&[
        ("HOME", Some(&home_os)),
        ("LOOM_HOME", Some(&loom_os)),
        ("PATH", Some(&path)),
        ("LOOM_STAGE_ID", None),
        ("LOOM_SESSION_ID", None),
    ]);

    super::run_agy_login().expect("the login succeeds");

    for created in [
        &loom_home,
        &loom_home.join("agy"),
        &loom_home.join("agy/home"),
    ] {
        assert_eq!(mode(created), 0o700, "{} is 0700", created.display());
    }
    let token = loom_home.join("agy/home/.gemini/antigravity-cli/antigravity-oauth-token");
    assert!(token.is_file(), "the token sits under the loom login home");
    assert!(
        !home.join(".gemini").exists(),
        "the operator's home is not the login home"
    );
}

#[test]
fn status_names_a_missing_binary_and_login() {
    let facts = Facts {
        agy: None,
        login_home: Ok("/user/.loom/agy/home".into()),
        signed_in: false,
        lane: AgyLane::Unavailable(AGY_CLI_MISSING.to_string()),
    };
    let mut out = Vec::new();
    render(&mut out, &facts).expect("rendered");
    assert_eq!(
        String::from_utf8(out).expect("utf-8"),
        format!(
            "agy: not found\nlogin home: /user/.loom/agy/home (not signed in; run loom agy \
             login)\nlane: unavailable: {AGY_CLI_MISSING}\n"
        )
    );
    let signed = Facts {
        agy: Some("/bin/agy".into()),
        login_home: Ok("/user/.loom/agy/home".into()),
        signed_in: true,
        lane: AgyLane::Native,
    };
    let mut out = Vec::new();
    render(&mut out, &signed).expect("rendered");
    assert_eq!(
        String::from_utf8(out).expect("utf-8"),
        "agy: /bin/agy\nlogin home: /user/.loom/agy/home (signed in)\nlane: native\n"
    );
}

#[test]
#[serial_test::serial]
fn status_sweeps_a_stale_unleased_run() {
    require_directory_owners!("status_sweeps_a_stale_unleased_run");
    let dir = private_tempdir();
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    let (home, loom_home) = (root.join("home"), root.join("loom-home"));
    let id = crate::native_worker::ids::mint_invocation_id().expect("an invocation id");
    let stale = loom_home.join("agy/runs").join(&id);
    create_dirs(&stale).expect("a run directory");
    create_dirs(&home).expect("a home");
    let handle = std::fs::File::open(&stale).expect("the run directory");
    handle
        .set_modified(SystemTime::now() - Duration::from_secs(700))
        .expect("an old mtime");
    let (home_os, loom_os) = (home.into_os_string(), loom_home.into_os_string());
    let _env = EnvGuard::set(&[("HOME", Some(&home_os)), ("LOOM_HOME", Some(&loom_os))]);

    super::run_agy_status(false).expect("status runs");

    assert!(
        std::fs::symlink_metadata(&stale).is_err(),
        "the stale lease-less run is swept"
    );
}

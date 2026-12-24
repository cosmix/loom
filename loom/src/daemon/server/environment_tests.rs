//! Unit tests for `environment.rs`.

use super::*;

#[test]
fn secret_canaries_and_privileged_loom_values_are_not_captured() {
    let environment = DaemonEnvironment::capture_from([
        ("HOME", "/safe/home"),
        ("PATH", "/usr/bin:/bin"),
        ("LC_MESSAGES", "en_GB.UTF-8"),
        ("TERM", "xterm-256color"),
        ("TERMINFO", "/home/user/.local/kitty.app/lib/kitty/terminfo"),
        ("TERMINFO_DIRS", "/usr/share/terminfo:/etc/terminfo"),
        ("HTTP_PROXY", "http://proxy.internal:8080"),
        ("HTTPS_PROXY", "http://proxy.internal:8080"),
        ("NO_PROXY", "localhost,127.0.0.1"),
        ("LOOM_ADMIN_TOKEN", "secret-canary"),
        ("LOOM_ADMIN_PROOF", "secret-canary"),
        ("LOOM_STAGE_ID", "ambient-stage"),
        ("AWS_SECRET_ACCESS_KEY", "secret-canary"),
        ("GITHUB_TOKEN", "secret-canary"),
    ]);
    let keys: Vec<&OsStr> = environment
        .variables
        .iter()
        .map(|(key, _)| key.as_os_str())
        .collect();

    assert!(keys.contains(&OsStr::new("HOME")));
    assert!(keys.contains(&OsStr::new("PATH")));
    assert!(keys.contains(&OsStr::new("LC_MESSAGES")));
    assert!(keys.contains(&OsStr::new("TERM")));
    // See the HOST_ENV_ALLOWLIST comment above: TERM without its
    // terminfo location is half a contract.
    assert!(keys.contains(&OsStr::new("TERMINFO")));
    assert!(keys.contains(&OsStr::new("TERMINFO_DIRS")));
    // The quota poller's outbound HTTP requests need these to honor a
    // proxied network from inside the daemon's stripped environment.
    assert!(keys.contains(&OsStr::new("HTTP_PROXY")));
    assert!(keys.contains(&OsStr::new("HTTPS_PROXY")));
    assert!(keys.contains(&OsStr::new("NO_PROXY")));
    assert!(!keys.contains(&OsStr::new("LOOM_ADMIN_TOKEN")));
    assert!(!keys.contains(&OsStr::new("LOOM_ADMIN_PROOF")));
    assert!(!keys.contains(&OsStr::new("LOOM_STAGE_ID")));
    assert!(!keys.contains(&OsStr::new("AWS_SECRET_ACCESS_KEY")));
    assert!(!keys.contains(&OsStr::new("GITHUB_TOKEN")));
}

#[test]
fn rust_log_and_sccache_variables_are_captured() {
    let environment = DaemonEnvironment::capture_from([
        ("RUST_LOG", "loom=debug"),
        ("SCCACHE_DIR", "/safe/home/.cache/sccache"),
        ("SCCACHE_CACHE_SIZE", "10G"),
        ("LOOM_SCCACHE", "/opt/homebrew/bin/sccache"),
        ("RUSTC_WRAPPER", "/opt/homebrew/bin/sccache"),
        ("LOOM_HOME", "/safe/home/.loom"),
        ("LOOM_UNLISTED_SETTING", "ambient"),
    ]);
    let keys: Vec<&OsStr> = environment
        .variables
        .iter()
        .map(|(key, _)| key.as_os_str())
        .collect();

    for listed in [
        "RUST_LOG",
        "SCCACHE_DIR",
        "SCCACHE_CACHE_SIZE",
        "LOOM_SCCACHE",
        "RUSTC_WRAPPER",
        "LOOM_HOME",
    ] {
        assert!(keys.contains(&OsStr::new(listed)), "{listed} is captured");
    }
    assert!(!keys.contains(&OsStr::new("LOOM_UNLISTED_SETTING")));
}

#[test]
fn signing_variables_reach_the_daemon_child_but_never_a_stage_environment() {
    let source = [
        ("HOME", "/safe/home"),
        ("GNUPGHOME", "/safe/home/.gnupg"),
        ("SSH_AUTH_SOCK", "/run/user/1000/ssh-agent.sock"),
        ("XDG_CONFIG_HOME", "/safe/home/.config"),
        ("GIT_CONFIG_GLOBAL", "/safe/home/.gitconfig"),
    ];
    let environment = DaemonEnvironment::capture_from(source);
    let keys: Vec<&OsStr> = environment
        .variables
        .iter()
        .map(|(key, _)| key.as_os_str())
        .collect();
    for (name, _) in source {
        assert!(
            keys.contains(&OsStr::new(name)),
            "{name} reaches the daemon"
        );
    }
    for (name, _) in daemon_environment_pairs() {
        assert!(is_allowed(&name), "{name:?} is outside the allowlist");
    }

    let stage_source = &source[..3];
    let mut command = Command::new("true");
    crate::process::apply_stage_environment_from(&mut command, stage_source.iter().copied());
    let stage: Vec<&OsStr> = command.get_envs().map(|(key, _)| key).collect();
    assert_eq!(stage, vec![OsStr::new("HOME")]);

    let session = crate::process::agent_session_environment_from(stage_source.iter().copied());
    for (name, _) in &session {
        assert!(
            !SIGNING_ENV_NAMES
                .iter()
                .any(|signing| name.as_os_str() == OsStr::new(signing)),
            "{name:?} reaches a stage session"
        );
    }
}

#[test]
fn build_cache_settings_are_captured_and_maven_opts_is_not() {
    let forwarded = [
        "GOPATH",
        "GOMODCACHE",
        "CCACHE_DIR",
        "GRADLE_USER_HOME",
        "XDG_CACHE_HOME",
        "GOPROXY",
        "GOFLAGS",
    ];
    for name in forwarded {
        assert!(is_allowed(OsStr::new(name)), "{name} is forwarded");
    }
    assert!(
        !is_allowed(OsStr::new("MAVEN_OPTS")),
        "MAVEN_OPTS can carry a proxy password"
    );
}

#[test]
fn every_location_the_stage_cache_tools_read_is_captured() {
    assert!(is_allowed(OsStr::new("NUGET_PACKAGES")));
    for name in crate::stage_cache::tool_host_names() {
        assert!(is_allowed(OsStr::new(name)), "{name} is forwarded");
    }
    assert!(!is_allowed(OsStr::new("SBT_OPTS")));
}

/// `relocated_homes` reads both in the daemon at every launch.
#[test]
fn the_locations_of_the_rust_tool_homes_are_captured() {
    let source = [
        ("CARGO_HOME", "/opt/cargo"),
        ("RUSTUP_HOME", "/opt/rustup"),
        ("CARGO_REGISTRY_TOKEN", "secret-canary"),
    ];
    let captured = DaemonEnvironment::capture_from(source).variables;
    let expected: Vec<(OsString, OsString)> = source[..2]
        .iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect();
    assert_eq!(captured, expected);
}

/// A confined criterion may read everything below the `RUSTUP_HOME` it gets.
#[test]
fn a_refused_tool_home_never_enters_the_daemon() {
    let temp = tempfile::TempDir::new().unwrap();
    let base = temp.path().canonicalize().unwrap();
    let (home, repo) = (base.join("home"), base.join("repo"));
    for dir in [&home, &repo] {
        std::fs::create_dir(dir).unwrap();
    }
    let scratch = base.join("scratch");
    let accepted = base.join("opt/cargo");
    for refused in [&home, &repo, &home.join(".claude/x"), Path::new("relative")] {
        let mut environment = DaemonEnvironment::capture_from([
            ("CARGO_HOME", accepted.as_os_str()),
            ("RUSTUP_HOME", refused.as_os_str()),
        ]);
        let dropped = environment.drop_refused_homes(Some(&home), &repo, Some(&scratch));

        assert_eq!(dropped, ["RUSTUP_HOME"], "{}", refused.display());
        let kept: Vec<(OsString, OsString)> = vec![("CARGO_HOME".into(), (&accepted).into())];
        assert_eq!(environment.variables, kept);

        let mut command = Command::new("true");
        crate::process::apply_stage_environment_from(&mut command, environment.variables);
        assert!(command.get_envs().all(|(name, _)| name != "RUSTUP_HOME"));
    }
    let mut environment = DaemonEnvironment::capture_from([("CARGO_HOME", &accepted)]);
    environment.drop_refused_homes(None, &repo, Some(&scratch));
    assert!(environment.variables.is_empty(), "no home to judge it by");
}

#[test]
fn a_goproxy_with_userinfo_is_not_captured() {
    let captured = |proxy: &str| {
        DaemonEnvironment::capture_from([("GOPROXY", proxy)])
            .variables
            .len()
    };
    assert_eq!(captured("https://user:secret@proxy.example,direct"), 0);
    assert_eq!(captured("user:token@proxy.example,direct"), 0);
    assert_eq!(captured("https://proxy.example/a@b,direct"), 1);
}

#[test]
fn every_agent_session_variable_survives_the_daemon_capture() {
    for name in crate::process::AGENT_SESSION_ENV_NAMES {
        assert!(
            is_allowed(OsStr::new(name)),
            "{name} reaches stage sessions but the daemon drops it"
        );
    }
}

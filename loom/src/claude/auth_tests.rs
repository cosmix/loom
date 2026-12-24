use super::*;
use std::os::unix::fs::PermissionsExt;
use tempfile::TempDir;

const LOGGED_IN_JSON: &str = r#"{"analyticsDisabled": false, "apiProvider": "firstParty", "authMethod": "claude.ai", "configDirectory": "/home/u/.claude", "email": "someone@example.com", "loggedIn": true, "orgId": "org-1234-secret", "orgName": "Secret Org Inc", "projectsDirectory": "/home/u/.claude/projects", "subscriptionType": "max"}"#;

const LOGGED_OUT_JSON: &str = r#"{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty", "analyticsDisabled": false, "projectsDirectory": "/home/u/.claude/projects", "configDirectory": "/home/u/.claude"}"#;

#[test]
fn logged_in_status_parses_to_logged_in() {
    assert_eq!(
        parse_auth_status(LOGGED_IN_JSON, true),
        AuthProbe::LoggedIn {
            method: "claude.ai".to_string()
        }
    );
}

#[test]
fn logged_out_status_is_not_logged_in_whatever_the_exit() {
    assert_eq!(
        parse_auth_status(LOGGED_OUT_JSON, true),
        AuthProbe::NotLoggedIn
    );
    assert_eq!(
        parse_auth_status(LOGGED_OUT_JSON, false),
        AuthProbe::NotLoggedIn
    );
}

#[test]
fn unparseable_output_is_unknown() {
    for exit_success in [true, false] {
        assert!(matches!(
            parse_auth_status("Error: something broke", exit_success),
            AuthProbe::Unknown(_)
        ));
        assert!(matches!(
            parse_auth_status("", exit_success),
            AuthProbe::Unknown(_)
        ));
        assert!(matches!(
            parse_auth_status(r#"{"authMethod": "claude.ai"}"#, exit_success),
            AuthProbe::Unknown(_)
        ));
    }
}

#[test]
fn probe_output_never_carries_identity() {
    let probe = parse_auth_status(LOGGED_IN_JSON, true);
    let rendered = format!("{probe:?}");
    for secret in ["someone@example.com", "org-1234-secret", "Secret Org Inc"] {
        assert!(!rendered.contains(secret), "{rendered}");
    }

    let malformed =
        r#"{"email": "someone@example.com", "orgName": "Secret Org Inc", "loggedIn": tru"#;
    let AuthProbe::Unknown(reason) = parse_auth_status(malformed, false) else {
        panic!("malformed JSON must be Unknown");
    };
    for secret in ["someone@example.com", "Secret Org Inc"] {
        assert!(!reason.contains(secret), "{reason}");
    }
}

/// A fake claude that is logged in only when `$<variable>` is non-empty.
fn write_fake_claude(dir: &TempDir, variable: &str) -> std::path::PathBuf {
    let script = dir.path().join("claude");
    let body = format!(
        "#!/bin/sh\nif [ -n \"${variable}\" ]; then\n  echo '{{\"loggedIn\": true, \"authMethod\": \"claude.ai\"}}'\n  exit 0\nfi\necho '{LOGGED_OUT_JSON}'\nexit 1\n"
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

/// Probe through `source`, retrying past the ETXTBSY fork/exec race on the
/// just-written script (it surfaces as `Unknown`; the fake never says that).
fn probe_retrying<T: Into<OsString> + Clone>(script: &Path, source: &[(T, T)]) -> AuthProbe {
    let mut probe = AuthProbe::Unknown(String::new());
    for _ in 0..50 {
        probe = stage_auth_status_from(script, source.iter().cloned());
        if !matches!(probe, AuthProbe::Unknown(_)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    probe
}

#[test]
fn stage_probe_sees_user() {
    let dir = TempDir::new().unwrap();
    let script = write_fake_claude(&dir, "USER");
    let home = dir.path().to_str().unwrap();

    let with_user = [("HOME", home), ("PATH", "/usr/bin:/bin"), ("USER", "alice")];
    assert_eq!(
        probe_retrying(&script, &with_user),
        AuthProbe::LoggedIn {
            method: "claude.ai".to_string()
        }
    );

    let without_user = [("HOME", home), ("PATH", "/usr/bin:/bin")];
    assert_eq!(
        probe_retrying(&script, &without_user),
        AuthProbe::NotLoggedIn
    );
}

#[test]
fn missing_claude_binary_is_unknown_without_output() {
    let probe = stage_auth_status_from(
        Path::new("/nonexistent/claude-xyz"),
        [("PATH", "/usr/bin:/bin")],
    );
    assert!(matches!(probe, AuthProbe::Unknown(_)), "{probe:?}");
}

fn held_key() -> SignInEnv {
    SignInEnv::from_source([("ANTHROPIC_API_KEY", "invented-key-value")])
}

#[test]
fn stage_probe_sees_a_key_in_its_source() {
    let dir = TempDir::new().unwrap();
    let script = write_fake_claude(&dir, "ANTHROPIC_API_KEY");
    let host = [("HOME", "/nonexistent"), ("PATH", "/usr/bin:/bin")];
    let logged_in = AuthProbe::LoggedIn {
        method: "claude.ai".to_string(),
    };

    let mut with_key = host.to_vec();
    with_key.push(("ANTHROPIC_API_KEY", "invented-key-value"));
    assert_eq!(probe_retrying(&script, &with_key), logged_in);

    // The composition `stage_auth_status` uses: `main` has emptied the host part.
    let host = host.map(|(name, value)| (OsString::from(name), OsString::from(value)));
    let composed: Vec<_> = with_sign_in(host.clone(), &held_key()).collect();
    assert_eq!(probe_retrying(&script, &composed), logged_in);

    let signed_out: Vec<_> = with_sign_in(host, &SignInEnv::default()).collect();
    assert_eq!(probe_retrying(&script, &signed_out), AuthProbe::NotLoggedIn);
}

#[test]
fn a_login_that_works_without_the_key_keeps_the_key_out_of_sessions() {
    let session = session_sign_in_from(held_key(), || AuthProbe::LoggedIn {
        method: "claude.ai".to_string(),
    });
    assert!(session.is_empty(), "{session:?}");
}

#[test]
fn a_missing_login_or_an_inconclusive_probe_gives_sessions_the_key() {
    for probe in [
        AuthProbe::NotLoggedIn,
        AuthProbe::Unknown("timed out".to_string()),
    ] {
        let session = session_sign_in_from(held_key(), || probe.clone());
        assert_eq!(session.pairs(), held_key().pairs(), "{probe:?}");
    }
}

#[test]
fn nothing_held_runs_no_probe() {
    let session = session_sign_in_from(SignInEnv::default(), || panic!("must not probe"));
    assert!(session.is_empty());
}

#[test]
fn the_probe_looks_for_the_login_in_the_moved_config_directory() {
    let source = [
        ("HOME", "/home/user"),
        ("ANTHROPIC_API_KEY", "invented-key"),
    ]
    .map(|(name, value)| (OsString::from(name), OsString::from(value)));
    let moved = probe_environment(source.clone(), Some(Path::new("/moved")));
    assert!(moved.contains(&("CLAUDE_CONFIG_DIR".into(), "/moved".into())));
    assert!(!moved.iter().any(|(name, _)| name == "ANTHROPIC_API_KEY"));

    let default = probe_environment(source, None);
    assert!(!default.iter().any(|(name, _)| name == "CLAUDE_CONFIG_DIR"));
}

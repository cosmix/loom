//! Contract: the stage login probe runs claude with the operator's API key.

use super::auth::{stage_auth_status_from, AuthProbe};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::TempDir;

const INVENTED_KEY: &str = "invented-key-for-the-probe-contract";

/// A fake claude that is logged in only when it sees the invented key.
fn write_fake_claude(dir: &Path) -> PathBuf {
    let script = dir.join("claude");
    let body = format!(
        r#"#!/bin/sh
if [ "$ANTHROPIC_API_KEY" = "{INVENTED_KEY}" ]; then
    echo '{{"loggedIn": true, "authMethod": "api_key"}}'
    exit 0
fi
echo '{{"loggedIn": false, "authMethod": "none"}}'
exit 1
"#
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

/// Probe through `source`, retrying past the ETXTBSY fork/exec race on the
/// just-written script (it surfaces as `Unknown`; the fake never says that).
fn probe_retrying(script: &Path, source: &[(&str, &str)]) -> AuthProbe {
    let mut probe = AuthProbe::Unknown(String::new());
    for _ in 0..50 {
        probe = stage_auth_status_from(script, source.iter().copied());
        if !matches!(probe, AuthProbe::Unknown(_)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    probe
}

#[test]
fn stage_probe_sees_an_api_key() {
    let dir = TempDir::new().unwrap();
    let script = write_fake_claude(dir.path());
    let home = dir.path().to_str().unwrap();

    let without_key = [("HOME", home), ("PATH", "/usr/bin:/bin")];
    assert_eq!(
        probe_retrying(&script, &without_key),
        AuthProbe::NotLoggedIn,
        "the fake claude must report a login only for the key"
    );

    let with_key = [
        ("HOME", home),
        ("PATH", "/usr/bin:/bin"),
        ("ANTHROPIC_API_KEY", INVENTED_KEY),
    ];
    assert_eq!(
        probe_retrying(&script, &with_key),
        AuthProbe::LoggedIn {
            method: "api_key".to_string()
        },
        "the stage probe must give claude the API key of its source"
    );
}

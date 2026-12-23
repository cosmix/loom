// Codex 0.179.0 feature list and prompt-input output, 2026-12-23; no model run.
use std::ffi::OsString;

use super::app_server_args;

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

#[test]
fn off_removes_the_subagent_tools() {
    assert_eq!(
        app_server_args(false),
        os(&[
            "app-server",
            "-c",
            "agents.enabled=false",
            "--disable",
            "multi_agent",
            "--disable",
            "multi_agent_v2",
            "--listen",
            "stdio://",
        ])
    );
}

#[test]
fn on_enables_and_never_disables() {
    let args = app_server_args(true);
    let expected = os(&[
        "app-server",
        "-c",
        "agents.enabled=true",
        "--enable",
        "multi_agent",
        "--listen",
        "stdio://",
    ]);
    assert_eq!(args, expected);
    assert_eq!(args.first(), Some(&OsString::from("app-server")));
    assert!(args.ends_with(&os(&["--listen", "stdio://"])));
    assert!(!args.contains(&OsString::from("--disable")));
    assert!(args
        .windows(2)
        .any(|pair| pair == os(&["-c", "agents.enabled=true"])));
    assert!(args
        .windows(2)
        .any(|pair| pair == os(&["--enable", "multi_agent"])));
    assert_ne!(args, app_server_args(false));
}

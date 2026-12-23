//! Contracts of stage native-subagents; written by its contract writer.
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use super::{app_server_args, BoundarySpec, ProviderLaunch};

fn has_pair(args: &[OsString], flag: &str, value: &str) -> bool {
    args.windows(2).any(|pair| {
        pair[0].as_os_str() == OsStr::new(flag) && pair[1].as_os_str() == OsStr::new(value)
    })
}

fn has_arg(args: &[OsString], arg: &str) -> bool {
    args.iter().any(|a| a.as_os_str() == OsStr::new(arg))
}

fn assert_common_shape(args: &[OsString]) {
    assert_eq!(
        args.first(),
        Some(&OsString::from("app-server")),
        "{args:?}"
    );
    let tail = [OsString::from("--listen"), OsString::from("stdio://")];
    assert!(args.ends_with(&tail), "{args:?}");
}

fn assert_off_form(args: &[OsString]) {
    assert!(has_pair(args, "-c", "agents.enabled=false"), "{args:?}");
    assert!(has_pair(args, "--disable", "multi_agent"), "{args:?}");
    assert!(has_pair(args, "--disable", "multi_agent_v2"), "{args:?}");
    assert!(!has_arg(args, "--enable"), "{args:?}");
    assert!(!has_arg(args, "agents.enabled=true"), "{args:?}");
}

fn assert_on_form(args: &[OsString]) {
    assert!(has_pair(args, "-c", "agents.enabled=true"), "{args:?}");
    assert!(!has_arg(args, "--disable"), "{args:?}");
    assert!(!has_arg(args, "agents.enabled=false"), "{args:?}");
}

fn assert_launch_matches(subagents: bool) {
    let expected = app_server_args(subagents);
    let provider = ProviderLaunch::codex(
        PathBuf::from("/nonexistent/.codex"),
        PathBuf::from("/nonexistent/codex"),
        subagents,
    );
    assert_eq!(
        provider.args, expected,
        "ProviderLaunch::codex({subagents})"
    );
    let spec = BoundarySpec {
        worktree: PathBuf::from("/nonexistent/worktree"),
        launch: ProviderLaunch::codex(
            PathBuf::from("/nonexistent/.codex"),
            PathBuf::from("/nonexistent/codex"),
            subagents,
        ),
        proxy_socket: PathBuf::from("/nonexistent/proxy.sock"),
        loom_program: PathBuf::from("/nonexistent/loom"),
        stage_cache: None,
        invocation: "inv-contract".to_string(),
    };
    assert_eq!(
        spec.launch.args, expected,
        "BoundarySpec::codex({subagents})"
    );
}

#[test]
fn launch_off_disables_subagents() {
    let off = app_server_args(false);
    let on = app_server_args(true);
    assert_off_form(&off);
    assert_on_form(&on);
    assert_common_shape(&off);
    assert_common_shape(&on);
    assert_launch_matches(false);
    assert_launch_matches(true);
}

//! Tests for read-only prerequisites.

use std::fs;
use std::sync::Arc;

use serde_json::{json, Value};
use tempfile::TempDir;
use tungstenite::Message;

use super::hosted::config::HostedConfig;
use super::launch::start_hosted;
use super::prereq::{collect_problems, hosted_warnings, sandbox_problem, ReadOnly};
use super::tests::support::{connect_ws_as, post_as, project, read_until, skip, status};
use super::wire::server::{MissingPrereq, PrereqKind};
use super::RunningServer;
use crate::claude::auth::AuthProbe;
use crate::planning::runtime::{create_runtime_dir, server_runtime_paths};
use crate::planning::sections::normalized_hash;

#[test]
fn read_only_reflects_and_preserves_problems() {
    let empty = ReadOnly::from_problems(vec![]);
    assert!(!empty.is_read_only());
    assert!(empty.problems().is_empty());

    let expected = MissingPrereq {
        what: PrereqKind::Tmux,
        message: "missing".into(),
        fix: "install".into(),
    };
    let state = ReadOnly::from_problems(vec![expected.clone()]);
    assert!(state.is_read_only());
    assert_eq!(state.problems(), &[expected]);
}

#[test]
fn reports_missing_tools_and_sandbox_in_order() {
    let problems = collect_problems(false, None, Some("sandbox problem".into()));
    assert_eq!(
        problems,
        vec![
            MissingPrereq {
                what: PrereqKind::Tmux,
                message: "tmux is not on PATH".into(),
                fix: "Install tmux".into()
            },
            MissingPrereq {
                what: PrereqKind::Claude,
                message: "claude is not on PATH".into(),
                fix: "Install Claude Code".into()
            },
            MissingPrereq {
                what: PrereqKind::Sandbox,
                message: "sandbox problem".into(),
                fix: "Install bubblewrap and socat".into()
            },
        ]
    );
}

#[test]
fn auth_outcomes_control_login_problem() {
    assert!(collect_problems(
        true,
        Some(AuthProbe::LoggedIn {
            method: "test".into()
        }),
        None
    )
    .is_empty());
    let logged_out = collect_problems(true, Some(AuthProbe::NotLoggedIn), None);
    assert_eq!(
        logged_out[0],
        MissingPrereq {
            what: PrereqKind::ClaudeLogin,
            message: "Claude Code is not logged in".into(),
            fix: "Run claude auth login".into(),
        }
    );
    let unknown = collect_problems(true, Some(AuthProbe::Unknown("timed out".into())), None);
    assert_eq!(
        unknown[0],
        MissingPrereq {
            what: PrereqKind::ClaudeLogin,
            message: "could not determine the Claude Code login (timed out)".into(),
            fix: "Run claude auth login".into(),
        }
    );
}

#[test]
fn a_disabled_sandbox_skips_the_prerequisite_probe() {
    let probe = || Some("bwrap is missing".to_string());
    assert_eq!(
        sandbox_problem(true, probe),
        Some("bwrap is missing".into())
    );
    assert_eq!(sandbox_problem(false, || unreachable!("probed")), None);
    assert!(collect_problems(true, None, sandbox_problem(false, probe))
        .iter()
        .all(|problem| problem.what != PrereqKind::Sandbox));
}

#[test]
fn test_hosted_warnings_include_each_problem_and_fix() {
    let problems = collect_problems(false, None, Some("bubblewrap\n\u{202e}is missing.".into()));
    assert_eq!(
        serde_json::to_value(hosted_warnings(&problems)).unwrap(),
        json!([
            {"event": "warning", "message": "tmux is not on PATH. Install tmux"},
            {"event": "warning", "message": "claude is not on PATH. Install Claude Code"},
            {"event": "warning", "message": "bubblewrap is missing. Install bubblewrap and socat"},
        ]),
    );
    assert!(hosted_warnings(&[]).is_empty());
}

fn serve_without_claude(project: &TempDir) -> RunningServer {
    let mut config = HostedConfig::for_tests(project.path().to_owned());
    config.superowners = vec!["ada".into()];
    config.summaries_auto = false;
    let (runtime, _) = server_runtime_paths(&config.repository).expect("resolve runtime");
    create_runtime_dir(&runtime).expect("create runtime");
    start_hosted(
        Arc::new(config),
        runtime,
        Arc::default(),
        Box::new(|| ReadOnly::from_problems(collect_problems(true, None, None))),
    )
    .and_then(RunningServer::loaded)
    .expect("load the hosted planner")
}

#[test]
fn test_hosted_without_claude_allows_saves_and_refuses_chat_start() {
    if skip("test_hosted_without_claude_allows_saves_and_refuses_chat_start") {
        return;
    }
    let project = project();
    let doc = project.path().join("doc/product/alpha/index.md");
    fs::create_dir_all(doc.parent().unwrap()).unwrap();
    fs::write(&doc, "# Alpha\n").unwrap();
    let server = serve_without_claude(&project);

    let path = format!(
        "/api/save?path=product/alpha/index.md&hash={}",
        normalized_hash("# Alpha\n"),
    );
    let saved = post_as(
        &server,
        "ada",
        &path,
        "text/plain; charset=utf-8",
        "# Edited\n",
    );
    let mut socket = connect_ws_as(&server, "ada");
    let hello: Value = serde_json::from_str(&read_until(&mut socket, "hello")).unwrap();
    let start = json!({
        "type": "chat", "command": "start", "client_id": "c1", "feature": "alpha",
        "text": "Plan the next step.", "attachments": [],
    });
    socket.send(Message::text(start.to_string())).unwrap();
    let result = loop {
        let frame: Value = serde_json::from_str(&read_until(&mut socket, "chat")).unwrap();
        if frame["frame"] == "result" && frame["client_id"] == "c1" {
            break frame;
        }
    };
    drop(socket);
    server.stop().expect("stop hosted planner");

    assert_eq!(status(&saved), 200, "{saved}");
    assert_eq!(fs::read_to_string(doc).unwrap(), "# Edited\n");
    let message = "Claude is not available on this planner. Contact your administrator.";
    assert_eq!(
        hello["server"]["read_only"],
        json!([{ "what": "claude", "message": message, "fix": "" }]),
    );
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["error"], message, "{result}");
}

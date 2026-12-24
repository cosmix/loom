//! The configured `ask.*_effort` reaches each backend's command line.

use super::backend::ProcessLane;
use super::{configured_ask_effort, AskRequest, Backend};
use crate::user_config::redirect_user_config;

#[test]
fn unset_efforts_keep_each_backends_arguments() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        configured_ask_effort(dir.path(), Backend::Claude),
        "default"
    );
    assert_eq!(configured_ask_effort(dir.path(), Backend::Codex), "low");
    assert_eq!(configured_ask_effort(dir.path(), Backend::Agy), "low");
    let claude = ProcessLane::Claude.args("haiku", "default");
    assert!(!claude.iter().any(|arg| arg == "--effort"), "{claude:?}");
}

#[test]
fn configured_efforts_reach_the_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let user = dir.path().join("user.toml");
    std::fs::write(&user, "[ask]\ncodex_effort = \"high\"\n").unwrap();
    let _redirect = redirect_user_config(user);
    assert_eq!(configured_ask_effort(dir.path(), Backend::Codex), "high");
    let codex = ProcessLane::Codex.args("gpt-6-luna", "high");
    assert!(codex.ends_with(&["-c".into(), "model_reasoning_effort=high".into()]));
    let claude = ProcessLane::Claude.args("haiku", "max");
    assert!(claude.ends_with(&["--effort".into(), "max".into()]));
}

#[test]
fn an_effort_the_chosen_agy_model_refuses_is_named() {
    let request = |model: &str| AskRequest {
        question: "q".into(),
        backend: Backend::Agy,
        model: Some(model.into()),
        effort: "xhigh".into(),
        timeout: std::time::Duration::from_secs(1),
    };
    let error = request("gemini-4-carbon").model().unwrap_err().to_string();
    assert!(error.contains("ask.agy_effort"), "{error}");
    assert!(error.contains("low, medium, high"), "{error}");
    assert!(request("gemini-helium").model().is_ok());
}

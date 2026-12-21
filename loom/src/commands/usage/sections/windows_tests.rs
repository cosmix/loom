use super::super::test_request::request;
use super::*;
use crate::commands::usage::transcript::{Entry, Scope};

#[test]
fn windows_exclude_synthetic_requests_just_like_totals() {
    let transcript = Transcript {
        path: std::path::PathBuf::from("test.jsonl"),
        scope: Scope::Main,
        project_slug: "project".to_owned(),
        project_path: None,
        session_id: "session-1".to_owned(),
        agent_id: None,
        agent_type: None,
        agent_type_from_sidecar: false,
        parent_agent_id: None,
        requested_model: None,
        stage_id: None,
        loom_session_id: None,
        first_user_entry: None,
        rule5_preamble_in_hook_context: false,
        entries: vec![
            Entry::Assistant(Box::new(request("claude-sonnet-5-6", 100))),
            Entry::Assistant(Box::new(request(SYNTHETIC_MODEL, 999))),
        ],
        attachments: Vec::new(),
        diagnostics: Default::default(),
    };

    let report = build(&[transcript], Windowing::FiveHour);
    assert_eq!(report.totals.requests, 1);
    assert_eq!(report.totals.fresh_input, 100);
    assert_eq!(report.windows.len(), 1);
    assert_eq!(report.windows[0].requests, 1);
}

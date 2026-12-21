//! Tests of parent_model against a subagent parent's first real model.

use super::tests::transcript;
use super::*;

/// A subagent transcript parsed from JSONL, one assistant row per entry of
/// `models`, so `first_model` is captured the way `loom usage` captures it.
fn parsed_lead(id: &str, models: &[&str]) -> Transcript {
    let rows: String = models
        .iter()
        .enumerate()
        .map(|(at, model)| {
            let row = serde_json::json!({
                "type": "assistant",
                "timestamp": "2026-08-02T00:00:00Z",
                "message": {"id": format!("m{at}"), "model": model, "usage": {"output_tokens": 1}},
            });
            format!("{row}\n")
        })
        .collect();
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("lead.jsonl");
    std::fs::write(&path, rows).expect("write the lead transcript");
    let file = crate::commands::usage::discovery::DiscoveredFile {
        path,
        project_slug: "project".to_owned(),
        scope: Scope::Subagent,
        session_id: "session-1".to_owned(),
        agent_id: Some(id.to_owned()),
    };
    let range = crate::commands::usage::time_range::TimeRange {
        since: "2026-01-01T00:00:00Z".parse().expect("a timestamp"),
        until: None,
    };
    crate::commands::usage::transcript::parse(&file, &range).expect("parse the lead transcript")
}

/// A member of `lead` on `claude-sonnet-5-6`, scored against a main session that
/// ran the same model, so a wrong fall back to the main session would read `same`.
fn parent_match_of(lead: Transcript) -> ParentModelMatch {
    let main = transcript(Scope::Main, "session-1", None, &["claude-sonnet-5-6"]);
    let mut member = transcript(Scope::Subagent, "session-1", None, &["claude-sonnet-5-6"]);
    member.agent_id = Some("member".to_owned());
    member.parent_agent_id = lead.agent_id.clone();
    let all = [lead, member];
    let index = SubagentIndex::new(&all);
    parent_matches(&[&all[1]], &parent_models(&[main]), &index)
}

/// A parent subagent that never made a real request has no model to compare
/// with: its member scores `unknown`, not against the main session's model.
#[test]
fn a_member_of_a_parent_with_only_synthetic_rows_scores_unknown() {
    let matches = parent_match_of(parsed_lead("lead", &[SYNTHETIC_MODEL]));

    assert_eq!(
        (matches.same, matches.different, matches.unknown),
        (0, 0, 1)
    );
}

/// The parent's first real model stands in for a synthetic row before it.
#[test]
fn a_member_is_compared_with_its_parents_first_real_model() {
    let matches = parent_match_of(parsed_lead("lead", &[SYNTHETIC_MODEL, "claude-sonnet-5-6"]));

    assert_eq!(
        (matches.same, matches.different, matches.unknown),
        (1, 0, 0)
    );
}

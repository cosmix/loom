//! Team membership, parent cycles and the session boundary of the agent tree.

use super::*;
use crate::commands::usage::transcript::{Entry, Request};
use crate::provider_data::claude::ClaudeUsage;

const LEAD: &str = "loom-lead-engineer";
const ENG: &str = "loom-software-engineer";

fn request(output: u64) -> Entry {
    let usage = ClaudeUsage {
        output,
        ..ClaudeUsage::default()
    };
    Entry::Assistant(Box::new(Request {
        message_id: None,
        timestamp: chrono::Utc::now(),
        model: "claude-sonnet-5-6".to_owned(),
        usage,
        tool_uses: Vec::new(),
        thinking_chars: 0,
        text_chars: 0,
        normalization: Default::default(),
    }))
}

/// A subagent of session `s1` with one request of `output` tokens.
fn agent(id: &str, kind: &str, parent: Option<&str>, output: u64) -> Transcript {
    Transcript {
        path: std::path::PathBuf::from("test.jsonl"),
        scope: Scope::Subagent,
        project_slug: "project".to_owned(),
        project_path: None,
        session_id: "s1".to_owned(),
        agent_id: Some(id.to_owned()),
        agent_type: Some(kind.to_owned()),
        agent_type_from_sidecar: false,
        parent_agent_id: parent.map(str::to_owned),
        requested_model: None,
        stage_id: None,
        loom_session_id: None,
        first_user_entry: None,
        rule5_preamble_in_hook_context: false,
        entries: vec![request(output)],
        attachments: Vec::new(),
        diagnostics: Default::default(),
    }
}

fn teams(transcripts: &[Transcript]) -> Vec<TeamRow> {
    build_teams(&SubagentIndex::new(transcripts))
}

fn row<'a>(rows: &'a [TeamRow], lead: &str) -> &'a TeamRow {
    rows.iter()
        .find(|row| row.lead_agent_id == lead)
        .unwrap_or_else(|| panic!("no team row for {lead} in {rows:?}"))
}

#[test]
fn nested_members_count_once_and_the_lead_is_excluded() {
    let rows = teams(&[
        agent("lead", LEAD, None, 100),
        agent("one", ENG, Some("lead"), 10),
        agent("two", "Explore", Some("lead"), 20),
        agent("deep", ENG, Some("one"), 30),
    ]);

    let lead = row(&rows, "lead");
    assert_eq!(lead.members, 3);
    assert_eq!(lead.member_types, ["Explore", ENG]);
    assert_eq!(lead.lead.usage.output, 100);
    assert_eq!(lead.team.usage.output, 60);
    let one = row(&rows, "one");
    assert_eq!(one.members, 1, "a non-lead type with members has a row");
    assert_eq!(one.team.usage.output, 30);
    assert_eq!(rows.len(), 2);
}

#[test]
fn a_lead_that_spawned_nobody_is_a_team_of_zero() {
    let rows = teams(&[agent("lead", LEAD, None, 5), agent("w", ENG, None, 5)]);

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].members, 0);
    assert!(rows[0].member_types.is_empty());
    assert_eq!(rows[0].team.usage.output, 0);
}

#[test]
fn a_self_parent_terminates_and_joins_no_team() {
    let transcripts = [agent("a", LEAD, Some("a"), 5)];
    let index = SubagentIndex::new(&transcripts);

    assert!(index.parent_of(&transcripts[0]).is_none());
    assert_eq!(build_teams(&index)[0].members, 0);
}

#[test]
fn a_cycle_is_cut_and_keeps_the_agent_hanging_off_it() {
    let transcripts = [
        agent("t", ENG, Some("a"), 7),
        agent("a", ENG, Some("b"), 5),
        agent("b", ENG, Some("a"), 5),
    ];
    let index = SubagentIndex::new(&transcripts);

    assert!(index.parent_of(&transcripts[1]).is_none());
    assert!(index.parent_of(&transcripts[2]).is_none());
    let rows = build_teams(&index);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].lead_agent_id, "a");
    assert_eq!(rows[0].members, 1);
    assert_eq!(rows[0].team.usage.output, 7);
}

#[test]
fn a_parent_in_another_session_or_project_is_ignored() {
    let mut other_session = agent("m", ENG, Some("lead"), 5);
    other_session.session_id = "s2".to_owned();
    let mut other_project = agent("n", ENG, Some("lead"), 5);
    other_project.project_slug = "elsewhere".to_owned();

    let rows = teams(&[agent("lead", LEAD, None, 5), other_session, other_project]);

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].members, 0);
}

#[test]
fn rows_sort_by_team_cost_then_lead_id() {
    let rows = teams(&[
        agent("c", LEAD, None, 5),
        agent("b", LEAD, None, 5),
        agent("z", LEAD, None, 5),
        agent("member", ENG, Some("z"), 50),
    ]);

    let order: Vec<&str> = rows.iter().map(|row| row.lead_agent_id.as_str()).collect();
    assert_eq!(order, ["z", "b", "c"]);
}

#[test]
fn a_team_without_a_request_in_the_window_is_not_listed() {
    let mut lead = agent("lead", LEAD, None, 5);
    lead.entries.clear();
    let mut member = agent("m", ENG, Some("lead"), 5);
    assert_eq!(teams(&[lead.clone(), member.clone()])[0].members, 1);

    member.entries.clear();

    assert!(teams(&[lead, member]).is_empty());
}

#[test]
fn team_lines_name_members_and_leave_out_empty_figures() {
    let mut lead = agent("lead", LEAD, None, 5);
    lead.stage_id = Some("stage-a".to_owned());
    let rows = teams(&[
        lead,
        agent("m", ENG, Some("lead"), 5),
        agent("solo", LEAD, None, 5),
    ]);

    let full = team_line(row(&rows, "lead"));
    assert!(full.starts_with(&format!("    {LEAD} / lead: 1 members [{ENG}], lead S2 ")));
    assert!(full.contains(", team input 0, output 5, S2 "), "{full}");
    assert!(full.ends_with(", stage stage-a"), "{full}");
    let empty = team_line(row(&rows, "solo"));
    assert!(empty.starts_with(&format!("    {LEAD} / solo: 0 members, lead S2 ")));
    assert!(!empty.contains("team") && !empty.contains('['), "{empty}");
}

/// The main transcript of session `s1` in `project`, with one request on `model`.
fn main_session(project: &str, model: &str) -> Transcript {
    let mut entry = request(5);
    if let Entry::Assistant(request) = &mut entry {
        request.model = model.to_owned();
    }
    Transcript {
        scope: Scope::Main,
        project_slug: project.to_owned(),
        agent_id: None,
        agent_type: None,
        entries: vec![entry],
        ..agent("main", ENG, None, 5)
    }
}

#[test]
fn a_parentless_agent_is_compared_with_the_main_session_of_its_own_project() {
    let mut member = agent("m", ENG, None, 5);
    member.project_slug = "p2".to_owned();

    let report = super::super::agents::build(&[
        main_session("p1", "claude-opus-5-6"),
        main_session("p2", "claude-sonnet-5-6"),
        member,
    ]);

    let matches = report.parent_model;
    assert_eq!(
        (matches.same, matches.different, matches.unknown),
        (1, 0, 0)
    );
}

#[test]
fn a_team_line_carries_no_control_byte_from_any_field() {
    let hostile = |name: &str| format!("{name}\u{1b}]0;x\u{7}\r\n\u{0}\u{85}");
    let mut lead = agent("lead", LEAD, None, 5);
    lead.agent_id = Some(hostile("lead"));
    lead.agent_type = Some(hostile("type"));
    lead.stage_id = Some(hostile("stage"));
    let mut member = agent("m", ENG, Some(&hostile("lead")), 5);
    member.agent_type = Some(hostile("member"));
    let rows = teams(&[lead, member]);
    assert_eq!(rows.len(), 1, "{rows:?}");

    let line = team_line(&rows[0]);

    assert!(!line.chars().any(char::is_control), "{line:?}");
    for part in ["type", "lead", "member", "stage"] {
        assert!(line.contains(part), "{line:?}");
    }
}

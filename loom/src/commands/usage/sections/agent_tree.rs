//! Which agent spawned which, and what each lead's team cost. The parent id
//! comes from the sidecar, an untrusted file: it counts only within the
//! member's own project and session, and a parent cycle is cut before any walk.

use std::collections::{BTreeSet, HashMap};

use crate::commands::usage::accounting::UsageSummary;
use crate::commands::usage::transcript::{Scope, Transcript};
use crate::commands::usage::transcript_types::SYNTHETIC_MODEL;
use crate::context::untrusted::inline_safe;

use super::agents::agent_type;
use super::fmt::{format_f64, format_u64, heading};

/// A team of this type is listed also when it spawned nobody.
const LEAD_AGENT_TYPE: &str = "loom-lead-engineer";

/// One lead and every agent below it. Summing `team` across rows counts a
/// nested member once per lead above it.
#[derive(Debug, serde::Serialize)]
pub struct TeamRow {
    pub lead_agent_id: String,
    pub lead_agent_type: String,
    pub stage_id: Option<String>,
    pub members: usize,
    /// Distinct and sorted.
    pub member_types: Vec<String>,
    /// The lead's own requests.
    pub(crate) lead: UsageSummary,
    /// Every direct and indirect member, the lead excluded.
    pub(crate) team: UsageSummary,
}

/// (project directory, session id, agent id).
type AgentKey<'a> = (&'a str, &'a str, &'a str);

/// Every subagent transcript and its effective parent. Built from all parsed
/// transcripts, so a lead with no request in the window still parents members.
pub(super) struct SubagentIndex<'a> {
    agents: Vec<&'a Transcript>,
    positions: HashMap<AgentKey<'a>, usize>,
    /// Position of each agent's parent; `None` for an agent on a parent cycle.
    parents: Vec<Option<usize>>,
}

impl<'a> SubagentIndex<'a> {
    pub(super) fn new(transcripts: &'a [Transcript]) -> Self {
        let agents: Vec<&Transcript> = transcripts
            .iter()
            .filter(|item| item.scope == Scope::Subagent && item.agent_id.is_some())
            .collect();
        let positions: HashMap<AgentKey, usize> = agents
            .iter()
            .enumerate()
            .filter_map(|(at, item)| Some((key(item, item.agent_id.as_deref()?), at)))
            .collect();
        let named = agents
            .iter()
            .map(|item| {
                let parent = item.parent_agent_id.as_deref()?;
                positions.get(&key(item, parent)).copied()
            })
            .collect();
        Self {
            agents,
            positions,
            parents: without_cycles(named),
        }
    }

    /// The transcript of the agent that spawned `transcript`, when known.
    pub(super) fn parent_of(&self, transcript: &Transcript) -> Option<&'a Transcript> {
        let id = transcript.agent_id.as_deref()?;
        let at = *self.positions.get(&key(transcript, id))?;
        self.parents[at].map(|parent| self.agents[parent])
    }

    /// Each agent's direct and indirect members, by position.
    fn members(&self) -> Vec<Vec<usize>> {
        let mut members = vec![Vec::new(); self.agents.len()];
        for member in 0..self.agents.len() {
            let mut above = self.parents[member];
            while let Some(lead) = above {
                members[lead].push(member);
                above = self.parents[lead];
            }
        }
        members
    }
}

fn key<'a>(transcript: &'a Transcript, agent_id: &'a str) -> AgentKey<'a> {
    (&transcript.project_slug, &transcript.session_id, agent_id)
}

#[derive(Clone, Copy, PartialEq)]
enum Visit {
    Unvisited,
    OnPath,
    Done,
}

/// Drops the parent of every node that lies on a cycle (a self-parent is a
/// cycle of one). A node whose parent lies on a cycle keeps it. Each node is
/// walked once.
fn without_cycles(mut parents: Vec<Option<usize>>) -> Vec<Option<usize>> {
    let mut state = vec![Visit::Unvisited; parents.len()];
    let mut path = Vec::new();
    for start in 0..parents.len() {
        let mut next = Some(start);
        while let Some(node) = next.filter(|node| state[*node] == Visit::Unvisited) {
            state[node] = Visit::OnPath;
            path.push(node);
            next = parents[node];
        }
        if let Some(entry) = next.filter(|node| state[*node] == Visit::OnPath) {
            let from = path.iter().position(|node| *node == entry).unwrap_or(0);
            for node in &path[from..] {
                parents[*node] = None;
            }
        }
        for node in path.drain(..) {
            state[node] = Visit::Done;
        }
    }
    parents
}

/// One row per agent that has members or is a lead engineer, listed when it or
/// a member made a request in the window. Membership ignores the window.
pub(super) fn build_teams(index: &SubagentIndex<'_>) -> Vec<TeamRow> {
    let mut teams: Vec<TeamRow> = index
        .members()
        .into_iter()
        .enumerate()
        .filter_map(|(at, members)| {
            let members: Vec<&Transcript> = members.iter().map(|m| index.agents[*m]).collect();
            team_row(index.agents[at], &members)
        })
        .collect();
    teams.sort_by(|left, right| {
        right
            .team
            .accounting
            .s2
            .total_cmp(&left.team.accounting.s2)
            .then_with(|| left.lead_agent_id.cmp(&right.lead_agent_id))
    });
    teams
}

fn team_row(lead: &Transcript, members: &[&Transcript]) -> Option<TeamRow> {
    let lead_agent_type = agent_type(lead);
    let is_team = !members.is_empty() || lead_agent_type == LEAD_AGENT_TYPE;
    let active = std::iter::once(&lead)
        .chain(members)
        .any(|item| item.requests().next().is_some());
    if !is_team || !active {
        return None;
    }
    let member_types: BTreeSet<String> = members.iter().map(|item| agent_type(item)).collect();
    Some(TeamRow {
        lead_agent_id: lead.agent_id.clone()?,
        lead_agent_type,
        stage_id: lead.stage_id.clone(),
        members: members.len(),
        member_types: member_types.into_iter().collect(),
        lead: usage_of(&[lead]),
        team: usage_of(members),
    })
}

fn usage_of(transcripts: &[&Transcript]) -> UsageSummary {
    let mut summary = UsageSummary::default();
    for request in transcripts.iter().flat_map(|item| item.requests()) {
        if request.model != SYNTHETIC_MODEL {
            summary.add(&request.usage);
        }
    }
    summary
}

pub(super) fn render_teams(teams: &[TeamRow]) {
    if teams.is_empty() {
        return;
    }
    heading("Teams");
    for team in teams {
        println!("{}", team_line(team));
    }
}

// Types, ids and stage are transcript or ledger text, so each goes through
// `inline_safe` before it reaches the terminal.
fn team_line(row: &TeamRow) -> String {
    let mut line = format!(
        "    {} / {}: {} members",
        inline_safe(&row.lead_agent_type),
        inline_safe(&row.lead_agent_id),
        row.members
    );
    if row.members > 0 {
        let types: Vec<String> = row
            .member_types
            .iter()
            .map(|kind| inline_safe(kind).to_string())
            .collect();
        line.push_str(&format!(" [{}]", types.join(", ")));
    }
    line.push_str(&format!(", lead S2 {}", format_f64(row.lead.accounting.s2)));
    if row.members > 0 {
        line.push_str(&format!(
            ", team input {}, output {}, S2 {}",
            format_u64(row.team.usage.input),
            format_u64(row.team.usage.output),
            format_f64(row.team.accounting.s2)
        ));
    }
    if let Some(stage) = &row.stage_id {
        line.push_str(&format!(", stage {}", inline_safe(stage)));
    }
    line
}

#[cfg(test)]
#[path = "agent_tree_tests.rs"]
mod tests;

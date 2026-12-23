//! Makes small, expensive workers visible before their work is normalized into
//! aggregate totals. Loom's hook ledger is authoritative for agent type, the
//! Claude Code sidecar fills a missing ledger row, and prompt inference is a
//! best-effort fallback for transcripts with neither.

use std::collections::{BTreeMap, BTreeSet};

use crate::commands::usage::accounting::UsageSummary;
use crate::commands::usage::transcript::{Scope, Transcript};
use crate::commands::usage::transcript_types::SYNTHETIC_MODEL;
use crate::context::untrusted::inline_safe;

use super::agent_tree::{self, SubagentIndex, TeamRow};
use super::fmt::{format_f64, format_u64, heading, no_data, row};

#[derive(Debug, serde::Serialize)]
pub struct AgentReport {
    pub subagent_transcripts: usize,
    pub agent_type_ledger_matches: usize,
    pub agent_type_sidecar_matches: usize,
    pub tiny_subagents: Vec<TinySubagent>,
    pub by_agent_model: Vec<AgentModelRow>,
    pub parent_model: ParentModelMatch,
    pub teams: Vec<TeamRow>,
}

#[derive(Debug, serde::Serialize)]
pub struct TinySubagent {
    pub agent_type: String,
    pub agent_id: String,
    pub model: String,
    pub output: u64,
    pub input: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct AgentModelRow {
    pub agent_type: String,
    pub requested_model: String,
    pub model: String,
    /// Transcripts with at least one request in this row, each counted once.
    pub transcripts: usize,
    pub requests: usize,
    #[serde(flatten)]
    pub(crate) summary: UsageSummary,
}

#[derive(Debug, serde::Serialize, Default)]
pub struct ParentModelMatch {
    pub same: usize,
    pub different: usize,
    pub unknown: usize,
    pub same_share_of_known: f64,
}

impl ParentModelMatch {
    fn add(&mut self, other: &Self) {
        self.same += other.same;
        self.different += other.different;
        self.unknown += other.unknown;
        self.restate_share();
    }

    fn restate_share(&mut self) {
        let known = self.same + self.different;
        self.same_share_of_known = if known == 0 {
            0.0
        } else {
            self.same as f64 * 100.0 / known as f64
        };
    }
}

pub fn build(transcripts: &[Transcript]) -> AgentReport {
    let subagents = transcripts
        .iter()
        .filter(|item| item.scope == Scope::Subagent && item.requests().next().is_some())
        .collect::<Vec<_>>();
    let tiny_subagents = tiny_subagents(&subagents);
    let by_agent_model = by_agent_model(&subagents);
    let index = SubagentIndex::new(transcripts);
    let parent_model = parent_matches_by_project(transcripts, &subagents, &index);
    AgentReport {
        subagent_transcripts: subagents.len(),
        agent_type_ledger_matches: subagents
            .iter()
            .filter(|transcript| {
                transcript.agent_type.is_some() && !transcript.agent_type_from_sidecar
            })
            .count(),
        agent_type_sidecar_matches: subagents
            .iter()
            .filter(|transcript| transcript.agent_type_from_sidecar)
            .count(),
        tiny_subagents,
        by_agent_model,
        parent_model,
        teams: agent_tree::build_teams(&index),
    }
}

pub fn render(report: &AgentReport) {
    render_subagents(report);
    agent_tree::render_teams(&report.teams);
}

fn render_subagents(report: &AgentReport) {
    heading("Subagents");
    if report.subagent_transcripts == 0 {
        no_data("subagent transcripts");
        return;
    }
    row("subagent transcripts", report.subagent_transcripts);
    row(
        "agent type ledger",
        format!(
            "{}/{} transcripts matched",
            report.agent_type_ledger_matches, report.subagent_transcripts
        ),
    );
    row(
        "agent type sidecar",
        format!(
            "{}/{} transcripts matched",
            report.agent_type_sidecar_matches, report.subagent_transcripts
        ),
    );
    row("under-500-output subagents", report.tiny_subagents.len());
    for agent in &report.tiny_subagents {
        println!("{}", tiny_line(agent));
    }
    if report.by_agent_model.is_empty() {
        row("agent type and model", "no data");
    } else {
        println!("  agent type and model:");
        for item in &report.by_agent_model {
            println!("{}", agent_model_line(item));
        }
    }
    let parent = &report.parent_model;
    println!(
        "  parent-model requests: same {} different {} unknown {} (same known {:.1}%)",
        parent.same, parent.different, parent.unknown, parent.same_share_of_known
    );
}

// Every identity field is transcript or ledger text, so each goes through
// `inline_safe` before it reaches the terminal.
fn tiny_line(agent: &TinySubagent) -> String {
    format!(
        "    {} [{} / {}]: output {} input {}",
        inline_safe(&agent.agent_id),
        inline_safe(&agent.agent_type),
        inline_safe(&agent.model),
        format_u64(agent.output),
        format_u64(agent.input)
    )
}

fn agent_model_line(item: &AgentModelRow) -> String {
    format!(
        "    {} / requested {} / {}: {} transcripts, {} requests, input {}, output {}, S2 {}",
        inline_safe(&item.agent_type),
        inline_safe(&item.requested_model),
        inline_safe(&item.model),
        item.transcripts,
        item.requests,
        format_u64(item.summary.usage.input),
        format_u64(item.summary.usage.output),
        format_f64(item.summary.accounting.s2)
    )
}

/// The first real model of each main session of one project, by session id.
fn parent_models<'a>(
    transcripts: impl IntoIterator<Item = &'a Transcript>,
) -> BTreeMap<String, String> {
    let mut models = BTreeMap::new();
    for transcript in transcripts
        .into_iter()
        .filter(|item| item.scope == Scope::Main)
    {
        if let Some(request) = transcript
            .requests()
            .find(|request| request.model != SYNTHETIC_MODEL)
        {
            models
                .entry(transcript.session_id.clone())
                .or_insert_with(|| request.model.clone());
        }
    }
    models
}

/// Runs the comparison one project directory at a time: a session id repeats
/// across projects, and only the project's own main session spawned its agents.
fn parent_matches_by_project(
    transcripts: &[Transcript],
    subagents: &[&Transcript],
    index: &SubagentIndex<'_>,
) -> ParentModelMatch {
    let mut projects = BTreeMap::<&str, (Vec<&Transcript>, Vec<&Transcript>)>::new();
    for item in transcripts {
        projects.entry(&item.project_slug).or_default().0.push(item);
    }
    for &item in subagents {
        projects.entry(&item.project_slug).or_default().1.push(item);
    }
    let mut total = ParentModelMatch::default();
    for (all, subs) in projects.values() {
        let main_models = parent_models(all.iter().copied());
        total.add(&parent_matches(subs, &main_models, index));
    }
    total
}

fn tiny_subagents(subagents: &[&Transcript]) -> Vec<TinySubagent> {
    let mut tiny = subagents
        .iter()
        .filter_map(|transcript| {
            let usage = transcript.total_usage();
            (usage.output < 500).then(|| TinySubagent {
                agent_type: agent_type(transcript),
                agent_id: transcript
                    .agent_id
                    .clone()
                    .unwrap_or_else(|| "unknown".to_owned()),
                model: transcript
                    .requests()
                    .find(|item| item.model != SYNTHETIC_MODEL)
                    .map(|item| item.model.clone())
                    .unwrap_or_else(|| "(no requests)".to_owned()),
                output: usage.output,
                input: usage.input,
            })
        })
        .collect::<Vec<_>>();
    tiny.sort_by(|left, right| {
        right
            .input
            .cmp(&left.input)
            .then_with(|| left.agent_id.cmp(&right.agent_id))
    });
    tiny
}

fn by_agent_model(subagents: &[&Transcript]) -> Vec<AgentModelRow> {
    let mut grouped = BTreeMap::<(String, String, String), AgentModelRow>::new();
    for transcript in subagents {
        let kind = agent_type(transcript);
        let requested = transcript
            .requested_model
            .clone()
            .unwrap_or_else(|| "unknown".to_owned());
        let mut counted = BTreeSet::new();
        for request in transcript.requests() {
            if request.model == SYNTHETIC_MODEL {
                continue;
            }
            let row = grouped
                .entry((kind.clone(), requested.clone(), request.model.clone()))
                .or_insert_with(|| AgentModelRow {
                    agent_type: kind.clone(),
                    requested_model: requested.clone(),
                    model: request.model.clone(),
                    transcripts: 0,
                    requests: 0,
                    summary: UsageSummary::default(),
                });
            row.transcripts += usize::from(counted.insert(request.model.as_str()));
            row.requests += 1;
            row.summary.add(&request.usage);
        }
    }
    let mut rows = grouped.into_values().collect::<Vec<_>>();
    rows.sort_by(|left, right| {
        right
            .summary
            .accounting
            .s2
            .total_cmp(&left.summary.accounting.s2)
            .then_with(|| left.agent_type.cmp(&right.agent_type))
            .then_with(|| left.requested_model.cmp(&right.requested_model))
            .then_with(|| left.model.cmp(&right.model))
    });
    rows
}

/// Compares each request with the model of the agent that spawned it: a
/// subagent parent's first model, else the main session's.
fn parent_matches(
    subagents: &[&Transcript],
    main_models: &BTreeMap<String, String>,
    index: &SubagentIndex<'_>,
) -> ParentModelMatch {
    let mut matches = ParentModelMatch::default();
    for transcript in subagents {
        // A subagent parent with no model of its own is `unknown`: the main
        // session did not spawn this agent, so its model is no substitute.
        let expected = match index.parent_of(transcript) {
            Some(parent) => parent.diagnostics.first_model.as_ref(),
            None => main_models.get(&transcript.session_id),
        };
        for request in transcript.requests() {
            if request.model == SYNTHETIC_MODEL {
                continue;
            }
            match expected {
                Some(model) if model == &request.model => matches.same += 1,
                Some(_) => matches.different += 1,
                None => matches.unknown += 1,
            }
        }
    }
    matches.restate_share();
    matches
}

/// Known prompt identities; excludes the ordinary word `Explore` to avoid
/// false matches in task prose.
const KNOWN_AGENT_TYPES: [&str; 8] = [
    "loom-lead-engineer",
    "loom-senior-software-engineer",
    "loom-software-engineer",
    "loom-code-reviewer",
    "loom-logic-prober",
    "general-purpose",
    "loom-advisor",
    "loom-software-developer",
];

/// Infer a type from delimited prompt mentions when no joined type exists.
/// Ignore cost annotations and return `unknown` for ambiguous matches.
pub(super) fn agent_type(transcript: &Transcript) -> String {
    if let Some(agent_type) = transcript.agent_type.as_deref() {
        return agent_type.to_owned();
    }
    let prompt = transcript
        .first_user_entry
        .as_ref()
        .map_or("", |entry| entry.text.as_str());
    let matches: Vec<&str> = KNOWN_AGENT_TYPES
        .into_iter()
        .filter(|name| mentions_agent_type(prompt, name))
        .collect();
    match matches.as_slice() {
        [name] => (*name).to_owned(),
        _ => "unknown".to_owned(),
    }
}

/// True when `name` occurs in `prompt` as a delimited identity mention: the
/// character immediately before and after the match must not be part of a
/// longer identifier (alphanumeric, `-`, or `_`), and the match must not be
/// immediately followed by (optional whitespace then) `=` -- the shape of a
/// "(name = tier)" cost annotation in the orchestration skill's coordinator
/// preamble.
fn mentions_agent_type(prompt: &str, name: &str) -> bool {
    let is_identifier_char = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    prompt.match_indices(name).any(|(start, matched)| {
        let before_ok = prompt[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !is_identifier_char(c));
        let end = start + matched.len();
        let after_ok = prompt[end..]
            .chars()
            .next()
            .is_none_or(|c| !is_identifier_char(c));
        let is_cost_annotation = prompt[end..].trim_start().starts_with('=');
        before_ok && after_ok && !is_cost_annotation
    })
}

#[cfg(test)]
#[path = "agents_parent_tests.rs"]
mod parent_tests;
#[cfg(test)]
#[path = "agents_tests.rs"]
mod tests;

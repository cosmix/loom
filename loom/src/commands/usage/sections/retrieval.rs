//! Counts how often agents ask the source graph or the knowledge retriever
//! compared with raw search and whole-file reads. A Bash call is classified by
//! the program each of its command segments runs, never by a substring of the
//! command text, so `rg -n 'loom map' src/` is a raw search.

use std::collections::BTreeMap;

use crate::commands::usage::discovery::stage_from_project_slug;
use crate::commands::usage::transcript::{Scope, ToolUse, Transcript};
use crate::context::untrusted::inline_safe;
use crate::parser::shell_lex::{self, Command};

use super::fmt::{format_f64, format_u64, heading, no_data, row};
use super::tools::program_words;

#[derive(Debug, serde::Serialize)]
pub struct Retrieval {
    pub groups: Vec<RetrievalGroup>,
    pub total: RetrievalCounts,
}

#[derive(Debug, serde::Serialize)]
pub struct RetrievalGroup {
    /// `main` or `subagent`.
    pub scope: String,
    /// The transcript belongs to a stage worktree slug.
    pub in_stage: bool,
    pub agent_type: Option<String>,
    #[serde(flatten)]
    pub counts: RetrievalCounts,
}

#[derive(Debug, Default, Clone, PartialEq, serde::Serialize)]
pub struct RetrievalCounts {
    /// Transcripts with at least one classified call.
    pub agents: usize,
    /// Of those, the ones with no `loom_map` and no `knowledge_context` call.
    pub agents_without_lookup: usize,
    pub loom_map: usize,
    pub knowledge_context: usize,
    pub raw_search: usize,
    pub file_read: usize,
    /// `100 * (loom_map + knowledge_context)` over all four classes.
    pub lookups_per_100: f64,
}

/// Declared in priority order: a Bash call takes the first class any of its
/// segments matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    LoomMap,
    KnowledgeContext,
    RawSearch,
    FileRead,
}

type GroupKey = (String, bool, Option<String>);

pub fn build(transcripts: &[Transcript]) -> Retrieval {
    let mut groups = BTreeMap::<GroupKey, RetrievalCounts>::new();
    for transcript in transcripts {
        let mut counts = RetrievalCounts::default();
        for tool in transcript.requests().flat_map(|r| &r.tool_uses) {
            if let Some(class) = classify(tool) {
                counts.add(class);
            }
        }
        if counts.classified() == 0 {
            continue;
        }
        counts.agents = 1;
        counts.agents_without_lookup = usize::from(counts.lookups() == 0);
        groups
            .entry(group_key(transcript))
            .or_default()
            .merge(&counts);
    }
    let mut total = RetrievalCounts::default();
    let groups = groups
        .into_iter()
        .map(|((scope, in_stage, agent_type), mut counts)| {
            total.merge(&counts);
            counts.finish();
            RetrievalGroup {
                scope,
                in_stage,
                agent_type,
                counts,
            }
        })
        .collect();
    total.finish();
    Retrieval { groups, total }
}

pub fn render(retrieval: &Retrieval) {
    heading("Retrieval");
    if retrieval.total.classified() == 0 {
        no_data("classified tool calls");
        return;
    }
    render_counts("total", &retrieval.total);
    for group in &retrieval.groups {
        let place = if group.in_stage { "stage" } else { "no stage" };
        let agent = group
            .agent_type
            .as_deref()
            .map_or_else(|| "(untyped)".to_owned(), inline_safe);
        render_counts(
            &format!("{} / {place} / {agent}", group.scope),
            &group.counts,
        );
    }
}

fn render_counts(label: &str, counts: &RetrievalCounts) {
    row(
        label,
        format!(
            "{} agents ({} without lookup), loom map {}, knowledge context {}, raw search {}, file read {}, {} lookups per 100",
            format_u64(counts.agents as u64),
            format_u64(counts.agents_without_lookup as u64),
            format_u64(counts.loom_map as u64),
            format_u64(counts.knowledge_context as u64),
            format_u64(counts.raw_search as u64),
            format_u64(counts.file_read as u64),
            format_f64(counts.lookups_per_100),
        ),
    );
}

impl RetrievalCounts {
    fn add(&mut self, class: Class) {
        match class {
            Class::LoomMap => self.loom_map += 1,
            Class::KnowledgeContext => self.knowledge_context += 1,
            Class::RawSearch => self.raw_search += 1,
            Class::FileRead => self.file_read += 1,
        }
    }

    fn merge(&mut self, other: &RetrievalCounts) {
        self.agents += other.agents;
        self.agents_without_lookup += other.agents_without_lookup;
        self.loom_map += other.loom_map;
        self.knowledge_context += other.knowledge_context;
        self.raw_search += other.raw_search;
        self.file_read += other.file_read;
    }

    fn lookups(&self) -> usize {
        self.loom_map + self.knowledge_context
    }

    fn classified(&self) -> usize {
        self.lookups() + self.raw_search + self.file_read
    }

    /// Sets `lookups_per_100`; `0.0` rather than NaN when nothing was classified.
    fn finish(&mut self) {
        self.lookups_per_100 = match self.classified() {
            0 => 0.0,
            all => 100.0 * self.lookups() as f64 / all as f64,
        };
    }
}

fn group_key(transcript: &Transcript) -> GroupKey {
    let scope = match transcript.scope {
        Scope::Main => "main",
        Scope::Subagent => "subagent",
    };
    (
        scope.to_owned(),
        stage_from_project_slug(&transcript.project_slug, None).is_some(),
        transcript.agent_type.clone(),
    )
}

fn classify(tool: &ToolUse) -> Option<Class> {
    match tool.name.as_str() {
        "Read" => Some(Class::FileRead),
        "Grep" | "Glob" => Some(Class::RawSearch),
        "Bash" => classify_bash(tool.input.get("command")?.as_str()?),
        _ => None,
    }
}

fn classify_bash(command: &str) -> Option<Class> {
    match shell_lex::parse(command) {
        Ok(parsed) => parsed.commands.iter().filter_map(segment_class).min(),
        // An unparseable command still has a leading program worth counting.
        Err(_) => words_class(&program_words(command)),
    }
}

fn segment_class(command: &Command) -> Option<Class> {
    let words: Vec<&str> = command
        .effective()
        .iter()
        .enumerate()
        .map(|(index, word)| {
            if index == 0 {
                word.command_name()
            } else {
                word.value.as_str()
            }
        })
        .collect();
    words_class(&words)
}

/// `words` is the program basename followed by its arguments.
fn words_class(words: &[&str]) -> Option<Class> {
    let (program, args) = words.split_first()?;
    match (*program, args) {
        ("loom", ["map", ..]) => Some(Class::LoomMap),
        ("loom", ["knowledge", "context", ..]) => Some(Class::KnowledgeContext),
        ("rg" | "grep" | "fd" | "find" | "ls" | "cat" | "head" | "tail", _) => {
            Some(Class::RawSearch)
        }
        ("sed", _) if prints_only(args) => Some(Class::RawSearch),
        _ => None,
    }
}

/// Whether sed's arguments read a file and print part of it: a quiet flag
/// and no in-place edit.
fn prints_only(args: &[&str]) -> bool {
    !args.iter().any(|arg| is_in_place_flag(arg)) && args.iter().any(|arg| is_quiet_flag(arg))
}

/// `--in-place[=SUFFIX]`, or a short cluster holding `-i` (`-i.bak`, `-ni`),
/// where the letters after an `i` may be its backup suffix, not flags.
fn is_in_place_flag(arg: &str) -> bool {
    if let Some(long) = arg.strip_prefix("--") {
        return long == "in-place" || long.starts_with("in-place=");
    }
    arg.strip_prefix('-').is_some_and(|flags| {
        flags
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .any(|flag| flag == 'i')
    })
}

/// `-n` alone or in a short-flag cluster such as `-ne`.
fn is_quiet_flag(arg: &str) -> bool {
    arg.strip_prefix('-').is_some_and(|flags| {
        flags.chars().all(|flag| flag.is_ascii_alphabetic()) && flags.contains('n')
    })
}

#[cfg(test)]
#[path = "retrieval_tests.rs"]
mod tests;

//! Record and entry type definitions for parsed Claude Code transcripts.

use crate::provider_data::claude::ClaudeUsage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    Main,
    Subagent,
}

#[derive(Debug, Clone)]
pub struct ToolUse {
    pub id: String,
    pub name: String,
    pub input: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub message_id: Option<String>,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub model: String,
    pub usage: ClaudeUsage,
    pub tool_uses: Vec<ToolUse>,
    pub thinking_chars: usize,
    pub text_chars: usize,
    pub normalization: RequestNormalization,
}

#[derive(Debug, Clone, Default)]
pub struct RequestNormalization {
    pub usage_observed: bool,
    pub first_usage: Option<ClaudeUsage>,
    pub first_thinking_output_tokens: Option<u64>,
    pub usage_observations: usize,
    pub changed_usage_fields: usize,
    pub thinking_output_tokens: Option<u64>,
    pub invalid_thinking_output: bool,
    pub invalid_usage: bool,
    pub invalid_cache_relation: bool,
    pub line_ordinal: usize,
    pub first_usage_timestamp: Option<chrono::DateTime<chrono::Utc>>,
    pub first_usage_ordinal: usize,
    pub first_observed_in_range: bool,
    pub true_fresh_start: Option<bool>,
}

/// Facts read from every row of the file, whatever the report's time window.
#[derive(Debug, Clone, Default)]
pub struct TranscriptDiagnostics {
    pub malformed_rows: usize,
    pub missing_timestamp_rows: usize,
    /// Model of the first non-synthetic assistant row: what an agent this one
    /// spawned is compared with, also when that row precedes the window.
    pub first_model: Option<String>,
}

/// Model marker for a synthetic API-error row that never reached the API.
/// `Transcript::requests()` includes these attempted requests.
pub(crate) use crate::provider_data::SYNTHETIC_MODEL;

#[derive(Debug, Clone)]
pub struct UserEntry {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    /// `Some` when this record is a `tool_result`, naming the `tool_use` it
    /// answers; `None` when it is a message sent to the agent.
    pub tool_use_id: Option<String>,
    /// The tool result's text, or the message text.
    pub text: String,
}

#[derive(Debug, Clone)]
pub enum Entry {
    Assistant(Box<Request>),
    User(UserEntry),
}

impl Entry {
    pub fn timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        match self {
            Self::Assistant(request) => request.as_ref().timestamp,
            Self::User(entry) => entry.timestamp,
        }
    }
}

/// A rendered `attachment` row: context Claude Code added to the prompt.
#[derive(Debug, Clone)]
pub struct AttachmentEntry {
    /// Non-synthetic requests retained before this row; the row first reaches
    /// the model on request `requests_before + 1`.
    pub requests_before: usize,
    pub kind: String,
    /// Characters across the row's rendered content strings.
    pub chars: usize,
}

#[derive(Debug, Clone)]
pub struct Transcript {
    pub path: std::path::PathBuf,
    pub scope: Scope,
    pub project_slug: String,
    /// Raw transcript cwd retained only long enough for basename-only provider
    /// attribution. It is never serialized in a usage report.
    pub project_path: Option<std::path::PathBuf>,
    /// Main session UUID. For a subagent this is its PARENT session's UUID -
    /// that is what makes the parent/child tree the report needs.
    pub session_id: String,
    pub agent_id: Option<String>,
    /// Spawn type from loom's hook-side `starts.jsonl` ledger, else (subagents
    /// only) from the `agent-<id>.meta.json` sidecar Claude Code writes beside
    /// the transcript; see `agent_type_from_sidecar`. `None` when neither
    /// exists.
    pub agent_type: Option<String>,
    /// True when `agent_type` came from the sidecar because the ledger had no
    /// row. Ledger-coverage diagnostics must not count such a transcript.
    pub agent_type_from_sidecar: bool,
    /// The spawning agent's id from the sidecar. `None` for a main transcript
    /// or when the sidecar names none.
    pub parent_agent_id: Option<String>,
    /// The model the spawn guard recorded for this agent, joined from
    /// `spawns.jsonl`; `ambiguous` when the order join cannot decide.
    pub requested_model: Option<String>,
    /// Hook-provided lifecycle metadata. It is absent rather than inferred.
    pub stage_id: Option<String>,
    pub loom_session_id: Option<String>,
    /// The transcript's first user entry, captured BEFORE the `since` cutoff
    /// is applied. Spawn-prompt classification reads it, and a cutoff that
    /// dropped it would silently reclassify every long-running subagent from
    /// its real preamble to whatever mid-conversation message survived.
    pub first_user_entry: Option<UserEntry>,
    /// A hook additional-context attachment before the first model request
    /// carried the Rule 5 preamble (injected by SubagentStart, so it is not in
    /// the first user entry). Captured before the `since` cutoff.
    pub rule5_preamble_in_hook_context: bool,
    /// File order, deduplicated, entries older than the `since` cutoff dropped.
    pub entries: Vec<Entry>,
    /// Context rows the model saw that are neither requests nor user entries,
    /// older than the `since` cutoff dropped.
    pub attachments: Vec<AttachmentEntry>,
    pub diagnostics: TranscriptDiagnostics,
}

impl Transcript {
    pub fn requests(&self) -> impl Iterator<Item = &Request> {
        self.entries.iter().filter_map(|entry| match entry {
            Entry::Assistant(request) => Some(request.as_ref()),
            Entry::User(_) => None,
        })
    }

    pub fn total_usage(&self) -> ClaudeUsage {
        self.requests()
            .fold(ClaudeUsage::default(), |mut total, request| {
                total.add(&request.usage);
                total
            })
    }
}

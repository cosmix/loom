use std::path::Path;

use crate::codex::CodexLane;
use crate::fs::docs_root::DocsRoot;
use crate::handoff::git_handoff::GitHistory;
use crate::handoff::schema::HandoffV2;
use crate::language::DetectedLanguage;
use crate::models::session::Session;
use crate::models::stage::{Implementers, Stage, StageOutput};
use crate::models::worktree::Worktree;
use crate::skills::{SkillIndex, SkillMatch};

/// Display projection of the effective sandbox configuration the launcher uses.
/// `allow_write` omits the knowledge grant, which serves only the knowledge CLI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SandboxSummary {
    /// Whether sandboxing is enabled
    pub enabled: bool,
    /// Paths agents cannot read
    pub deny_read: Vec<String>,
    /// Paths agents cannot write
    pub deny_write: Vec<String>,
    /// Paths agents are allowed to write (exceptions)
    pub allow_write: Vec<String>,
    /// Entries from `allow_write` that name a path missing on this host at
    /// session start — the session sandbox will not bind these (Claude
    /// Code's sandbox skips a missing `allowWrite` path rather than creating
    /// it), so a `mkdir` from inside the session cannot fix them either. See
    /// `sandbox::missing_grant_paths`.
    pub missing_allow_write: Vec<String>,
    /// Allowed network domains
    pub allowed_domains: Vec<String>,
    /// Whether the session may create Unix sockets: the merged config
    /// enables the sandbox and sets `network.allow_all_unix_sockets`.
    pub unix_sockets_allowed: bool,
    /// Commands excluded from sandbox
    pub excluded_commands: Vec<String>,
}

/// Embedded context to include directly in signals so agents don't need to read from main repo
#[derive(Debug, Clone, Default)]
pub struct EmbeddedContext {
    /// Documentation root resolved when the signal context is built.
    pub docs_root: Option<DocsRoot>,
    /// Content of the handoff file (if resuming from a previous session)
    pub handoff_content: Option<String>,
    /// Parsed V2 handoff data (if available)
    pub parsed_handoff: Option<HandoffV2>,
    /// Plan overview extracted from the plan file
    pub plan_overview: Option<String>,
    /// The retrieved brief for this stage, when retrieval succeeded and selected
    /// anything. `None` means the signal carries no brief — never a silent empty
    /// section.
    pub context_pack: Option<crate::context::schema::ContextPack>,
    /// Whether the project's `doc/loom/knowledge/` tree holds no real content,
    /// resolved once where the context is built.
    ///
    /// Deliberately distinct from `context_pack`: a `None` pack only says THIS
    /// stage's retrieval selected nothing, which also happens when retrieval
    /// merely degrades, so it can never gate the "KNOWLEDGE BASE IS EMPTY" box
    /// without telling an agent with a fully populated tree to go document a
    /// codebase that is already documented. Defaults to `false` — never claim
    /// emptiness that was not established.
    pub knowledge_tree_empty: bool,
    /// Recent memory entries for recitation (Manus pattern - keeps context in attention)
    pub memory_content: Option<String>,
    /// Skill recommendations based on stage description matching
    pub skill_recommendations: Vec<SkillMatch>,
    /// Effective context ceiling for this stage, in resident tokens.
    pub context_ceiling_tokens: Option<u32>,
    /// Current resident context size, in tokens.
    pub context_tokens: Option<u32>,
    /// Merged sandbox configuration summary for display in signal
    pub sandbox_summary: Option<SandboxSummary>,
    /// Cross-stage change summary for integration-verify stages
    pub cross_stage_summary: Option<String>,
    /// The "## Dependency Findings" section built by `generate/findings.rs`
    pub dependency_findings: Option<String>,
    /// Whether the stage is licensed for ultracode Workflow orchestration
    pub ultracode: bool,
    /// Which agent lanes this stage may spawn subagents from, in the order the plan lists
    /// them; the order carries no preference.
    pub implementers: Implementers,
    /// The daemon fills no queue for the stage (`Stage::has_unit_queue`): no native lane.
    pub no_unit_queue: bool,
    /// Native Codex availability from `crate::codex::codex_lane()` at context
    /// build time. The formatters use it to render the lane's unit or fallback text.
    pub codex_lane: CodexLane,
    /// Native agy availability from `crate::agy::agy_lane()` at context build time.
    pub agy_lane: crate::agy::AgyLane,
    /// Fresh provider quota windows for this signal; the text directs nothing.
    pub model_budget: Option<String>,
    /// Per-subagent response budget in seconds, when the stage sets one
    /// explicitly. `None` leaves the built-in default in force and emits
    /// nothing — the signal only spends tokens on a budget the plan chose.
    pub subagent_timeout_secs: Option<u64>,
    /// The signal resumes a stage after a crash, a hung session or a handoff
    /// recovery. Only the recovery path sets it: `generate_recovery_signal`,
    /// through `format_recovery_signal`, on its own copy of the context.
    pub recovered: bool,
}

impl EmbeddedContext {
    /// Whether the signal continues work an earlier session started.
    pub fn is_resumed(&self) -> bool {
        self.recovered || self.parsed_handoff.is_some() || self.handoff_content.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct DependencyStatus {
    pub stage_id: String,
    pub name: String,
    pub status: String,
    /// Outputs from the completed dependency stage
    pub outputs: Vec<StageOutput>,
}

#[derive(Clone, Copy)]
pub struct SignalInputs<'a> {
    pub session: &'a Session,
    pub stage: &'a Stage,
    pub worktree: &'a Worktree,
    pub dependencies_status: &'a [DependencyStatus],
    pub handoff_file: Option<&'a str>,
    pub git_history: Option<&'a GitHistory>,
    pub work_dir: &'a Path,
    /// Optional skill index, set to `None` by `generate_signal`.
    pub skill_index: Option<&'a SkillIndex>,
    /// Detected project languages, empty for `generate_signal`.
    pub detected_languages: &'a [DetectedLanguage],
}

#[derive(Debug, Clone)]
pub struct SignalContent {
    pub session_id: String,
    pub stage_id: String,
    pub plan_id: Option<String>,
    pub stage_name: String,
    pub description: String,
    pub tasks: Vec<String>,
    pub acceptance_criteria: Vec<String>,
    pub context_files: Vec<String>,
    pub files_to_modify: Vec<String>,
    pub git_history: Option<GitHistory>,
}

/// Content for a merge conflict resolution signal
#[derive(Debug, Clone)]
pub struct MergeSignalContent {
    pub session_id: String,
    pub stage_id: String,
    pub source_branch: String,
    pub target_branch: String,
    pub conflicting_files: Vec<String>,
}

#[derive(Debug, Default)]
pub struct SignalUpdates {
    pub add_tasks: Option<Vec<String>>,
    pub update_dependencies: Option<Vec<DependencyStatus>>,
    pub add_context_files: Option<Vec<String>>,
}

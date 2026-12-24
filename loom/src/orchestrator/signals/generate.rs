mod context;
mod enrichment;
mod findings;
mod product_sections;

pub(super) use context::build_embedded_context_for_stage;
pub use context::build_embedded_context_with_stage;
#[cfg(test)]
pub(super) use context::{extract_plan_overview, extract_plan_overview_from};
use enrichment::{build_cross_stage_summary, wants_stage_enrichment};
#[cfg(test)]
pub(super) use findings::build_dependency_findings;
pub(super) use findings::build_dependency_findings_with_changes;
pub(super) use findings::DEPENDENCY_FINDINGS_HEADING;
pub(super) use product_sections::append_product_sections;
// Read only by tests (this crate's and the dependency harness), so the lib
// build would flag an unconditional re-export as unused.
#[cfg(test)]
pub(super) use findings::MAX_DEPENDENCY_FINDINGS_BYTES;

use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::fs::docs_root::{docs_root_for, names_knowledge_dir, DocsRoot};
use crate::fs::stage_store::is_sole_standard;
use crate::fs::work_dir::resolve_context_ceiling_tokens;
use crate::handoff::git_handoff::GitHistory;
use crate::language::DetectedLanguage;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageType};
use crate::models::worktree::Worktree;
use crate::plan::schema::CodeReviewConfig;
use crate::sandbox::PathEscapeAttempt;
use crate::skills::{SkillIndex, SkillMatch};

use super::cache::SignalMetrics;
use super::format::{
    format_signal_with_metrics, log_agy_lane_warning, log_codex_lane_warning, FormattedSignal,
};
use super::types::{DependencyStatus, EmbeddedContext, SandboxSummary, SignalInputs};

/// Default maximum number of skill recommendations to include in signals
pub const DEFAULT_MAX_SKILL_RECOMMENDATIONS: usize = crate::skills::recommend::MAX_RECOMMENDATIONS;

pub fn generate_signal(
    session: &Session,
    stage: &Stage,
    worktree: &Worktree,
    dependencies_status: &[DependencyStatus],
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
    work_dir: &Path,
) -> Result<PathBuf> {
    generate_signal_with_skills(&SignalInputs {
        session,
        stage,
        worktree,
        dependencies_status,
        handoff_file,
        git_history,
        work_dir,
        skill_index: None,
        detected_languages: &[],
    })
}

/// Generate a signal file with optional skill recommendations
pub fn generate_signal_with_skills(inputs: &SignalInputs<'_>) -> Result<PathBuf> {
    let (formatted, context) = assemble_signal(inputs)?;
    super::helpers::publish_signal(
        &inputs.session.id,
        &formatted.content,
        inputs.work_dir,
        inputs.stage,
        &context,
    )
}

/// Render the "## Review Dimensions" checklist for the signal of an
/// integration-verify or sole standard stage, framed as mandatory when `require_all` is set and advisory otherwise. Returns
/// `None` when no dimensions are configured.
pub(super) fn render_review_dimensions(config: &CodeReviewConfig) -> Option<String> {
    if config.dimensions.is_empty() {
        return None;
    }

    let mut section = String::from("\n## Review Dimensions\n\n");
    if config.require_all {
        section.push_str(
            "Your review MUST explicitly address **every** dimension below before completing \
             this stage (`require_all`). State your findings for each:\n\n",
        );
    } else {
        section.push_str("Address the following review dimensions where applicable:\n\n");
    }
    for dimension in &config.dimensions {
        section.push_str(&format!("- [ ] **{dimension}**\n"));
    }
    Some(section)
}

/// Resolve `stage.skills` against the loaded index and put them first,
/// ahead of the keyword/file-type recommendations `recommend::for_files`
/// produces — a plan-declared skill is a requirement, not a guess, so it
/// leads the list `format_skill_recommendations` renders. Marked with
/// `"declared-for-stage"` so the formatter can give it directive wording
/// distinct from a file-type detection. A name the index does not resolve
/// (already reported by `check_declared_skills` at `loom plan verify` time)
/// is silently skipped here rather than surfaced twice.
pub(super) fn declared_and_recommended_skills(
    index: &SkillIndex,
    stage: &Stage,
    worktree: &Worktree,
    detected_languages: &[DetectedLanguage],
) -> Vec<SkillMatch> {
    let declared_names: std::collections::HashSet<&str> =
        stage.skills.iter().map(String::as_str).collect();

    let mut skills: Vec<SkillMatch> = stage
        .skills
        .iter()
        .filter_map(|name| index.get_by_name(name))
        .map(|metadata| {
            SkillMatch::new(
                metadata.name.clone(),
                metadata.description.clone(),
                10.0,
                vec!["declared-for-stage".to_string()],
            )
        })
        .collect();

    skills.extend(
        crate::skills::recommend::for_files(
            index,
            &build_skill_match_text(stage),
            &worktree.path,
            &stage.files,
            detected_languages,
        )
        .into_iter()
        .filter(|recommended| !declared_names.contains(recommended.name.as_str())),
    );

    skills
}

/// Build text for skill matching from stage metadata
fn build_skill_match_text(stage: &Stage) -> String {
    let mut text = stage.name.clone();
    if let Some(desc) = &stage.description {
        text.push(' ');
        text.push_str(desc);
    }
    for criterion in &stage.acceptance {
        text.push(' ');
        text.push_str(criterion.command());
    }
    text
}

/// Generate a signal file with metrics about section sizes, for debugging
/// KV-cache efficiency and token usage.
pub fn generate_signal_with_metrics(
    session: &Session,
    stage: &Stage,
    worktree: &Worktree,
    dependencies_status: &[DependencyStatus],
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
    work_dir: &Path,
) -> Result<(PathBuf, SignalMetrics)> {
    let (formatted, context) = assemble_signal(&SignalInputs {
        session,
        stage,
        worktree,
        dependencies_status,
        handoff_file,
        git_history,
        work_dir,
        skill_index: None,
        detected_languages: &[],
    })?;
    let signal_path =
        super::helpers::publish_signal(&session.id, &formatted.content, work_dir, stage, &context)?;

    Ok((signal_path, formatted.metrics))
}

fn assemble_signal(inputs: &SignalInputs<'_>) -> Result<(FormattedSignal, EmbeddedContext)> {
    let docs_root = docs_root_for(&inputs.worktree.path)?;
    let mut context = build_signal_context(
        inputs.session,
        inputs.stage,
        inputs.work_dir,
        inputs.handoff_file,
        docs_root,
    );
    if let Some(index) = inputs.skill_index {
        context.skill_recommendations = declared_and_recommended_skills(
            index,
            inputs.stage,
            inputs.worktree,
            inputs.detected_languages,
        );
    }
    let mut formatted = format_signal_with_metrics(
        inputs.session,
        inputs.stage,
        inputs.worktree,
        inputs.dependencies_status,
        inputs.handoff_file,
        inputs.git_history,
        &context,
    );
    let original_len = formatted.content.len();
    super::v2_section::append_v2_section(&mut formatted.content, inputs.stage, inputs.work_dir);
    product_sections::append_product_sections(
        &mut formatted.content,
        inputs.stage,
        inputs.work_dir,
    );
    append_stage_feedback(&mut formatted.content, inputs.stage, inputs.work_dir);
    // Stage-specific suffixes belong to the dynamic stage content bucket.
    formatted.metrics.dynamic_bytes += formatted.content.len() - original_len;
    formatted.metrics.signal_size_bytes = formatted.content.len();
    formatted.metrics.estimated_tokens = formatted.content.len() / 4;
    Ok((formatted, context))
}

/// Warn once per generated signal about each licensed lane that is unavailable.
fn log_lane_warnings(stage: &Stage, context: &EmbeddedContext) {
    log_codex_lane_warning(stage, &context.codex_lane);
    log_agy_lane_warning(stage, &context.agy_lane);
}

/// Build a stage signal's context. One dependency snapshot feeds source boosts,
/// dependency findings and cross-stage enrichment, so the three sections cannot
/// observe different dependency states during one build.
fn build_signal_context(
    session: &Session,
    stage: &Stage,
    work_dir: &Path,
    handoff_file: Option<&str>,
    docs_root: DocsRoot,
) -> EmbeddedContext {
    let mut embedded_context = build_embedded_context_for_stage(work_dir, handoff_file, &stage.id);
    embedded_context.docs_root = Some(docs_root);
    // Full three-tier resolution, `[context] ceiling_tokens` included: the signal
    // must quote the ceiling the hook governs against and the daemon backstops on,
    // or the agent reads itself as nearer its limit and hands off early.
    embedded_context.context_ceiling_tokens = Some(resolve_context_ceiling_tokens(
        work_dir,
        stage.context_ceiling_tokens,
    ));
    embedded_context.context_tokens = Some(session.context_tokens);

    embedded_context.sandbox_summary = Some(build_sandbox_summary(stage, work_dir));

    // Ultracode license and implementer lanes gate the semi-stable section.
    embedded_context.ultracode = stage.ultracode;
    embedded_context.implementers = stage.implementers.clone();
    embedded_context.no_unit_queue = !stage.has_unit_queue();
    log_lane_warnings(stage, &embedded_context);

    // Only set when the plan made a deliberate choice: the orchestrator always
    // measures against `effective_subagent_timeout_secs()`, but the signal tells
    // the agent about it only when there's a value worth acting on.
    embedded_context.subagent_timeout_secs = stage.subagent_timeout_secs;

    let changes = super::retrieval::dependency_changes(work_dir, stage);
    if wants_stage_enrichment(stage) {
        embedded_context.cross_stage_summary = build_cross_stage_summary(stage, &changes);
    }

    embedded_context.context_pack =
        super::retrieval::retrieve_stage_pack_with_changes(work_dir, stage, &changes);
    // After retrieval: relevance reads the brief's paths. Every stage type; the
    // selector decides. Rebuilt from the journals at every generation, so a
    // continuation picks up entries relayed after the first signal.
    embedded_context.dependency_findings = build_dependency_findings_with_changes(
        work_dir,
        stage,
        embedded_context.context_pack.as_ref(),
        &changes,
    );
    embedded_context.knowledge_tree_empty = super::helpers::knowledge_tree_is_empty(work_dir);
    embedded_context
}

/// Project the display summary from the effective launcher configuration: the
/// stage's overrides merged over the plan.
pub(super) fn build_sandbox_summary(stage: &Stage, work_dir: &Path) -> SandboxSummary {
    let merged = crate::sandbox::stage_sandbox(work_dir, stage);
    let mut expanded = merged.clone();
    crate::sandbox::expand_paths(&mut expanded);
    let missing_allow_write = crate::sandbox::missing_grant_paths(
        &expanded.filesystem.allow_write,
        dirs::home_dir().as_deref(),
    );
    let allow_write = merged
        .filesystem
        .allow_write
        .iter()
        // Match launcher settings, which omit knowledge grants for direct edits.
        .filter(|path| !names_knowledge_dir(path.trim()))
        // Settings emission drops these, so they grant nothing.
        .filter(|path| crate::sandbox::detect_path_escape(path.trim()) == PathEscapeAttempt::Safe)
        .cloned()
        .collect();
    let mut allowed_domains = merged.network.allowed_domains.clone();
    allowed_domains.extend(merged.network.additional_domains.clone());

    SandboxSummary {
        enabled: merged.enabled,
        deny_read: merged.filesystem.deny_read.clone(),
        deny_write: merged.filesystem.deny_write.clone(),
        allow_write,
        missing_allow_write,
        allowed_domains,
        unix_sockets_allowed: crate::sandbox::grants_all_unix_sockets(&merged),
        excluded_commands: merged.excluded_commands.clone(),
    }
}

pub(super) fn append_stage_feedback(content: &mut String, stage: &Stage, work_dir: &Path) {
    // A resolver's committed merge failed verification: the section is not
    // gated on disputes, since the stage may never have filed one.
    super::section_formatters::append_merge_handback_section(content, stage);

    // Adjudicator feedback (disputed stages only), appended last so it sits
    // where the agent's recitation attention is highest.
    if stage_feedback_due(stage) {
        if let Ok(Some(text)) =
            crate::orchestrator::adjudication::feedback::read_feedback(work_dir, &stage.id)
        {
            content.push_str("\n## Adjudicator Feedback (from your prior dispute)\n\n");
            content.push_str(&text);
            super::helpers::ensure_trailing_newline(content);
        }
    }

    // Surface the stage's code-review dimensions to the agents of an
    // integration-verify or sole standard stage.
    if matches!(stage.stage_type, StageType::IntegrationVerify) || is_sole_standard(work_dir, stage)
    {
        if let Some(section) = stage
            .code_review
            .as_ref()
            .and_then(render_review_dimensions)
        {
            content.push_str(&section);
            super::helpers::ensure_trailing_newline(content);
        }
    }
}

/// Whether `stage` filed a dispute whose notice is meant for the implementer,
/// so adjudicator feedback may be waiting for it. `freeze_refusal_disputes` is
/// excluded on purpose: that notice is for the contract writer, and
/// `freeze_with_reports` clears it at the handover to the stage.
fn stage_feedback_due(stage: &Stage) -> bool {
    [
        stage.dispute_count,
        stage.tally.finding_disputes,
        stage.tally.contract_disputes,
        stage.tally.integrity_disputes,
        stage.tally.impact_disputes,
    ]
    .iter()
    .any(|&count| count > 0)
}

#[cfg(test)]
#[path = "generate_declared_skills_tests.rs"]
mod declared_skills_tests;

#[cfg(test)]
#[path = "generate_feedback_tests.rs"]
mod feedback_tests;

#[cfg(test)]
#[path = "generate_missing_allow_write_tests.rs"]
mod missing_allow_write_tests;

#[cfg(test)]
#[path = "generate_dependency_findings_tests.rs"]
mod dependency_findings_tests;

#[cfg(test)]
mod overview_contract_tests;

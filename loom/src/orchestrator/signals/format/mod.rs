use crate::fs::docs_root::docs_root_remap_line;
use crate::handoff::git_handoff::GitHistory;
use crate::models::session::Session;
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;

use super::cache::{stable_prefix_for, SignalMetrics};
use super::types::{DependencyStatus, EmbeddedContext};

mod agy;
#[cfg(test)]
mod agy_tests;
mod brief;
pub(crate) mod budget;
mod codex;
#[cfg(test)]
mod codex_golden_tests;
mod dependency_section;
mod helpers;
mod native_doctrine;
mod sandbox_section;
mod section_boxes;
mod sections;
#[cfg(test)]
mod sections_contract_tests;
mod skills;

// Re-export public functions
pub use helpers::format_dependency_table;
pub use skills::format_skill_recommendations;
// The recovery signal is built outside the fresh-signal path and reuses its
// semi-stable, goal-backward, dependency and recitation sections; see
// recovery_sections.rs.
pub(super) use agy::log_agy_lane_warning;
pub(crate) use brief::{
    format_knowledge_brief, format_knowledge_brief_with, format_stage_brief, PullFooter,
    REFERENCE_DATA_SENTENCE,
};
#[cfg(test)]
pub(crate) use codex::format_codex_implementers_section;
pub(super) use codex::log_codex_lane_warning;

// Re-export for external use
pub(super) use dependency_section::format_dependency_sections;
#[allow(unused_imports)]
pub use helpers::extract_tasks_from_description;
pub(super) use helpers::extract_tasks_from_stage;
pub(super) use sections::{
    format_criterion, format_goal_backward_verification_section, format_recitation_section,
    format_semi_stable_section,
};

/// Result of formatting a signal with structured sections
pub struct FormattedSignal {
    /// The complete signal content
    pub content: String,
    /// Metrics about the signal sections
    pub metrics: SignalMetrics,
}

/// Format signal content using structured sections for KV-cache efficiency
///
/// Signal sections (Manus pattern):
/// 1. STABLE PREFIX - Fixed header that never changes (cached by KV-cache)
/// 2. SEMI-STABLE - Changes per stage (knowledge map, facts, learnings)
/// 3. DYNAMIC - Changes per session (current task, handoff, dependencies)
/// 4. RECITATION - At end for maximum attention (memory, immediate tasks)
#[cfg(test)]
pub fn format_signal_content(
    session: &Session,
    stage: &Stage,
    worktree: &Worktree,
    dependencies_status: &[DependencyStatus],
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
    embedded_context: &EmbeddedContext,
) -> String {
    let formatted = format_signal_with_metrics(
        session,
        stage,
        worktree,
        dependencies_status,
        handoff_file,
        git_history,
        embedded_context,
    );
    formatted.content
}

/// Format signal content with metrics about section sizes
pub fn format_signal_with_metrics(
    session: &Session,
    stage: &Stage,
    worktree: &Worktree,
    dependencies_status: &[DependencyStatus],
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
    embedded_context: &EmbeddedContext,
) -> FormattedSignal {
    // Build each section separately for metrics
    let mut header = format!("# Signal: {}\n\n", session.id);
    if let Some(line) = embedded_context
        .docs_root
        .as_ref()
        .and_then(docs_root_remap_line)
    {
        header.push_str(&line);
        header.push_str("\n\n");
    }
    // Select stable prefix based on stage type (shared with the recovery path)
    let stable_prefix = stable_prefix_for(stage.stage_type);
    let semi_stable =
        sections::format_semi_stable_section(embedded_context, stage.stage_type, &stage.id);
    let dynamic = sections::format_dynamic_section(
        session,
        stage,
        worktree,
        dependencies_status,
        handoff_file,
        git_history,
        embedded_context,
    );
    let recitation = sections::format_recitation_section(stage, embedded_context);

    // Combine stable prefix with header for hash (header is session-specific but tiny)
    let stable_with_header = format!("{header}{stable_prefix}");

    let metrics =
        SignalMetrics::from_sections(&stable_with_header, &semi_stable, &dynamic, &recitation);

    let content = format!("{stable_with_header}{semi_stable}{dynamic}{recitation}");

    FormattedSignal { content, metrics }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::docs_root::DocsRoot;
    use crate::orchestrator::signals::generate_signal;

    #[test]
    fn standard_signal_uses_the_worktree_docs_root() -> anyhow::Result<()> {
        let session = Session::new();
        let stage = Stage::default();
        let remap = docs_root_remap_line(&DocsRoot::parse("docs")?).expect("docs remaps");
        for (name, expected) in [("docs", true), ("doc", false)] {
            let repo = tempfile::tempdir()?;
            let mut worktree = super::super::tests::create_test_worktree();
            worktree.path = repo.path().join("worktree");
            let knowledge = worktree.path.join(name).join("loom/knowledge");
            std::fs::create_dir_all(&knowledge)?;
            std::fs::write(knowledge.join("INDEX.md"), "# Index\n")?;
            let work_dir = repo.path().join(".loom/work");
            let signal = generate_signal(&session, &stage, &worktree, &[], None, None, &work_dir)?;
            let signal = std::fs::read_to_string(signal)?;
            assert_eq!(signal.lines().nth(2) == Some(remap.as_str()), expected);
        }
        Ok(())
    }
}

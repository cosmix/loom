//! Format the session target, assignment and restoration context.

use crate::handoff::git_handoff::{format_git_history_markdown, GitHistory};
use crate::models::session::Session;
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::signals::format::{
    budget::push_model_budget, dependency_section::format_dependency_sections,
    helpers::format_structured_handoff, section_boxes::append_execution_path_box,
};
use crate::orchestrator::signals::section_formatters::push_assignment;
use crate::orchestrator::signals::types::{DependencyStatus, EmbeddedContext};
use crate::orchestrator::signals::wrap::wrap_untrusted;

use super::{format_criterion, format_goal_backward_verification_section};

/// DYNAMIC section: Changes per session
/// Contains current task, handoff, dependencies, git history
pub(in crate::orchestrator::signals::format) fn format_dynamic_section(
    session: &Session,
    stage: &Stage,
    worktree: &Worktree,
    dependencies_status: &[DependencyStatus],
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
    embedded_context: &EmbeddedContext,
) -> String {
    let mut content = String::new();

    push_target(&mut content, session, stage, worktree);
    push_worktree_isolation(&mut content, stage, worktree);

    // Embed plan overview if available
    if let Some(plan_overview) = &embedded_context.plan_overview {
        content.push_str("## Plan Overview\n\n");
        content.push_str(&wrap_untrusted("plan-overview", plan_overview));
    }

    // Cross-stage change summary (integration-verify only)
    if let Some(summary) = &embedded_context.cross_stage_summary {
        content.push_str(summary);
        content.push_str("\n\n");
    }

    // Relevant findings of the accepted direct dependencies (generate/findings.rs)
    if let Some(findings) = &embedded_context.dependency_findings {
        content.push_str(findings);
        content.push_str("\n\n");
    }

    push_model_budget(embedded_context.model_budget.as_deref(), &mut content);

    push_assignment(&mut content, stage);
    content.push_str(&format_dependency_sections(dependencies_status));
    push_handoff(&mut content, embedded_context, handoff_file, git_history);
    push_acceptance(&mut content, stage);
    push_files_to_modify(&mut content, stage);

    content
}

fn push_target(content: &mut String, session: &Session, stage: &Stage, worktree: &Worktree) {
    content.push_str("## Target\n\n");
    content.push_str(&format!("- **Session**: {}\n", session.id));
    content.push_str(&format!("- **Stage**: {}\n", stage.id));
    if let Some(plan_id) = &stage.plan_id {
        content.push_str(&format!(
            "- **Plan**: {plan_id} (overview embedded below)\n"
        ));
    }
    content.push_str(&format!("- **Worktree**: {}\n", worktree.path.display()));
    content.push_str(&format!("- **Branch**: {}\n", worktree.branch));

    // Add working_dir and computed execution path
    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    content.push_str(&format!("- **working_dir**: `{working_dir}`\n"));
    let execution_path = if working_dir == "." {
        worktree.path.display().to_string()
    } else {
        format!("{}/{}", worktree.path.display(), working_dir)
    };
    content.push_str(&format!("- **Execution Path**: `{execution_path}`\n"));
    content.push('\n');

    append_execution_path_box(content, &execution_path, working_dir);

    // Add worktree root directory reminder (defense-in-depth)
    content.push_str(&format!(
        "**IMPORTANT:** Before running `loom stage complete`, ensure you are at the worktree root: `cd {}`\n\n",
        worktree.path.display()
    ));
}

fn push_worktree_isolation(content: &mut String, stage: &Stage, worktree: &Worktree) {
    content.push_str("## Worktree Isolation\n\n");

    // Show both relative and absolute paths
    let relative_path = format!(".worktrees/{}/", stage.id);
    content.push_str(&format!("You are working in: `{relative_path}`\n\n"));

    // Try to get absolute path for clarity
    if let Ok(absolute_path) = worktree.path.canonicalize() {
        content.push_str(&format!(
            "**Absolute path:** `{}`\n\n",
            absolute_path.display()
        ));
    }

    content.push_str("**ALLOWED:**\n");
    content.push_str("- Files within this worktree\n");
    content.push_str("- `.loom/work/` directory (via symlink)\n");
    content.push_str("- Reading `CLAUDE.md` (symlinked)\n");
    content.push_str("- Using loom CLI commands\n\n");

    content.push_str("**FORBIDDEN:**\n");
    content.push_str("- Path traversal (`../../`, `../.worktrees/`)\n");
    content.push_str("- Git operations targeting main repo (`git -C`, `--work-tree`)\n");
    content.push_str("- Direct modification of `.loom/work/stages/` or `.loom/work/sessions/`\n");
    content.push_str("- Attempting to merge your own branch (loom handles merges)\n\n");

    content.push_str(
        "If you need something outside your worktree, **STOP** and explain what you need.\n",
    );
    content.push_str("The orchestrator will handle cross-worktree operations.\n\n");
}

fn push_handoff(
    content: &mut String,
    embedded_context: &EmbeddedContext,
    handoff_file: Option<&str>,
    git_history: Option<&GitHistory>,
) {
    if let Some(parsed) = &embedded_context.parsed_handoff {
        // V2 structured handoff: show structured summary
        content.push_str("## Previous Session Handoff (Structured)\n\n");
        content.push_str(&format_structured_handoff(parsed));
        content.push('\n');
    } else if let Some(handoff) = handoff_file {
        // Reference a handoff when no structured summary is available
        content.push_str("## Context Restoration\n\n");
        content.push_str(&format!(
            "- `.loom/work/handoffs/{handoff}.md` - **READ THIS FIRST** - Previous session handoff\n\n"
        ));
    }

    // Git History from previous session (if resuming)
    if let Some(history) = git_history {
        content.push_str(&format_git_history_markdown(history));
        content.push('\n');
    }
}

fn push_acceptance(content: &mut String, stage: &Stage) {
    content.push_str("## Acceptance Criteria\n\n");

    // Reminder about working_dir for acceptance criteria
    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    content.push_str(&format!(
        "**Note:** These commands will run from working_dir: `{working_dir}`\n\n"
    ));

    if stage.acceptance.is_empty() {
        content.push_str("- [ ] Implementation complete\n");
        content.push_str("- [ ] Code reviewed and tested\n");
    } else {
        for criterion in &stage.acceptance {
            content.push_str(&format_criterion(criterion));
        }
    }
    content.push('\n');

    // Goal-backward verification criteria (if defined)
    if stage.has_any_goal_checks() {
        content.push_str(&format_goal_backward_verification_section(stage));
    }
}

fn push_files_to_modify(content: &mut String, stage: &Stage) {
    if !stage.files.is_empty() {
        content.push_str("## Files to Modify\n\n");
        for file in &stage.files {
            content.push_str(&format!("- {file}\n"));
        }
        content.push('\n');
    }
}

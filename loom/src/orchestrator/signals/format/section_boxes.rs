//! Reminder boxes rendered inline in signal sections.

use crate::fs::docs_root::DocsRoot;

/// The "📝 KNOWLEDGE UPDATES REQUIRED" box shown to knowledge-family stages.
pub(super) fn append_knowledge_updates_required_box(content: &mut String, docs_root: &DocsRoot) {
    content.push_str("```text\n");
    content.push_str("┌────────────────────────────────────────────────────────────────────┐\n");
    content.push_str("│  📝 KNOWLEDGE UPDATES REQUIRED                                     │\n");
    content.push_str("│                                                                    │\n");
    let knowledge = docs_root.knowledge_prefix();
    let padding = " ".repeat(45_usize.saturating_sub(knowledge.len()));
    content.push_str(&format!("│  As you work, UPDATE {knowledge}:{padding}│\n"));
    content.push_str("│  - Entry points: Key files you discover                            │\n");
    content.push_str("│  - Patterns: Architectural patterns you find                       │\n");
    content.push_str("│  - Conventions: Coding conventions you learn                       │\n");
    content.push_str("│  - Mistakes: Errors you make and how to avoid them                 │\n");
    content.push_str("│                                                                    │\n");
    content.push_str("│  Use update, replace-section, or delete-section as appropriate.    │\n");
    content.push_str("└────────────────────────────────────────────────────────────────────┘\n");
    content.push_str("```\n\n");
}

pub(super) fn append_execution_path_box(
    content: &mut String,
    execution_path: &str,
    working_dir: &str,
) {
    // Execution path reminder box
    content.push_str("```text\n");
    content.push_str("┌────────────────────────────────────────────────────────────────────┐\n");
    content.push_str("│  📍 WHERE COMMANDS EXECUTE                                         │\n");
    content.push_str("│                                                                    │\n");
    content.push_str(&format!(
        "│  Acceptance criteria run from: {}{}│\n",
        execution_path,
        " ".repeat(39_usize.saturating_sub(execution_path.len()))
    ));
    content.push_str(&format!(
        "│  Formula: WORKTREE + working_dir = {}{}│\n",
        working_dir,
        " ".repeat(29_usize.saturating_sub(working_dir.len()))
    ));
    content.push_str("│                                                                    │\n");
    content.push_str("│  If cargo/npm fails with 'not found', check working_dir setting.   │\n");
    content.push_str("└────────────────────────────────────────────────────────────────────┘\n");
    content.push_str("```\n\n");
}

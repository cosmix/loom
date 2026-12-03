//! Recite immediate tasks and stage memory at the end of the signal.

use crate::models::stage::Stage;
use crate::orchestrator::signals::format::{
    helpers::{append_stage_end_sequence, extract_tasks_from_stage},
    section_boxes::append_empty_memory_box,
};
use crate::orchestrator::signals::types::EmbeddedContext;

const MEMORY_COMMANDS_HEAD: &str = concat!(
    "**Memory Commands:**\n",
    "- `loom memory note \"observation\" --evidence loom/src/x.rs:42` - Record a discovery\n",
    "- `loom memory decision \"choice\" --context \"rationale\" --evidence loom/src/x.rs:42` - Record a decision\n",
    "- `loom memory question \"open question\"` - Record an open question\n",
    "- `loom memory change \"file.rs - description\"` - Record a file change\n",
);

const MEMORY_COMMANDS_TAIL: &str = concat!(
    "- `loom memory show --all` - Show all stage memories\n",
    "- Evidence makes the entry checkable at distillation; an entry without evidence is a claim.\n\n",
);

/// RECITATION section: At end for maximum attention (Manus pattern)
/// Contains immediate tasks, task progression, and session memory
pub(in crate::orchestrator::signals) fn format_recitation_section(
    stage: &Stage,
    embedded_context: &EmbeddedContext,
) -> String {
    let mut content = String::new();

    // Context usage (high attention position - before tasks). Rendered as an
    // absolute token count against the stage's resident-token ceiling, not a
    // percentage - see `context_ceiling_tokens` on `Stage`/`StageDefinition`.
    if let (Some(tokens), Some(ceiling)) = (
        embedded_context.context_tokens,
        embedded_context.context_ceiling_tokens,
    ) {
        content.push_str(&format!("Context: {tokens} of {ceiling} tokens\n\n"));
    }

    push_immediate_tasks(&mut content, stage);

    // Embed stage memory at the END for maximum attention (Manus recitation pattern)
    content.push_str("## Stage Memory\n\n");
    if let Some(memory_content) = &embedded_context.memory_content {
        content.push_str("**YOUR WORKING MEMORY** - Notes and decisions from this stage:\n\n");
        content.push_str(memory_content);
        content.push('\n');
    } else {
        // CRITICAL: Show prominent prompt when memory is empty
        append_empty_memory_box(&mut content);
    }
    push_memory_commands(&mut content, &stage.id);

    content
}

fn push_immediate_tasks(content: &mut String, stage: &Stage) {
    content.push_str("## Immediate Tasks\n\n");
    let tasks = extract_tasks_from_stage(stage);
    if tasks.is_empty() {
        content.push_str("1. Review stage acceptance criteria above\n");
        content.push_str("2. Implement required changes\n");
        content.push_str("3. Verify all acceptance criteria are met\n");
    } else {
        for (i, task) in tasks.iter().enumerate() {
            content.push_str(&format!("{}. {task}\n", i + 1));
        }
    }
    append_stage_end_sequence(content);
    content.push('\n');
}

fn push_memory_commands(content: &mut String, stage_id: &str) {
    content.push_str(MEMORY_COMMANDS_HEAD);
    content.push_str(&format!("- `loom memory list --stage {stage_id}`\n"));
    content.push_str(MEMORY_COMMANDS_TAIL);
}

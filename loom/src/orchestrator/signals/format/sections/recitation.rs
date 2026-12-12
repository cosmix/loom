//! Recite the immediate tasks and the one memory section at the end of the signal.

use crate::models::stage::{Stage, StageType};
use crate::orchestrator::signals::format::helpers::{
    append_stage_end_sequence, extract_tasks_from_stage,
};
use crate::orchestrator::signals::types::EmbeddedContext;

const MEMORY_TRIGGER_TABLE: &str = concat!(
    "**SESSION MEMORY REQUIRED — RECORD AS YOU GO.** Record immediately when \
                 these happen, not at stage end - each entry is advice to your future self:\n\n",
    "| Trigger | Command |\n",
    "|---------|---------|\n",
    "| Mistake | `loom memory note \"mistake: ...\" --evidence loom/src/x.rs:42` |\n",
    "| Decision | `loom memory decision \"...\" --context \"...\" --evidence loom/src/x.rs:42` |\n",
    "| Surprise | `loom memory note \"found: ...\" --evidence loom/src/x.rs:42` |\n",
    "| Gotcha | `loom memory note \"gotcha: ...\"` |\n",
    "| File change | `loom memory change \"...\"` |\n",
    "| Question | `loom memory question \"...\"` |\n\n",
    "⚠️ NEVER use 'loom knowledge' in this stage — knowledge-distill curates \
                 memory into knowledge.\n",
    "⛔ NEVER use Claude Code's auto-memory system — ONLY 'loom memory' \
                 commands; anything else is invisible to loom.\n\n",
);

const RECORDED_MEMORY_IS_INPUT: &str = "Recorded memory entries are this stage's input: read them with `loom memory pending --group` and `loom memory show --all`. Findings you make while writing knowledge go straight into `loom knowledge update`; this section asks you to record nothing more.\n\n";

const NO_MEMORY_ON_RESUMED_WORK: &str = "No memory entries are recorded for this stage although earlier work exists. Record what you learned before completing; each entry is advice to your future self.\n\n";

/// RECITATION section: At end for maximum attention (Manus pattern)
/// Contains the immediate tasks and the stage memory section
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

    // Memory goes last, where attention is highest.
    push_stage_memory(&mut content, stage, embedded_context);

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

/// The signal's only `## Stage Memory` section. Knowledge-family stages read
/// recorded entries; the other stage types record them.
fn push_stage_memory(content: &mut String, stage: &Stage, embedded_context: &EmbeddedContext) {
    content.push_str("## Stage Memory\n\n");
    match stage.stage_type {
        StageType::Knowledge | StageType::KnowledgeDistill => {
            content.push_str(RECORDED_MEMORY_IS_INPUT);
        }
        StageType::Standard | StageType::IntegrationVerify => {
            push_recorded_memory(content, embedded_context);
            content.push_str(MEMORY_TRIGGER_TABLE);
            content.push_str(&format!(
                "- `loom memory list --stage {}` and `loom memory show --all` list what is recorded; an entry with --evidence is checkable at distillation, an entry without evidence is a claim.\n\n",
                stage.id
            ));
        }
    }
}

/// The recorded entries, or a paragraph when resumed work has none. A first
/// session with no entries gets neither.
fn push_recorded_memory(content: &mut String, embedded_context: &EmbeddedContext) {
    if let Some(memory_content) = &embedded_context.memory_content {
        content.push_str("**YOUR WORKING MEMORY** - Notes and decisions from this stage:\n\n");
        content.push_str(memory_content);
        content.push('\n');
    } else if embedded_context.is_resumed() {
        content.push_str(NO_MEMORY_ON_RESUMED_WORK);
    }
}

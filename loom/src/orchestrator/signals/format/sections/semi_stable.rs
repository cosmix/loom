//! Format stage-specific brief, knowledge and implementation guidance.

use crate::fs::docs_root::DocsRoot;
use crate::models::stage::StageType;
use crate::orchestrator::signals::format::{
    agy::format_agy_implementers_section, brief::format_stage_brief,
    codex::format_codex_implementers_section, helpers::format_subagent_timeout_section,
    sandbox_section::format_sandbox_section, section_boxes::append_knowledge_updates_required_box,
    skills::format_skill_recommendations,
};
use crate::orchestrator::signals::retrieval::STAGE_QUERY_INPUTS;
use crate::orchestrator::signals::types::EmbeddedContext;

const KNOWLEDGE_EMPTY_TREE_GUIDE: &str = concat!(
    "```\n",
    "┌────────────────────────────────────────────────────────────────────┐\n",
    "│  CRITICAL: KNOWLEDGE BASE IS EMPTY                                 │\n",
    "│                                                                    │\n",
    "│  Before implementing ANYTHING, you MUST explore and document:     │\n",
    "│                                                                    │\n",
    "│  1. Entry Points                                                   │\n",
    "│     - Main files, CLI entry, API endpoints                         │\n",
    "│                                                                    │\n",
    "│  2. Architectural Patterns                                         │\n",
    "│     - Error handling, state management, data flow                  │\n",
    "│                                                                    │\n",
    "│  3. Coding Conventions                                             │\n",
    "│     - Naming, file structure, testing patterns                     │\n",
    "│                                                                    │\n",
    "│  4. Mistakes and Lessons Learned                                   │\n",
    "│     - Document errors and how to avoid them                        │\n",
    "│                                                                    │\n",
    "│  This prevents wasted context on repeated exploration.             │\n",
    "└────────────────────────────────────────────────────────────────────┘\n",
    "```\n\n",
    "**Exploration Order (hierarchical):**\n\n",
    "1. **Entry Points First** - Find main.rs, index.ts, app.py, etc.\n",
    "2. **Core Modules** - Identify the key abstractions and data flow\n",
    "3. **Patterns** - Document error handling, logging, config approaches\n",
    "4. **Conventions** - Note naming, file organization, test patterns\n",
    "5. **Coverage** - Cover ALL areas you touch — no sampling.\n\n",
);

const KNOWLEDGE_EXTEND_GUIDE: &str = concat!(
    "**Extend the knowledge base** as you work:\n\n",
    "- Check for undocumented modules in your working area\n",
    "- Record new insights about system behavior\n",
    "- Document edge cases and gotchas for future sessions\n\n",
);

const KNOWLEDGE_COMMANDS: &str = concat!(
    "**Commands:**\n\n",
    "| Discovery Type | Command |\n",
    "|----------------|--------|\n",
    "| Key entry point | `loom knowledge update entry-points \"## Section\\n\\n- path/file.rs - description\"` |\n",
    "| Architectural pattern | `loom knowledge update patterns \"## Pattern Name\\n\\n- How it works\"` |\n",
    "| Coding convention | `loom knowledge update conventions \"## Convention\\n\\n- Details\"` |\n",
    "| Mistake/lesson | `loom knowledge update mistakes \"## What happened\\n\\n- Details\"` |\n",
    "| Detail too long for a tier-1 file | `loom knowledge update <category>/<slug> \"## Section\\n\\n- Details\"` |\n\n",
    "**For long content, use stdin:** `loom knowledge update <file> - <<'EOF'`\n\n",
    "Use `loom knowledge replace-section` or `delete-section` for existing sections. Write knowledge only through these commands, never with a file tool or a shell redirect, `sed` or script.\n\n",
);

const DISTILL_REVIEW_DOC: &str = concat!(
    "**Review Document:**\n\n",
    "Generate a change summary for human reviewers:\n",
    "```bash\nloom review\n```\n\n",
    "```text\n",
    "┌────────────────────────────────────────────────────────────────────┐\n",
    "│  📄 DOCUMENTATION UPDATE REQUIRED                                  │\n",
    "│                                                                    │\n",
    "│  Update user-facing docs to reflect this plan's changes:           │\n",
    "│  - README.md: new commands, features, config, workflows            │\n",
    "│  - CONTRIBUTING.md: new dev patterns, build steps                  │\n",
    "│  - Other docs referencing changed functionality                    │\n",
    "│                                                                    │\n",
    "│  Only update relevant sections. Skip if no user-facing changes.    │\n",
    "│                                                                    │\n",
    "│  ⚠️  System knowledge → loom knowledge update                      │\n",
    "│  Do NOT modify the project's CLAUDE.md — it is the user's file.   │\n",
    "└────────────────────────────────────────────────────────────────────┘\n",
    "```\n\n",
);

const ULTRACODE_SECTION: &str = concat!(
    "## Ultracode Mode\n\n",
    "This stage is licensed for ultracode workflow orchestration. Use the Workflow tool\n",
    "for the large fan-out this stage was designed for; scale agent count to the work.\n",
    "Workflow agents are subagents (Rule 5 applies — no commits, no stage completion);\n",
    "the stage's gate runs after them and the main agent commits. Do not exceed the stage's\n",
    "scope just because orchestration is available.\n",
    "Workflow fan-out spawns CLAUDE subagents only: the native lanes (codex and agy) are the daemon's, which starts their units from its queue, so a Workflow script never addresses them.\n\n",
);

/// SEMI-STABLE section: per-stage content (brief, facts), never per-session
pub(in crate::orchestrator::signals) fn format_semi_stable_section(
    embedded_context: &EmbeddedContext,
    stage_type: StageType,
    stage_id: &str,
) -> String {
    let mut content = String::new();
    // Label the brief with the query inputs to avoid repeating the stage description.
    if let Some(pack) = &embedded_context.context_pack {
        content.push_str(&format_stage_brief(pack, stage_id, STAGE_QUERY_INPUTS));
    }

    match stage_type {
        StageType::Knowledge | StageType::KnowledgeDistill => {
            let default_root = DocsRoot::default();
            let docs_root = embedded_context.docs_root.as_ref().unwrap_or(&default_root);
            append_knowledge_updates_required_box(&mut content, docs_root);
            push_knowledge_management(&mut content, embedded_context, stage_type);
        }
        // The memory section of these stages is rendered by the recitation.
        StageType::Standard | StageType::IntegrationVerify => {}
    }

    // A distill session works alone, so no lane text applies to it.
    if stage_type != StageType::KnowledgeDistill {
        push_implementer_lanes(&mut content, embedded_context);
    }

    // Tell the session the same explicit budget the orchestrator measures from outside.
    if let Some(timeout_secs) = embedded_context.subagent_timeout_secs {
        content.push_str(&format_subagent_timeout_section(timeout_secs));
    }

    if embedded_context.ultracode {
        content.push_str(ULTRACODE_SECTION);
    }

    if let Some(sandbox_summary) = &embedded_context.sandbox_summary {
        content.push_str(&format_sandbox_section(sandbox_summary));
    }

    if !embedded_context.skill_recommendations.is_empty() {
        content.push_str(&format_skill_recommendations(
            &embedded_context.skill_recommendations,
        ));
    }

    content
}

/// The Implementers section of each native lane the stage lists.
fn push_implementer_lanes(content: &mut String, embedded_context: &EmbeddedContext) {
    if embedded_context.implementers.includes_codex() {
        if embedded_context.no_unit_queue {
            content.push_str(
                "## Codex Implementers\n\n\
                 This stage has no unit queue: the Codex lane is not available; give the work to Claude workers.\n\n",
            );
        } else {
            content.push_str(&format_codex_implementers_section(
                &embedded_context.implementers,
                &embedded_context.codex_lane,
            ));
        }
    }
    if embedded_context.implementers.includes_agy() {
        if embedded_context.no_unit_queue {
            content.push_str(
                "## Agy Implementers\n\n\
                 This stage has no unit queue: the agy lane is not available; give the work to Claude workers.\n\n",
            );
        } else {
            content.push_str(&format_agy_implementers_section(
                &embedded_context.implementers,
                &embedded_context.agy_lane,
            ));
        }
    }
}

fn push_knowledge_management(
    content: &mut String,
    embedded_context: &EmbeddedContext,
    stage_type: StageType,
) {
    content.push_str("## Knowledge Management\n\n");
    if embedded_context.knowledge_tree_empty {
        content.push_str(KNOWLEDGE_EMPTY_TREE_GUIDE);
    } else {
        content.push_str(KNOWLEDGE_EXTEND_GUIDE);
    }
    content.push_str(KNOWLEDGE_COMMANDS);

    if stage_type == StageType::KnowledgeDistill {
        content.push_str(DISTILL_REVIEW_DOC);
    }
}

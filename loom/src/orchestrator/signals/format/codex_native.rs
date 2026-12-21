//! Native worker guidance for the Codex Implementers section.
//!
//! The stage's main agent launches Codex workers with `loom subagents start`.
//! The lane-neutral doctrine lives in `native_doctrine`; this file holds what
//! only Codex says.

use super::super::native_doctrine::{self, NativeLane};
use super::push_codex_intro;
use crate::codex::limits::UNIT_DEADLINE_MS;
use crate::codex::{
    CODEX_IMPLEMENTER_EFFORT, CODEX_IMPLEMENTER_MODEL_ASTRA, CODEX_IMPLEMENTER_MODEL_LUNA,
    CODEX_IMPLEMENTER_MODEL_SOL, CODEX_IMPLEMENTER_MODEL_TERRA,
};
use crate::models::stage::Implementers;

const CODEX_LANE: NativeLane = NativeLane {
    name: "Codex",
    upper: "CODEX",
    provider: "codex",
    effort: CODEX_IMPLEMENTER_EFFORT,
    plugin_rule: "Never spawn the plugin's `codex:codex-rescue`. ",
    push_intro: push_codex_intro,
    push_model_lines,
    push_unit_size,
    push_kit_and_blast,
    push_scope_head,
};

/// Push the whole native-lane doctrine after the section heading.
pub(super) fn push_native_doctrine(content: &mut String, implementers: &Implementers) {
    native_doctrine::push_native_doctrine(content, implementers, &CODEX_LANE);
}

/// Push one `--model` line per tier.
fn push_model_lines(content: &mut String) {
    content.push_str(&format!(
        concat!(
            "  `--model {TERRA}` for implementation, integration tests, boilerplate, scaffolding and simple unit tests;\n",
            "  `--model {SOL}` for a substantial well-specified unit (about 4 to 6 file-sized changes) or a terra unit that failed once;\n",
            "  `--model {LUNA}` for mechanical work only;\n",
            "  `--model {ASTRA}` after a lower tier failed or when the user or plan asks.\n",
        ),
        TERRA = CODEX_IMPLEMENTER_MODEL_TERRA,
        SOL = CODEX_IMPLEMENTER_MODEL_SOL,
        LUNA = CODEX_IMPLEMENTER_MODEL_LUNA,
        ASTRA = CODEX_IMPLEMENTER_MODEL_ASTRA,
    ));
}

/// Push the per-model sizing; ends mid-line so the shared deadline text follows.
fn push_unit_size(content: &mut String) {
    content.push_str(&format!(
        concat!(
            "Size per file-sized change at high effort:\n",
            "  {SOL} takes about 3 minutes and 50,000 tokens of context; {TERRA} about 1 minute and\n",
            "  20,000 tokens. Each unit starts near 23,000 tokens. Use `--effort xhigh` only for a unit the plan marks as algorithmically hard, and budget twice the time for it. Pass `--effort medium` for a terra unit that is boilerplate or scaffolding. Keep peak context\n",
            "  at most about 250,000 tokens and finish well inside the {UNIT_DEADLINE_MS} ms deadline: about 4 to 6\n",
            "  file-sized changes on sol, about 12 on terra. ",
        ),
        SOL = CODEX_IMPLEMENTER_MODEL_SOL,
        TERRA = CODEX_IMPLEMENTER_MODEL_TERRA,
        UNIT_DEADLINE_MS = UNIT_DEADLINE_MS,
    ));
}

/// Push the navigation-kit bullet and the head of the blast-radius bullet.
fn push_kit_and_blast(content: &mut String) {
    content.push_str(concat!(
        "- CODEX ALREADY CARRIES A NAVIGATION KIT: every worker gets `loom map --find-all`, `loom map --outline`,\n",
        "  `loom map --impact` and `loom knowledge context --query` anchors, and reads AGENTS.md, never CLAUDE.md\n",
        "  or doc/loom/knowledge/ - do not re-paste that guidance. Its one blind spot: the index reflects the\n",
        "  branch point, so it cannot see a sibling worker's edits this session - name the file.\n",
        "- BLAST RADIUS: a worker runs with approval `never` in a boundary with a private Codex home (no operator\n",
        "  Codex config, rules, hooks or MCP servers load) and edits anything under the worktree without asking,\n",
        "  except `.loom`, `.git` and `.claude`, which are read-only. No Loom or Claude hook runs for its commands\n",
        "  and it reaches no network but the allowlist proxy. ",
    ));
}

/// Push the head of the lane-scope bullet.
fn push_scope_head(content: &mut String) {
    content.push_str(
        "- WHAT CODEX IS FOR: luna takes mechanical work only (scaffolding, very small and easy unit\n\
         tests, boilerplate, minor UI layout fixes); terra takes implementation, integration tests and\n\
         the other unit tests; sol takes substantial units and failed terra units; astra takes a unit\n\
         the lower tiers failed, or is chosen on request.\n\
         A unit whose own attempt fails its checks goes one rung up on its own provider (luna, terra,\n\
         sol, astra) with its partial work, its report and the failing output. A failing test, failed\n\
         criterion or review finding in code codex wrote, found after its unit returned, goes to a\n\
         Claude fix worker (`loom-software-engineer`, then the ladder), never back to codex.\n",
    );
}

#[cfg(test)]
mod tests {
    use super::super::format_codex_implementers_section;
    use crate::codex::limits::UNIT_DEADLINE_MS;
    use crate::codex::{
        CodexLane, CODEX_IMPLEMENTER_MODEL_ASTRA, CODEX_IMPLEMENTER_MODEL_LUNA,
        CODEX_IMPLEMENTER_MODEL_SOL, CODEX_IMPLEMENTER_MODEL_TERRA,
    };
    use crate::models::stage::{Implementer, Implementers};
    use crate::native_worker::ids::NATIVE_DEADLINE_SECS;
    use crate::orchestrator::signals::test_prose::collapse_whitespace;

    fn native_text(implementers: &Implementers) -> String {
        format_codex_implementers_section(implementers, &CodexLane::Native)
    }

    fn codex_only() -> Implementers {
        Implementers::new(vec![Implementer::Codex])
    }

    #[test]
    fn native_text_names_every_command() {
        let text = collapse_whitespace(&native_text(&codex_only()));
        let deadline = format!("{UNIT_DEADLINE_MS} ms deadline");
        for needle in [
            "loom subagents start --provider codex",
            "loom subagents watch --worker codex:<unit-id>",
            "loom subagents result",
            "loom subagents status",
            "loom subagents message",
            "loom subagents cancel",
            "--timeout 3600",
            "loom request status <id> --wait 90",
            "admitted as",
            deadline.as_str(),
            "git status --short",
            ".loom/work/",
            "SAME unit id",
            "6 when a bound worker is hung",
            "5 when worker identity or terminal evidence is unknown, which is never success",
            "VERIFICATION NEVER GOES TO CODEX",
            "WHAT CODEX IS FOR",
        ] {
            assert!(text.contains(needle), "native text lacks {needle:?}");
        }
    }

    /// Admission refuses `--after` for a unit never admitted, and a start after a full review
    /// round is refused, so the text states both.
    #[test]
    fn native_text_states_the_start_refusals() {
        let text = collapse_whitespace(&native_text(&codex_only()));
        assert!(text
            .contains("start it only after `loom request status` shows the earlier one admitted"));
        assert!(!text.contains("starting them together"));
        assert!(text.contains("full (unscoped) review round"));
        assert!(text.contains("is refused (exit 3)"));
    }

    #[test]
    fn native_text_reserves_worker_launch_for_the_main_agent() {
        let text = collapse_whitespace(&native_text(&codex_only()));
        assert!(text.contains("Never spawn the plugin's `codex:codex-rescue`"));
        assert!(text.contains("Only YOU, the stage's main agent, can run `loom subagents start`"));
    }

    #[test]
    fn native_text_interpolates_models_and_effort() {
        let text = native_text(&codex_only());
        for model in [
            CODEX_IMPLEMENTER_MODEL_TERRA,
            CODEX_IMPLEMENTER_MODEL_SOL,
            CODEX_IMPLEMENTER_MODEL_ASTRA,
            CODEX_IMPLEMENTER_MODEL_LUNA,
        ] {
            assert!(text.contains(&format!("--model {model}")), "{model}");
        }
        assert!(text.contains("--effort high"));
    }

    #[test]
    fn native_text_constants_match_the_runtime() {
        assert_eq!(NATIVE_DEADLINE_SECS * 1000, 1_500_000);
    }

    #[test]
    fn native_intro_explains_mixed_lane_routing() {
        let mixed = Implementers::new(vec![Implementer::Codex, Implementer::Claude]);
        assert!(native_text(&mixed).contains("PER SUBAGENT"));
        assert!(!native_text(&codex_only()).contains("PER SUBAGENT"));
    }
}

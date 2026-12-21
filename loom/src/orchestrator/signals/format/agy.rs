//! Agy implementer guidance for stage signals.
//!
//! The full doctrine comes from `native_doctrine`, shared with Codex. When the
//! stage also has a native Codex lane its section already carries every shared
//! rule, so agy gets a short form that names only the differences.

use super::native_doctrine::{push_native_doctrine, push_unavailable_fallback, NativeLane};
use crate::agy::{
    AgyLane, AGY_IMPLEMENTER_EFFORT, AGY_MODEL_CARBON, AGY_MODEL_HELIUM, AGY_MODEL_NEON,
    AGY_SUBSTANTIAL_EFFORT,
};
use crate::codex::limits::UNIT_DEADLINE_MS;
use crate::codex::CodexLane;
use crate::models::stage::{Implementers, Stage};

const AGY_LANE_DESCRIPTOR: NativeLane = NativeLane {
    name: "agy",
    upper: "AGY",
    provider: "agy",
    effort: AGY_IMPLEMENTER_EFFORT,
    plugin_rule: "",
    push_intro: push_agy_intro,
    push_model_lines,
    push_unit_size,
    push_kit_and_blast,
    push_scope_head,
};

/// Format guidance for a stage whose licensed lanes include agy.
///
/// The caller resolves both lanes. An unavailable lane gives the reason and
/// the Claude fallback; a native lane gives the launch rules, in short form
/// when the Codex section above already carries them.
pub(crate) fn format_agy_implementers_section(
    implementers: &Implementers,
    agy_lane: &AgyLane,
    codex_lane: &CodexLane,
) -> String {
    let mut content = String::from("## Agy Implementers\n\n");
    match agy_lane {
        AgyLane::Unavailable(reason) => push_unavailable_fallback(
            &mut content,
            "agy",
            AGY_MODEL_HELIUM,
            AGY_MODEL_NEON,
            reason,
        ),
        AgyLane::Native if implementers.includes_codex() && *codex_lane == CodexLane::Native => {
            push_short_form(&mut content)
        }
        AgyLane::Native => push_native_doctrine(&mut content, implementers, &AGY_LANE_DESCRIPTOR),
    }
    content
}

/// Write the lane warning for `stage` to stderr, which in the daemon is the
/// orchestrator log. Runs once per generated stage signal.
pub(crate) fn log_agy_lane_warning(stage: &Stage, lane: &AgyLane) {
    if let Some(warning) = agy_lane_warning(stage, lane) {
        eprintln!("{warning}");
    }
}

/// The orchestrator-log line for a stage that lists agy while the lane is
/// unavailable; `None` otherwise.
pub(super) fn agy_lane_warning(stage: &Stage, lane: &AgyLane) -> Option<String> {
    let AgyLane::Unavailable(reason) = lane else {
        return None;
    };
    if !stage.implementers.includes_agy() {
        return None;
    }
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    };
    Some(format!(
        "Warning: stage {} lists agy in implementers but the agy lane is \
         unavailable{reason}; its agy work goes to Claude",
        stage.id
    ))
}

fn push_agy_intro(content: &mut String, implementers: &Implementers) {
    if implementers.is_mixed() {
        content.push_str(&format!(
            "This stage MIXES lanes. Choose the lane PER SUBAGENT, not once for the whole stage - list\n\
             order means nothing and no lane is first or default. agy takes straightforward,\n\
             well-specified pieces when its quota has room ({AGY_MODEL_HELIUM}: implementation, integration\n\
             tests, boilerplate, scaffolding, simple unit tests; {AGY_MODEL_NEON} at effort {AGY_SUBSTANTIAL_EFFORT}: a substantial\n\
             well-specified unit or a helium unit that failed once; {AGY_MODEL_CARBON}: when the lower tiers\n\
             fail the piece, or when the user or plan asks); Claude takes the rest.\n"
        ));
    } else {
        content.push_str(&format!(
            "agy takes this stage's straightforward, well-specified pieces: {AGY_MODEL_HELIUM} implementation,\n\
             integration tests, boilerplate, scaffolding and simple unit tests; {AGY_MODEL_NEON} at effort\n\
             {AGY_SUBSTANTIAL_EFFORT} a substantial well-specified unit or a helium unit that failed once;\n\
             {AGY_MODEL_CARBON} when the lower tiers fail the piece, or when the user or plan asks. The Claude escalation paths below were never\n\
             implementation lanes and still apply.\n"
        ));
    }
}

fn push_model_lines(content: &mut String) {
    content.push_str(&format!(
        concat!(
            "  `--model {HELIUM}` for implementation, integration tests, boilerplate, scaffolding and simple unit tests;\n",
            "  `--model {NEON} --effort {MEDIUM}` for a substantial well-specified unit or a helium unit that failed once;\n",
            "  `--model {CARBON}` when the lower tiers fail the piece, or when the user or plan asks.\n",
        ),
        HELIUM = AGY_MODEL_HELIUM,
        NEON = AGY_MODEL_NEON,
        MEDIUM = AGY_SUBSTANTIAL_EFFORT,
        CARBON = AGY_MODEL_CARBON,
    ));
}

/// Unit sizing; the XHIGH wording is pinned, and no other sentence names xhigh.
fn push_unit_size(content: &mut String) {
    content.push_str(&format!(
        concat!(
            "Each unit starts near 13,000 tokens. No per-change rates are measured for agy:\n",
            "  give a {NEON} unit about 4 to 6 file-sized changes and a {HELIUM} unit about 12,\n",
            "  as on Codex sol and terra. Use `--effort xhigh` only for a unit the plan marks as algorithmically hard. {CARBON} tops out at `--effort high`.\n",
            "  Keep peak context at most about 250,000 tokens and finish well inside the {UNIT_DEADLINE_MS} ms deadline. ",
        ),
        NEON = AGY_MODEL_NEON,
        HELIUM = AGY_MODEL_HELIUM,
        CARBON = AGY_MODEL_CARBON,
        UNIT_DEADLINE_MS = UNIT_DEADLINE_MS,
    ));
}

fn push_kit_and_blast(content: &mut String) {
    content.push_str(concat!(
        "- AGY ALREADY CARRIES A NAVIGATION KIT: each worker's private agy state directory holds loom's\n",
        "  AGENTS.md doctrine as its rules file (`loom map --find-all`, `loom map --outline`,\n",
        "  `loom map --impact` and `loom knowledge context --query` anchors); it never reads CLAUDE.md or\n",
        "  doc/loom/knowledge/ - do not re-paste that guidance. Its one blind spot: the index reflects the\n",
        "  branch point, so it cannot see a sibling worker's edits this session - name the file.\n",
        "- BLAST RADIUS: a worker runs in the same boundary as a Codex worker, with a private agy state\n",
        "  directory (no operator agy settings, rules or login load), and edits anything under the worktree\n",
        "  without asking, except `.loom`, `.git`, `.claude`, `.codex`, `.agents` and `.gemini`, which are\n",
        "  read-only. No Loom or Claude hook runs for its commands. agy has no command-level network isolation\n",
        "  of its own: the boundary's allowlist proxy is its only network limit. ",
    ));
}

fn push_scope_head(content: &mut String) {
    content.push_str(&format!(
        "- WHAT AGY IS FOR: {AGY_MODEL_HELIUM} takes implementation, integration tests,\n\
         boilerplate, scaffolding and simple unit tests; {AGY_MODEL_NEON} takes substantial units and failed\n\
         helium units; {AGY_MODEL_CARBON} when the lower tiers fail the piece, or when the user or plan asks. A unit whose own attempt fails its checks\n\
         goes one rung up on its own provider (helium, neon, carbon) with its partial work, its report\n\
         and the failing output. A failing test, failed criterion or review finding in code agy wrote,\n\
         found after its unit returned, goes to a Claude fix worker (`loom-software-engineer`, then\n\
         the ladder), never back to agy.\n"
    ));
}

/// The form used when the native Codex lane's section already carries the shared rules.
fn push_short_form(content: &mut String) {
    content.push_str(concat!(
        "Agy units follow every rule of the Codex Implementers section above: start, verdict, chain,\n",
        "one watch per wave, harvest, steer and cancel, unit size and deadline, the shared limit of 6\n",
        "running workers, the ladder (a failed unit moves up its own provider's ladder; fixes of returned work go to a Claude worker), the brief, the blast radius and verification.\n",
        "Only these differ:\n",
        "- LANE CHOICE: agy takes the pieces codex would take; choose the lane per piece by its nature and\n",
        "  each lane's quota. List order means nothing and no lane is first or default.\n",
    ));
    content.push_str(&format!(
        "- START: `loom subagents start --provider agy --unit-id <unit-id> --brief <absolute brief path> --model <model> --effort {AGY_IMPLEMENTER_EFFORT}`,\n\
         \x20 with the model chosen per tier:\n"
    ));
    push_model_lines(content);
    content.push_str(&format!(
        "  Use `--effort xhigh` only for a unit the plan marks as algorithmically hard. {AGY_MODEL_CARBON} tops out at `--effort high`.\n"
    ));
    content.push_str(concat!(
        "- SELECTOR: agy units are `--worker agy:<unit-id>` in watch, result, status, message and cancel;\n",
        "  name them in the wave's one watch. `--after` takes `codex:` and `agy:` units alike.\n",
        "- SIZE: each unit starts near 13,000 tokens. No per-change rates are measured for agy: size a\n",
    ));
    content.push_str(&format!(
        "  unit as on Codex sol ({AGY_MODEL_NEON}) and terra ({AGY_MODEL_HELIUM}).\n"
    ));
    content.push_str(concat!(
        "- STATE AND RULES: each worker runs with a private agy state directory that holds loom's\n",
        "  AGENTS.md doctrine as its rules file; no operator agy settings, rules or login load, and its\n",
        "  `.gemini`, `.agents`, `.claude`, `.codex`, `.git` and `.loom` are read-only.\n",
        "- NETWORK: agy has no command-level network isolation of its own; the boundary's allowlist\n",
        "  proxy is its only network limit.\n",
    ));
}

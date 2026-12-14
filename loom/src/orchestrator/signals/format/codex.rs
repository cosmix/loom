//! Codex implementer guidance for stage signals.

use crate::codex::{CodexLane, CODEX_IMPLEMENTER_MODEL_SOL, CODEX_IMPLEMENTER_MODEL_TERRA};
use crate::models::stage::{Implementers, Stage};

/// Format guidance for a stage whose licensed lanes include Codex.
///
/// The caller resolves the lane. An available lane gives the main agent
/// the native launch rules. An unavailable lane gives the reason and the
/// Claude fallback.
pub(crate) fn format_codex_implementers_section(
    implementers: &Implementers,
    lane: &CodexLane,
) -> String {
    let mut content = String::new();
    content.push_str("## Codex Implementers\n\n");

    match lane {
        CodexLane::Unavailable(reason) => push_codex_unavailable_fallback(&mut content, reason),
        CodexLane::Native => codex_native::push_native_doctrine(&mut content, implementers),
    }

    content
}

/// Write [`codex_lane_warning`] for `stage` to stderr, which in the daemon
/// is the orchestrator log. Runs once per generated stage signal.
pub(crate) fn log_codex_lane_warning(stage: &Stage, lane: &CodexLane) {
    if let Some(warning) = codex_lane_warning(&stage.id, &stage.implementers, lane) {
        eprintln!("{warning}");
    }
}

/// The orchestrator-log line for a stage signal whose stage lists codex
/// while the lane is unavailable; `None` otherwise.
fn codex_lane_warning(
    stage_id: &str,
    implementers: &Implementers,
    lane: &CodexLane,
) -> Option<String> {
    let CodexLane::Unavailable(reason) = lane else {
        return None;
    };
    if !implementers.includes_codex() {
        return None;
    }
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    };
    Some(format!(
        "Warning: stage {stage_id} lists codex in implementers but the Codex lane is \
         unavailable{reason}; its Codex work goes to Claude"
    ))
}

/// Push the fallback doctrine used when the codex lane is licensed but unavailable.
fn push_codex_unavailable_fallback(content: &mut String, reason: &str) {
    content.push_str(&format!(
        "This stage lists codex in `implementers`, but the lane is UNAVAILABLE on this machine.\n\
         Route {CODEX_IMPLEMENTER_MODEL_TERRA}- and\n\
         {CODEX_IMPLEMENTER_MODEL_SOL}-tier work (implementation, integration tests, substantial units) to\n\
         sonnet (`loom-software-engineer`) and boilerplate, scaffolding and simple unit tests\n\
         to haiku (`loom-software-developer`).\n"
    ));
    if !reason.is_empty() {
        content.push_str(&format!("Reason: {reason}\n"));
    }
}

/// Push the licensed-lanes summary and the always-applies judgment/verification paragraph.
fn push_codex_intro(content: &mut String, implementers: &Implementers) {
    content.push_str(&format!(
        "Implementation lanes licensed for this stage: {implementers}.\n"
    ));
    if implementers.is_mixed() {
        content.push_str(
            "This stage MIXES lanes. Choose the lane PER SUBAGENT, not once for the whole stage -\n\
             list order means nothing. Codex takes straightforward, well-specified pieces when its\n\
             quota has room (terra: implementation, integration tests, boilerplate, scaffolding, simple\n\
             unit tests; sol: a substantial well-specified unit or a terra unit that failed once; luna and astra:\n\
             only when the user or plan asks); Claude takes the rest.\n\
             Codex for one file set and loom-software-engineer (sonnet) for another in one stage is\n\
             the intended shape, not a contradiction.\n\
             Codex may take a bounded exploratory piece: one that explores an unfamiliar path inside the\n\
             files it owns, using the navigation kit, with pinned interfaces, an equivalent sandbox and\n\
             mechanical acceptance. Open-ended exploration across modules, unknown-cause debugging,\n\
             failing-test convergence, verification, review and planning stay with Claude.\n",
        );
    } else {
        content.push_str(
            "Codex takes this stage's straightforward, well-specified pieces: terra implementation, integration\n\
             tests, boilerplate, scaffolding and simple unit tests; sol a substantial well-specified unit\n\
             or a terra unit that failed once; luna and astra only when the user or plan asks. The\n\
             Claude escalation paths below were never implementation lanes and still apply.\n\
             Codex may take a bounded exploratory piece: one that explores an unfamiliar path inside the\n\
             files it owns, using the navigation kit, with pinned interfaces, an equivalent sandbox and\n\
             mechanical acceptance. Open-ended exploration across modules, unknown-cause debugging,\n\
             failing-test convergence, verification, review and planning stay with Claude.\n",
        );
    }
    content.push_str(
        "Regardless of the list: YOU, the stage's main agent, keep the decisions and route\n\
         architecture implementation to opus, loom-advisor (fable) diagnoses after an opus failure at effort high,\n\
         and verification never moves to codex - see below.\n\n",
    );
}

/// Push the exit-code meanings of `loom subagents watch`.
fn push_watch_exit_meanings(content: &mut String) {
    content.push_str(concat!(
        "  when every bound worker has fresh, correlated success evidence; 2 when the wait deadline\n",
        "  passed (not proof any worker died); 3 when a bound worker failed or was cancelled; 4 when a\n",
        "  wait for this parent session already exists (`AlreadyWaiting` for the same worker set or `Busy`\n",
        "  for a different set), with no second monitor started; 5 when worker identity or terminal\n",
        "  evidence is unknown, which is never success; 6 when a bound worker is hung. For a Claude\n",
        "  worker, 6 means no transcript growth past the stall budget (`--stall-secs`, default the\n",
        "  stage's `subagent_timeout_secs`, else 600 s). `TaskStop` the worker, confirm it stopped,\n",
        "  and re-delegate the remainder in a smaller brief.\n",
    ));
}

/// Push the lane-scope bullet.
fn push_codex_scope_bullet(content: &mut String) {
    content.push_str(
        "- WHAT CODEX IS FOR: terra takes implementation, integration tests, boilerplate, scaffolding and\n\
         simple unit tests; sol takes substantial units and failed terra units;\n\
         luna and astra only on request.\n\
         Codex writes first implementations only: a failing test, failed criterion or review finding in\n\
         code codex wrote goes to a Claude fix worker (`loom-software-engineer`, then the ladder), never\n\
         back to codex.\n\
         Codex takes these pieces when the stage licenses it, it is available and quota has room. Not\n\
         opus work (architecture across modules, new algorithms, concurrency, security-sensitive\n\
         code), fable work (visual/UI design, hard algorithmic design), or loom-advisor's\n\
         role after an opus failure - route by what the task needs, not by what the stage lists.\n",
    );
}

/// Push the verification-ownership bullet.
fn push_codex_verification_bullet(content: &mut String) {
    content.push_str(
        "- VERIFICATION NEVER GOES TO CODEX: codex subagents implement and report, never verify,\n\
         commit, or run `loom stage complete`. The gate is the orchestrator's\n\
         single `loom check` (integration-verify keeps its own gate); YOU own the six-dimension review\n\
         and commit at the end of the stage through `loom stage commit` - never take a codex\n\
         agent's word its own work is correct, and never have codex review its own output.\n\n",
    );
}

#[cfg(test)]
mod tests {
    use super::{codex_lane_warning, format_codex_implementers_section};
    use crate::codex::CodexLane;
    use crate::models::stage::{Implementer, Implementers};

    #[test]
    fn unavailable_lane_warns_for_a_codex_stage() {
        let codex = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable("no qualified sandbox".to_string());
        let warning = codex_lane_warning("api", &codex, &lane).expect("a warning");
        assert_eq!(
            warning,
            "Warning: stage api lists codex in implementers but the Codex lane is \
             unavailable: no qualified sandbox; its Codex work goes to Claude"
        );
    }

    #[test]
    fn no_warning_for_a_native_lane_or_a_claude_stage() {
        let codex = Implementers::new(vec![Implementer::Codex]);
        let unavailable = CodexLane::Unavailable("missing".to_string());
        assert_eq!(codex_lane_warning("api", &codex, &CodexLane::Native), None);
        let claude = Implementers::default();
        assert_eq!(codex_lane_warning("api", &claude, &unavailable), None);
    }

    #[test]
    fn unavailable_text_appends_the_reason() {
        let implementers = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable("no qualified sandbox".to_string());
        let rendered = format_codex_implementers_section(&implementers, &lane);

        let unavailable_at = rendered.find("UNAVAILABLE").expect("names UNAVAILABLE");
        let reason_at = rendered
            .find("Reason: no qualified sandbox\n")
            .expect("carries the reason");
        assert!(unavailable_at < reason_at);
        assert!(rendered.contains("loom-software-engineer"));
        assert!(!rendered.contains("loom subagents start"));
        assert!(!rendered.contains("subagent_type"));
    }

    #[test]
    fn unavailable_text_with_empty_reason_has_no_reason_line() {
        let implementers = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable(String::new());
        let rendered = format_codex_implementers_section(&implementers, &lane);

        assert!(rendered.contains("UNAVAILABLE"));
        assert!(!rendered.contains("Reason:"));
    }
}

#[path = "codex_native.rs"]
mod codex_native;

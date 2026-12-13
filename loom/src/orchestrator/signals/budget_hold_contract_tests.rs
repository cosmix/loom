//! Contract: the Subagent Response Budget names the hold a running Claude
//! subagent puts on a stall kill, and the transcript-growth window it states
//! is the stage's budget times `STALL_ESCALATION_MULTIPLIER`.

use super::recovery_format::format_recovery_signal;
use super::types::EmbeddedContext;
use super::RecoverySignalContent;
use crate::models::stage::Stage;
use crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER;

const HEADING: &str = "## Subagent Response Budget";

/// The budget section of a crash-recovery signal for a stage whose subagent
/// budget is `timeout_secs`.
fn budget_section(timeout_secs: u64) -> String {
    let stage = Stage {
        id: "s1".to_string(),
        name: "Stage One".to_string(),
        subagent_timeout_secs: Some(timeout_secs),
        ..Stage::default()
    };
    let content = RecoverySignalContent::for_crash(
        "session-recovered".into(),
        "s1".into(),
        "session-crashed".into(),
        None,
        1,
    );
    let signal = format_recovery_signal(&content, &stage, &EmbeddedContext::default());
    let start = signal
        .find(HEADING)
        .unwrap_or_else(|| panic!("no budget section in the recovery signal:\n{signal}"));
    let rest = &signal[start + HEADING.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    format!("{HEADING}{}", &rest[..end])
}

#[test]
fn budget_copy_names_the_subagent_hold() {
    for timeout_secs in [900_u64, 450] {
        let section = budget_section(timeout_secs);
        assert!(
            section.contains("a Claude subagent of this session that is still running"),
            "the budget copy omits the running-subagent hold:\n{section}"
        );
        let window = timeout_secs * STALL_ESCALATION_MULTIPLIER;
        assert!(
            section.contains(&format!("transcript has grown within the last {window}s")),
            "the subagent window must be {timeout_secs}s times the escalation multiplier \
             ({window}s):\n{section}"
        );
    }
}

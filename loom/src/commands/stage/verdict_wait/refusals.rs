//! Text for recorded filing refusals.
use super::filings::RecordedRefusal;
use super::MAX_VERDICT_WAIT_SECS;
use crate::models::dispute::strip_control;

/// The wait for filings whose ticket the relay hook has not taken yet. The hook
/// runs when the Bash call that filed ends, so only a later call can tell a
/// relayed filing from one that never reached it.
pub(super) fn not_relayed(stage_id: &str, ids: &[String]) -> String {
    let ids: Vec<String> = ids.iter().map(|id| id.chars().take(8).collect()).collect();
    format!(
        "pending: dispute filing {} is not relayed to the daemon yet: the relay hook runs when \
         the Bash call that filed it ends. Run `loom stage verdict {stage_id} --wait \
         {MAX_VERDICT_WAIT_SECS}` again now, alone in its own Bash call, not chained to the filing.",
        ids.join(", ")
    )
}

pub(super) fn refused_filings(_stage_id: &str, refused: &[RecordedRefusal]) -> String {
    let mut text =
        String::from("refused: no open dispute: the daemon refused your dispute filing.\n");
    for filing in refused {
        text.push_str(&format!(
            "  filing {}: {}\n",
            filing.id.chars().take(8).collect::<String>(),
            strip_control(&filing.reason, &[])
        ));
    }
    text.push_str("Fix what each refusal names, then file again with:\n");
    text.push_str(
        &refused
            .iter()
            .map(|filing| filing.command.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
    );
    text
}

pub(super) fn refusal_section(refused: &[RecordedRefusal]) -> String {
    refused
        .iter()
        .map(|filing| {
            format!(
                "the daemon refused filing {}: {}. Fix it and file again with:\n  {}\n",
                filing.id.chars().take(8).collect::<String>(),
                strip_control(&filing.reason, &[]),
                filing.command
            )
        })
        .collect()
}

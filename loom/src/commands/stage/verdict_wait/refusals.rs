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
            .map(|filing| match filing.command.as_str() {
                "" => UNPRINTED_COMMAND,
                command => command,
            })
            .collect::<Vec<_>>()
            .join("\n"),
    );
    text
}

/// Stands for a command the filing did not keep whole.
const UNPRINTED_COMMAND: &str =
    "(run the same dispute command again: it is too long to repeat here)";

pub(super) fn refusal_section(refused: &[RecordedRefusal]) -> String {
    refused
        .iter()
        .map(|filing| {
            let again = match filing.command.as_str() {
                "" => format!("Fix it and {UNPRINTED_COMMAND}."),
                command => format!("Fix it and file again with:\n  {command}"),
            };
            format!(
                "the daemon refused filing {}: {}. {again}\n",
                filing.id.chars().take(8).collect::<String>(),
                strip_control(&filing.reason, &[]),
            )
        })
        .collect()
}

/// The end of a wait that cannot learn what became of filing `id`.
pub(super) fn ledger_unreadable(stage_id: &str, id: &str, error: &str, secs: u64) -> String {
    format!(
        "refused: the request ledger cannot be read, so loom cannot tell what became of dispute \
         filing {}: {}\nThe filing stays recorded. Fix what the error names, then run `loom \
         stage verdict {stage_id} --wait {secs}` again.",
        id.chars().take(8).collect::<String>(),
        strip_control(error, &[])
    )
}

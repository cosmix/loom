//! The daemon's refusal of a dispute filing, read back from the session's
//! inbox ledger. A relayed filing is applied after the command returns, so the
//! refusal exists nowhere else the session can see.

use std::path::Path;

use crate::fs::inbox::{pending_entries, read_ledger, LedgerOutcome};
use crate::relay::RequestKind;

/// A dispute filing the daemon refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RefusedFiling {
    pub id: String,
    pub reason: String,
}

/// The refusal of the session's newest `file-dispute`, or `None` when that
/// request was applied, is still being applied, or has not been taken yet: a
/// settled-and-newer or in-flight filing means the refusal no longer explains
/// an empty round, and reporting it would make the session file a duplicate.
/// "Newest" is the request whose first ledger row came last; its latest row
/// decides. Any request still pending in the session's inbox also yields
/// `None` (the drain has not taken it, so no ledger row exists). An
/// unreadable ledger or inbox is `None` too; this only adds detail.
pub(super) fn latest_refused(work_dir: &Path, session_id: &str) -> Option<RefusedFiling> {
    if !pending_entries(work_dir, session_id)
        .ok()?
        .entries
        .is_empty()
    {
        return None;
    }
    let records = read_ledger(work_dir, session_id).ok()?;
    let mut filings = records
        .iter()
        .filter(|record| record.kind == RequestKind::FileDispute);
    let newest_id = filings
        .clone()
        .fold(Vec::<&str>::new(), |mut order, record| {
            if !order.contains(&record.id.as_str()) {
                order.push(&record.id);
            }
            order
        })
        .pop()?;
    let latest = filings.rfind(|record| record.id == newest_id)?;
    if latest.outcome != Some(LedgerOutcome::Refused) {
        return None;
    }
    Some(RefusedFiling {
        id: latest.id.clone(),
        reason: latest.reason.clone().unwrap_or_default(),
    })
}

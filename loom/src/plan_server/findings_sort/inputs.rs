//! What the queue reads, afresh each time: the `plan.findings_sort` setting and the ids in a
//! feature's findings ledger.
//!
//! The ids come from the ledger file, never the server's project snapshot: a sort has just
//! written the ledger when the queue counts what is left, and the watcher has not seen it yet.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use super::SortSetting;
use crate::plan_server::context::PlanContext;
use crate::plan_server::lifecycle::{line, safe};
use crate::plan_server::wire::trace::{FindingKindView, FindingView};
use crate::planning::discover::read_doc;
use crate::planning::findings::{ledger_path, parse};
use crate::user_config::{self, keys, ConfigValue};

const KEY: &str = "plan.findings_sort";

/// The project's setting, then the user's. One that cannot be read is `Unreadable`, which sorts
/// nothing, so no session starts that the person may have turned off; it is logged once until it
/// reads again.
pub(super) fn setting(root: &Path) -> SortSetting {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    let value = keys::spec(KEY).and_then(|spec| user_config::load_strict(root, spec));
    let reason = match value {
        Ok(ConfigValue::Text(mode)) => {
            REPORTED.store(false, Ordering::Relaxed);
            return match mode.as_str() {
                "manual" => SortSetting::Manual,
                "off" => SortSetting::Off,
                _ => SortSetting::Auto,
            };
        }
        Ok(_) => "expected a text value".to_owned(),
        Err(error) => safe(&format!("{error:#}")),
    };
    if !REPORTED.swap(true, Ordering::Relaxed) {
        line(&format!(
            "findings sort: off, could not read {KEY}: {reason}"
        ));
    }
    SortSetting::Unreadable
}

/// The open, unpinned findings the sort has not read in their current text, in ledger order.
pub(super) fn unsorted(ctx: &PlanContext, feature: &str) -> Vec<String> {
    open_ids(ctx, feature, |finding| !finding.sorted)
}

/// Every open, unpinned finding, in ledger order.
pub(super) fn recheck(ctx: &PlanContext, feature: &str) -> Vec<String> {
    open_ids(ctx, feature, |_| true)
}

/// Judged through [`FindingView`], so the count matches the one a trace shows.
fn open_ids(ctx: &PlanContext, feature: &str, keep: impl Fn(&FindingView) -> bool) -> Vec<String> {
    let Some(text) = ledger_text(ctx, feature) else {
        return Vec::new();
    };
    parse(&text)
        .findings
        .iter()
        .map(FindingView::from)
        .filter(|finding| finding.status.kind == FindingKindView::Open)
        .filter(|finding| !finding.pinned && keep(finding))
        .map(|finding| finding.id)
        .collect()
}

/// The feature's ledger, or `None` when it has none or it cannot be read (which is logged).
fn ledger_text(ctx: &PlanContext, feature: &str) -> Option<String> {
    let read = ctx.docs_root().and_then(|docs_root| {
        let rel = ledger_path(feature, &docs_root);
        if !ctx.root().join(&rel).exists() {
            return Ok(None);
        }
        read_doc(ctx.root(), &rel).map(Some)
    });
    read.unwrap_or_else(|error| {
        line(&format!(
            "findings sort: cannot read the ledger of {}: {}",
            safe(feature),
            safe(&format!("{error:#}"))
        ));
        None
    })
}

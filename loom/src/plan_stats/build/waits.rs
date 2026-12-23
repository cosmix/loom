//! Reading the run's wait, shift and unreported-children figures at plan finish.

use std::path::Path;

use crate::fs::work_dir::load_config;
use crate::plan_stats::record::{ProviderWaitStats, WaitStats, WaitSum};
use crate::units::waits::{ProviderWaits, WaitTotal};

/// The run's wait and shift totals from `units/waits.json`, always present (zeros when
/// nothing waited). An unreadable file is logged and left out: the record is still worth
/// publishing.
pub(super) fn wait_stats(work_dir: &Path) -> Option<WaitStats> {
    let plan_id = match load_config(work_dir) {
        Ok(config) => config
            .and_then(|c| c.plan_id().map(str::to_owned))
            .unwrap_or_default(),
        Err(error) => {
            tracing::warn!(
                error = %format!("{error:#}"),
                "plan statistics leave out the run's wait totals"
            );
            return None;
        }
    };
    let waits = match crate::units::waits::load(work_dir, &plan_id) {
        Ok(waits) => waits,
        Err(error) => {
            tracing::warn!(
                error = %format!("{error:#}"),
                "plan statistics leave out the run's wait totals"
            );
            return None;
        }
    };
    Some(WaitStats {
        stages: wait_sum(&waits.stages),
        claude: provider_waits(&waits.claude),
        codex: provider_waits(&waits.codex),
        agy: provider_waits(&waits.agy),
    })
}

/// Encode `count` as `None` when zero and `Some(count)` otherwise, so the record
/// never carries a silent zero for unreported native children.
pub(in crate::plan_stats) fn unreported_field(count: u64) -> Option<u64> {
    (count > 0).then_some(count)
}

/// Native units of the run whose children reported no token figures.
pub(super) fn children_unreported(work_dir: &Path) -> Option<u64> {
    unreported_field(crate::tokens::children::unreported_units(work_dir))
}

fn wait_sum(total: &WaitTotal) -> WaitSum {
    WaitSum {
        secs: total.secs,
        count: total.count,
    }
}

fn provider_waits(provider: &ProviderWaits) -> ProviderWaitStats {
    ProviderWaitStats {
        behind_limit: wait_sum(&provider.behind_limit),
        behind_ceiling: wait_sum(&provider.behind_ceiling),
        shifted_leading: provider.shifted_leading,
        shifted_no_room: provider.shifted_no_room,
        shifted_unavailable: provider.shifted_unavailable,
    }
}

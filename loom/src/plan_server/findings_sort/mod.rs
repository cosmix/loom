//! The findings sort: a queue that runs one background sort session at a time over the
//! unsorted entries of a feature's findings ledger.

mod inputs;
mod install;
mod queue;
pub(in crate::plan_server) mod route;
mod spawner;

pub use crate::planning::guidance::sort::SortMode;
pub(in crate::plan_server) use install::install;
pub use queue::{Requested, SortFinish, SortQueue, SortSetting, SortSpawner, Trigger};
// Only the tests name these; callers turn a state straight into its wire view.
#[cfg(test)]
pub use queue::{SortPhase, SortState};

use crate::plan_server::context::PlanContext;

#[cfg(test)]
mod install_tests;
#[cfg(test)]
mod queue_contract_tests;
#[cfg(test)]
mod queue_tests;

/// Ask the server's queue for a sort of `feature`; every trigger comes through here. A
/// read-only server sorts nothing, since a sort writes the ledger.
pub(in crate::plan_server) fn request_sort(
    ctx: &PlanContext,
    feature: &str,
    trigger: Trigger,
) -> Requested {
    if ctx.read_only().is_read_only() {
        return Requested::Ignored;
    }
    match ctx.services().sort_queue() {
        Some(queue) => queue.request(feature, trigger),
        None => Requested::Ignored,
    }
}

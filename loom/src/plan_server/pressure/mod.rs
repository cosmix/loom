//! Pressure review execution and configuration.

mod agy;
mod baseline;
pub mod codex;
pub mod config_guard;
pub mod driver;
pub mod install;
pub mod options;
pub mod recover;
pub mod routes;
pub mod teammates;
#[cfg(test)]
mod tests;
pub mod view;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::plan_server::context::PlanContext;
use crate::plan_server::routes::RouteSpec;

pub fn routes() -> Vec<RouteSpec> {
    routes::all()
}

/// A pressure run is live on this planner: from the claim of its slot until it ends or fails.
/// Always false on a hosted planner, where pressure runs are not installed.
pub(crate) fn run_active(ctx: &PlanContext) -> bool {
    ctx.services().pressure_running().0.load(Ordering::SeqCst)
}

pub fn install(ctx: &Arc<PlanContext>) {
    install::run(ctx)
}

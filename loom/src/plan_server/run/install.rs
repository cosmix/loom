//! Register dashboard shutdown before starting the strip's polling thread.

use std::sync::Arc;

use crate::plan_server::context::PlanContext;

pub fn run(ctx: &Arc<PlanContext>) {
    super::dashboard::install_dashboard(ctx);
    super::strip::spawn_strip(Arc::clone(ctx));
}

//! Planning guidance installed into the chat bridge and exposed as session briefs.

mod brief_route;
mod provider;

#[cfg(test)]
pub(crate) use brief_route::SessionBriefView;
pub(crate) use provider::{hosted_findings_bytes, PlanGuidance};

use std::sync::Arc;

use super::context::PlanContext;
use super::routes::RouteSpec;
use crate::fs::work_dir::PlanConfig;
use crate::planning::guidance::GuidanceModels;
use crate::user_config::UserConfig;

/// Read-only session guidance routes.
pub fn routes() -> Vec<RouteSpec> {
    vec![brief_route::route()]
}

/// Build the guidance provider shared by chat and the session brief route.
pub(crate) fn provider(ctx: &PlanContext) -> Arc<PlanGuidance> {
    let models = GuidanceModels::load(ctx.root()).unwrap_or_else(|error| {
        tracing::warn!("cannot load planning guidance models; using defaults: {error}");
        GuidanceModels::resolve(&PlanConfig::default(), &UserConfig::default())
    });
    let provider = Arc::new(PlanGuidance::new(models));
    ctx.services().set_guidance(Arc::clone(&provider));
    provider
}

#[cfg(test)]
mod findings_start_contract_tests;
#[cfg(test)]
mod tests;

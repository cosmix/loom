//! The planning trace routes: the per-feature trace, settling a document, triaging a finding
//! and finding the commit that holds a document's Settled line.
//!
//! Solo settles use the file save path. Hosted settles make an attributed live edit and store
//! the review snapshot under its settle version. Both queue their branch commit.

pub mod changed;
mod findings_import;
mod group_route;
mod move_route;
mod settle_all;
mod settle_commit;
mod settle_head;
mod settle_hosted;
mod settle_job;
pub(super) mod settle_queue;
mod settle_route;
mod status_many_route;
mod status_route;
mod version_route;
mod view_route;

#[cfg(test)]
mod commit_route_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod findings_guard_tests;
#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod import_contract_tests;
#[cfg(test)]
mod move_contract_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod settle_all_contract_tests;
#[cfg(test)]
mod settle_all_tests;
#[cfg(test)]
mod settle_commit_tests;
#[cfg(test)]
mod settle_head_tests;
#[cfg(test)]
mod settle_hosted_tests;
#[cfg(test)]
mod settle_job_tests;
#[cfg(test)]
mod settle_queue_tests;
#[cfg(test)]
mod status_hosted_tests;
#[cfg(test)]
mod status_many_contract_tests;
#[cfg(test)]
mod status_tests;

use std::sync::Arc;

pub(in crate::plan_server) use status_route::check_feature;

use super::context::PlanContext;
use super::findings_sort::route::sort_now_route;
use super::hosted::access::TargetFrom::{DocQuery, PathTail, Query};
use super::hosted::access::{Action, RouteAccess};
use super::routes::{BodyKind, Method, Role, RouteSpec};

/// Install the settle commit worker's queue and the import of past runs' findings.
pub fn install(ctx: &Arc<PlanContext>) {
    settle_queue::install(ctx);
    findings_import::install(ctx);
}

/// `GET /api/trace/<feature>`, `POST /api/settle`, `POST /api/settle-all`, the findings routes
/// and `GET /api/settled-version`.
pub fn routes() -> Vec<RouteSpec> {
    let feature_access = |action, from| RouteAccess::Feature { action, from };
    let mut routes = vec![
        RouteSpec {
            method: Method::Get,
            path: view_route::PREFIX,
            body: BodyKind::None,
            role: Role::Viewer,
            access: feature_access(Action::ReadDocuments, PathTail(view_route::PREFIX)),
            handler: view_route::trace_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/settle",
            body: BodyKind::None,
            role: Role::HolderOrTake,
            access: feature_access(Action::MarkSettled, DocQuery("path")),
            handler: settle_route::settle_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/settle-all",
            body: BodyKind::None,
            role: Role::HolderOrTake,
            access: feature_access(Action::MarkSettled, Query("feature")),
            handler: settle_all::settle_all_route,
        },
        RouteSpec {
            method: Method::Get,
            path: "/api/settled-version",
            body: BodyKind::None,
            role: Role::Viewer,
            access: feature_access(Action::ReadHistory, DocQuery("path")),
            handler: version_route::version_route,
        },
    ];
    routes.extend(findings_routes());
    routes
}

/// `POST /api/findings/status`, `/status-many`, `/move`, `/group` and `/sort`. A sort takes no
/// authoring, so its route is open to a viewer browser and its handler checks who may triage.
fn findings_routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Post,
            path: "/api/findings/status",
            body: BodyKind::Json,
            role: Role::HolderOrTake,
            access: RouteAccess::Handler,
            handler: status_route::status_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/findings/status-many",
            body: BodyKind::Json,
            role: Role::HolderOrTake,
            access: RouteAccess::Handler,
            handler: status_many_route::status_many_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/findings/move",
            body: BodyKind::Json,
            role: Role::HolderOrTake,
            access: RouteAccess::Handler,
            handler: move_route::move_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/findings/group",
            body: BodyKind::Json,
            role: Role::HolderOrTake,
            access: RouteAccess::Handler,
            handler: group_route::group_route,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/findings/sort",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: sort_now_route,
        },
    ]
}

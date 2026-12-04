//! Feature roles and planner levels of a hosted planner, and the hooks run when one changes.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

use super::access::{denied_response, Action, FeatureRole, Target};
use super::identity::{Person, PersonId};
use super::oplog::{self, OpEvent};
use super::push;
use crate::plan_server::chat;
use crate::plan_server::context::PlanContext;
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::records::people;
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::RouteSpec;
use crate::plan_server::wire::hosted::MembershipChangedView;
use crate::plan_server::wire::message::PlanMessage;

pub mod creation;
mod level_routes;
pub mod level_store;
pub mod levels;
mod routes;
pub mod store;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod level_tests;
#[cfg(test)]
mod tests;

pub fn routes() -> Vec<RouteSpec> {
    let mut routes = level_routes::routes();
    routes.extend(routes::routes());
    routes
}

pub fn install(ctx: &PlanContext) {
    creation::install(ctx);
    let Some(hosted) = ctx.hosted().filter(|h| h.config.provider.is_some()) else {
        return;
    };
    for warning in levels::superowner_warnings(&hosted.config) {
        oplog::emit(&warning);
    }
    people::on_new_person(
        ctx,
        Box::new(|ctx, person| {
            if let Some(hosted) = ctx.hosted() {
                claim_for_person(ctx, hosted, &person.id);
            }
        }),
    );
    match prepare_first_raise(hosted) {
        Ok(Some(warning)) => oplog::emit(&warning),
        Ok(None) => {}
        Err(error) => tracing::warn!("prepare the first sign-in raise: {error:#}"),
    }
}

/// Catch profiles written before the new-person hook was registered.
pub fn after_install(ctx: &PlanContext) {
    let Some(hosted) = ctx.hosted().filter(|h| h.config.provider.is_some()) else {
        return;
    };
    match hosted.records.read(store::people_to_check_for_claims) {
        Ok(ids) => {
            for id in ids {
                claim_for_person(ctx, hosted, &id);
            }
        }
        Err(error) => tracing::warn!("list people for pending grant claims: {error:#}"),
    }
}

fn claim_for_person(ctx: &PlanContext, hosted: &Hosted, id: &PersonId) {
    let email_identifies = hosted.config.email_identifies();
    match hosted
        .records
        .write(|tx| store::claim_pending_grants(tx, id, email_identifies))
    {
        Ok(grants) if !grants.is_empty() => {
            let features = ctx.project().tree.feature_names();
            for (feature, (role, kind)) in grants {
                if !features.contains(&feature) {
                    continue;
                }
                publish_change(
                    ctx,
                    &MembershipChange {
                        feature,
                        subject: RoleSubject::Person(id.clone()),
                        kind,
                        role,
                        actor: None,
                    },
                );
            }
        }
        Ok(_) => {}
        Err(error) => tracing::warn!("claim pending grants: {error:#}"),
    }
}

fn prepare_first_raise(hosted: &Hosted) -> anyhow::Result<Option<OpEvent>> {
    if levels::matchable_superowners(&hosted.config)
        .next()
        .is_some()
    {
        hosted.records.write(level_store::close_first_raise)?;
        return Ok(None);
    }
    let open = hosted.records.read(level_store::first_raise_available)?;
    Ok(open.then(|| OpEvent::Warning {
        message: "no superowner yet: the next person to sign in becomes superowner; set plan.superowners to choose".into(),
    }))
}

fn signed_in<'a>(req: &'a ApiRequest<'_>) -> Result<(&'a Hosted, &'a Person), ApiResponse> {
    let hosted = req
        .ctx
        .hosted()
        .ok_or_else(|| ApiResponse::error(404, "not_found", "no such API route"))?;
    if hosted.config.provider.is_none() {
        return Err(ApiResponse::error(
            409,
            "open_planner",
            "Everyone owns every feature on an open planner.",
        ));
    }
    let person = req
        .person
        .as_deref()
        .ok_or_else(|| ApiResponse::error(401, "not_signed_in", "You are not signed in."))?;
    req.ctx
        .access()
        .require(person, &Target::ProjectWide, Action::SeeRoles, false)
        .map_err(|why| denied_response(&why))?;
    Ok((hosted, person))
}

/// Who a feature grant is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleSubject {
    Person(PersonId),
    Group(String),
}

/// `Granted`: a subject that held no grant on the feature gets one. `RoleChanged`: an existing
/// grant is raised or lowered, lowering to viewer included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipChangeKind {
    Granted,
    RoleChanged,
}

/// One committed change to a feature's grants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MembershipChange {
    pub feature: String,
    pub subject: RoleSubject,
    pub kind: MembershipChangeKind,
    /// The grant now (`Viewer` when lowered).
    pub role: FeatureRole,
    /// `None` for a pending grant claimed at sign-in.
    pub actor: Option<PersonId>,
}

/// What `/api/features` says about one feature to one person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeatureFlags {
    pub role: FeatureRole,
}

pub fn feature_flags(ctx: &PlanContext, person: &Person, feature: &str) -> FeatureFlags {
    FeatureFlags {
        role: ctx
            .access()
            .role_of(person, feature)
            .unwrap_or(FeatureRole::Viewer),
    }
}

fn publish_members(ctx: &PlanContext, feature: &str) {
    push::to_members(
        ctx,
        feature,
        &PlanMessage::MembersChanged {
            feature: feature.into(),
        },
    );
}

/// Publish a committed change to a person or group grant.
fn publish_change(ctx: &PlanContext, change: &MembershipChange) {
    if let RoleSubject::Person(subject) = &change.subject {
        if let Some(role) = ctx.access().role_of_id(subject, &change.feature) {
            push::to_person(
                ctx,
                subject,
                &PlanMessage::MembershipChanged(MembershipChangedView {
                    feature: change.feature.clone(),
                    role,
                }),
            );
        }
    }
    publish_members(ctx, &change.feature);
    notify_change(ctx, change);
}

type Hook<T> = dyn Fn(&PlanContext, &T) + Send + Sync;
type HookList<T> = Mutex<Vec<Arc<Hook<T>>>>;

/// Role and level hooks of one context, kept in a `Services` slot.
#[derive(Default)]
pub(crate) struct MembershipHooks {
    change: HookList<MembershipChange>,
    level: HookList<levels::LevelChange>,
}

/// Run `hook` after every committed grant change.
pub fn on_change(ctx: &PlanContext, hook: Box<Hook<MembershipChange>>) {
    register(&ctx.services().membership_hooks().change, hook);
}

fn register<T>(list: &HookList<T>, hook: Box<Hook<T>>) {
    list.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(Arc::from(hook));
}

// The list is copied out so a hook may register another without deadlocking.
fn run<T>(list: &HookList<T>, ctx: &PlanContext, value: &T, label: &str) {
    let hooks = list.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for hook in hooks {
        if catch_unwind(AssertUnwindSafe(|| hook(ctx, value))).is_err() {
            oplog::emit(&OpEvent::Warning {
                message: format!("{label} hook panicked"),
            });
        }
    }
}

/// Call after the transaction that made `change` has committed.
pub(crate) fn notify_change(ctx: &PlanContext, change: &MembershipChange) {
    chat::refresh_write_grant(ctx);
    let hooks = ctx.services().membership_hooks();
    run(&hooks.change, ctx, change, "membership");
}

/// Call after the transaction that made `change` has committed.
pub(crate) fn notify_level(ctx: &PlanContext, change: &levels::LevelChange) {
    chat::refresh_write_grant(ctx);
    let hooks = ctx.services().membership_hooks();
    run(&hooks.level, ctx, change, "level");
}

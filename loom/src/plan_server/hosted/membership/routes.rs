//! List feature grants, suggest people, and change a grant.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{Connection, Transaction};
use serde::Deserialize;
use serde_json::json;

use super::levels::{self, PlannerLevel};
use super::store::{self, GrantSubject};
use super::{MembershipChange, MembershipChangeKind, RoleSubject};
use crate::plan_server::hosted::access::{
    denied_response, permits, AccessDenied, Action, FeatureRole, RouteAccess, Target,
};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::records::{people, Records};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::hosted::{
    GroupGrantView, PendingGrantView, PeopleView, PersonView, RoleGrantView, RoleLogView,
    RoleOwnerView, RoleSubjectKind, RolesView,
};
use crate::planning::kinds::is_feature_name;

pub(super) fn routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Get,
            path: "/api/roles",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: list,
        },
        RouteSpec {
            method: Method::Get,
            path: "/api/people",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: suggest,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/roles/set",
            body: BodyKind::Json,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: set,
        },
    ]
}

fn list(req: &ApiRequest<'_>) -> ApiResponse {
    let (hosted, actor) = match super::signed_in(req) {
        Ok(identity) => identity,
        Err(response) => return response,
    };
    let Some(feature) = req
        .query
        .get("feature")
        .filter(|name| is_feature_name(name))
    else {
        return denied_response(&AccessDenied::NotFound);
    };
    let target = Target::Feature(feature.into());
    let access = req.ctx.access();
    if let Err(denial) = access.require(actor, &target, Action::SeeRoles, false) {
        return denied_response(&denial);
    }
    let may_manage = access
        .require(actor, &target, Action::GrantRoles, false)
        .is_ok();
    match roles_view(&hosted.records, feature, may_manage) {
        Ok(view) => ApiResponse::json(200, &view),
        Err(error) => {
            tracing::warn!("list feature roles: {error:#}");
            ApiResponse::error(500, "internal", "The feature roles could not be read.")
        }
    }
}

/// Everyone who has opened the planner, by name or email prefix. Mentioning someone is a viewer
/// action: no role, provider or project-wide grant is needed, only the identity the request was
/// admitted under. A solo planner has no one on record and answers an empty list; an open planner
/// lists only the visitors who chose a nickname. The client adds whoever is present.
fn suggest(req: &ApiRequest<'_>) -> ApiResponse {
    let Some(hosted) = req.ctx.hosted() else {
        return ApiResponse::json(200, &PeopleView { people: Vec::new() });
    };
    if hosted.config.provider.is_some() && req.person.is_none() {
        return ApiResponse::error(401, "not_signed_in", "You are not signed in.");
    }
    let query = req.query.get("q").unwrap_or_default();
    match people::suggest(&hosted.records, query, 10) {
        Ok(matches) => ApiResponse::json(
            200,
            &PeopleView {
                people: matches.iter().map(PersonView::from).collect(),
            },
        ),
        Err(error) => {
            tracing::warn!("suggest people: {error:#}");
            ApiResponse::error(500, "internal", "The people could not be read.")
        }
    }
}

pub(super) fn roles_view(records: &Records, feature: &str, may_manage: bool) -> Result<RolesView> {
    let rows = records.read(|conn| store::grants(conn, feature))?;
    let people = role_people(records, &rows)?;
    let (owners, grants) = people_grants(rows.people, &people);
    Ok(RolesView {
        owners,
        grants,
        groups: rows
            .groups
            .into_iter()
            .map(|(group, role)| GroupGrantView { group, role })
            .collect(),
        pending: rows
            .pending
            .into_iter()
            .map(|(invitee, role)| PendingGrantView { invitee, role })
            .collect(),
        log: rows
            .log
            .into_iter()
            .map(|row| log_view(row, &people))
            .collect(),
        may_manage,
        groups_known: rows.groups_known,
    })
}

fn people_grants(
    rows: Vec<(String, FeatureRole)>,
    people: &HashMap<String, PersonView>,
) -> (Vec<RoleOwnerView>, Vec<RoleGrantView>) {
    let mut grants: Vec<_> = rows
        .into_iter()
        .map(|(id, role)| RoleGrantView {
            person: people.get(&id).cloned().unwrap_or_else(|| PersonView {
                display_name: id.clone(),
                id,
                email: None,
                avatar: None,
            }),
            role,
        })
        .collect();
    grants.sort_by_cached_key(|row| {
        (
            Reverse(row.role),
            row.person.display_name.to_lowercase(),
            row.person.id.clone(),
        )
    });
    let (owners, grants): (Vec<_>, Vec<_>) = grants
        .into_iter()
        .partition(|row| row.role == FeatureRole::Owner);
    let owners = owners
        .into_iter()
        .map(|row| RoleOwnerView { person: row.person })
        .collect();
    (owners, grants)
}

fn log_view(row: store::LogEntry, people: &HashMap<String, PersonView>) -> RoleLogView {
    RoleLogView {
        actor: people.get(&row.actor).cloned(),
        subject_kind: row.subject_kind,
        subject_person: if row.subject_kind == RoleSubjectKind::Person {
            people.get(&row.subject).cloned()
        } else {
            None
        },
        subject: row.subject,
        kind: row.kind,
        role: row.role,
        at: row.at,
    }
}

fn role_people(records: &Records, rows: &store::Grants) -> Result<HashMap<String, PersonView>> {
    let mut ids: BTreeSet<&str> = rows.people.iter().map(|(id, _)| id.as_str()).collect();
    for row in &rows.log {
        ids.insert(&row.actor);
        if row.subject_kind == RoleSubjectKind::Person {
            ids.insert(&row.subject);
        }
    }
    let ids: Vec<_> = ids.into_iter().map(|id| PersonId(id.into())).collect();
    Ok(people::get_many(records, &ids)?
        .iter()
        .map(|person| (person.id.0.clone(), PersonView::from(person)))
        .collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetRole {
    feature: String,
    who: Option<String>,
    group: Option<String>,
    role: FeatureRole,
}

pub(super) enum Change {
    Unchanged,
    Pending,
    Grant(MembershipChange),
}

fn set(req: &ApiRequest<'_>) -> ApiResponse {
    let (hosted, actor) = match super::signed_in(req) {
        Ok(identity) => identity,
        Err(response) => return response,
    };
    let change: SetRole = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    if !is_feature_name(&change.feature) {
        return denied_response(&AccessDenied::NotFound);
    }
    let target = Target::Feature(change.feature.clone());
    if let Err(denial) = req
        .ctx
        .access()
        .require(actor, &target, Action::SeeRoles, false)
    {
        return denied_response(&denial);
    }
    match hosted
        .records
        .write(|tx| change_grant(tx, &hosted.config, actor, &change))
    {
        Ok(Ok(outcome)) => {
            match outcome {
                Change::Grant(committed) => super::publish_change(req.ctx, &committed),
                Change::Pending => super::publish_members(req.ctx, &change.feature),
                Change::Unchanged => {}
            }
            ApiResponse::json(200, &json!({ "ok": true }))
        }
        Ok(Err(response)) => response,
        Err(error) => {
            tracing::warn!("change feature grant: {error:#}");
            ApiResponse::error(500, "internal", "The feature role could not be saved.")
        }
    }
}

pub(super) fn change_grant(
    tx: &Transaction<'_>,
    config: &HostedConfig,
    actor: &Person,
    change: &SetRole,
) -> Result<Result<Change, ApiResponse>> {
    let subject = match resolve_subject(tx, config, change)? {
        Ok(subject) => subject,
        Err(response) => return Ok(Err(response)),
    };
    let current = subject.role(tx, &change.feature)?;
    let own = matches!(&subject, GrantSubject::Person(id) if *id == actor.id);
    if matches!(subject, GrantSubject::Person(_))
        && !own
        && current == FeatureRole::Owner
        && change.role < current
    {
        return Ok(Err(ApiResponse::error(
            403,
            "owner_protected",
            "Nobody can lower another owner.",
        )));
    }
    if !(own && change.role < current) && !may_manage_grants(tx, config, actor, &change.feature)? {
        return Ok(Err(denied_response(&AccessDenied::RoleTooLow {
            needed: FeatureRole::Owner,
        })));
    }
    if current == change.role {
        return Ok(Ok(Change::Unchanged));
    }
    let kind = if current == FeatureRole::Viewer {
        MembershipChangeKind::Granted
    } else {
        MembershipChangeKind::RoleChanged
    };
    store::write_grant(tx, &change.feature, &subject, change.role, kind, &actor.id)?;
    let subject = match subject {
        GrantSubject::Person(id) => RoleSubject::Person(id),
        GrantSubject::Group(group) => RoleSubject::Group(group),
        GrantSubject::Pending(_) => return Ok(Ok(Change::Pending)),
    };
    Ok(Ok(Change::Grant(MembershipChange {
        feature: change.feature.clone(),
        subject,
        kind,
        role: change.role,
        actor: Some(actor.id.clone()),
    })))
}

fn may_manage_grants(
    conn: &Connection,
    config: &HostedConfig,
    actor: &Person,
    feature: &str,
) -> Result<bool> {
    if levels::effective_level(conn, config, &actor.id, actor.email.as_deref())?
        == Some(PlannerLevel::Superowner)
    {
        return Ok(true);
    }
    // Groups cannot confer the owner role required by GrantRoles.
    let role = GrantSubject::Person(actor.id.clone()).role(conn, feature)?;
    Ok(permits(role, Action::GrantRoles, false))
}

fn resolve_subject(
    conn: &Connection,
    config: &HostedConfig,
    change: &SetRole,
) -> Result<Result<GrantSubject, ApiResponse>> {
    let bad_subject = || ApiResponse::error(400, "bad_subject", "Choose one person or one group.");
    let who = change.who.as_deref().map(str::trim);
    let group = change.group.as_deref().map(str::trim);
    let subject = match (who, group) {
        (Some(who), None) if !who.is_empty() => {
            let matches = store::matching_people(conn, who, config.email_identifies())?;
            match matches.as_slice() {
                [id] => GrantSubject::Person(id.clone()),
                // Stable ids are exact. Normalize pending emails for later claiming.
                [] => GrantSubject::Pending(if config.email_identifies() && who.contains('@') {
                    who.to_lowercase()
                } else {
                    who.into()
                }),
                _ => {
                    return Ok(Err(ApiResponse::error(
                        400,
                        "bad_subject",
                        "More than one person has that email. Use their stable identifier.",
                    )))
                }
            }
        }
        (None, Some(group)) if !group.is_empty() => {
            if change.role == FeatureRole::Owner {
                return Ok(Err(ApiResponse::error(
                    400,
                    "bad_role",
                    "A group cannot be made owner.",
                )));
            }
            GrantSubject::Group(group.into())
        }
        _ => return Ok(Err(bad_subject())),
    };
    Ok(Ok(subject))
}

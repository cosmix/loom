//! Planner level listing and changes.

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{Connection, Transaction};
use serde::Deserialize;
use serde_json::json;

use super::level_store;
use super::levels::{self, LevelChange, PlannerLevel};
use crate::plan_server::hosted::access::RouteAccess;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::request::{ApiRequest, ApiResponse};
use crate::plan_server::routes::{BodyKind, Method, Role, RouteSpec};
use crate::plan_server::wire::hosted::{LevelLogView, LevelsView, PersonLevelView, PersonView};

pub(super) fn routes() -> Vec<RouteSpec> {
    vec![
        RouteSpec {
            method: Method::Get,
            path: "/api/levels",
            body: BodyKind::None,
            role: Role::Viewer,
            access: RouteAccess::Handler,
            handler: list,
        },
        RouteSpec {
            method: Method::Post,
            path: "/api/levels/set",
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
    levels::level_of(req.ctx, actor);
    match hosted
        .records
        .read(|conn| levels_view(conn, &hosted.config, actor))
    {
        Ok(view) => ApiResponse::json(200, &view),
        Err(error) => {
            tracing::warn!("list planner levels: {error:#}");
            ApiResponse::error(500, "internal", "The planner levels could not be read.")
        }
    }
}

fn levels_view(conn: &Connection, config: &HostedConfig, viewer: &Person) -> Result<LevelsView> {
    let mut people = level_store::people_levels(conn)?;
    let log = log_view(conn, &people)?;
    let mut unseen: BTreeSet<_> = levels::matchable_superowners(config).collect();
    for row in &mut people {
        let person = &row.person;
        for entry in levels::matchable_superowners(config) {
            if levels::matches_entry(config, entry, &person.id, person.email.as_deref()) {
                row.configured = true;
                row.level = Some(PlannerLevel::Superowner);
                unseen.remove(entry);
            }
        }
    }
    people.extend(unseen.into_iter().map(|entry| PersonLevelView {
        person: PersonView {
            id: entry.clone(),
            display_name: entry.clone(),
            email: None,
            avatar: None,
        },
        level: Some(PlannerLevel::Superowner),
        configured: true,
    }));
    people.sort_by_cached_key(|row| {
        (
            Reverse(row.level),
            row.person.display_name.to_lowercase(),
            row.person.id.clone(),
        )
    });
    let level = levels::effective_level(conn, config, &viewer.id, viewer.email.as_deref())?;
    Ok(LevelsView {
        people,
        log,
        may_manage: level == Some(PlannerLevel::Superowner),
    })
}

fn log_view(conn: &Connection, levels: &[PersonLevelView]) -> Result<Vec<LevelLogView>> {
    let people: HashMap<_, _> = levels
        .iter()
        .map(|row| (row.person.id.as_str(), &row.person))
        .collect();
    let person = |id: &str| people.get(id).map(|view| (*view).clone());
    Ok(level_store::recent_log(conn)?
        .into_iter()
        .map(|row| LevelLogView {
            actor: row.actor.as_deref().and_then(person),
            subject_person: person(&row.subject),
            subject: row.subject,
            level: row.level,
            at: row.at,
        })
        .collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetLevel {
    person: String,
    level: RequestedLevel,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum RequestedLevel {
    Superowner,
    Owner,
    None,
}

fn set(req: &ApiRequest<'_>) -> ApiResponse {
    let (hosted, actor) = match super::signed_in(req) {
        Ok(identity) => identity,
        Err(response) => return response,
    };
    let change: SetLevel = match req.json() {
        Ok(body) => body,
        Err(response) => return response,
    };
    let person = PersonId(change.person.trim().to_owned());
    if person.0.is_empty() {
        return ApiResponse::error(400, "bad_subject", "Choose a person.");
    }
    let level = match change.level {
        RequestedLevel::Superowner => Some(PlannerLevel::Superowner),
        RequestedLevel::Owner => Some(PlannerLevel::Owner),
        RequestedLevel::None => None,
    };
    levels::level_of(req.ctx, actor);
    let result = hosted
        .records
        .write(|tx| change_level(tx, &hosted.config, actor, &person, level));
    match result {
        Ok(Ok(changed)) => {
            if changed {
                levels::publish_change(
                    req.ctx,
                    LevelChange {
                        person,
                        level,
                        actor: Some(actor.id.clone()),
                    },
                );
            }
            ApiResponse::json(200, &json!({ "ok": true }))
        }
        Ok(Err(response)) => response,
        Err(error) => {
            tracing::warn!("change a planner level: {error:#}");
            ApiResponse::error(500, "internal", "The planner level could not be saved.")
        }
    }
}

fn change_level(
    tx: &Transaction<'_>,
    config: &HostedConfig,
    actor: &Person,
    subject: &PersonId,
    level: Option<PlannerLevel>,
) -> Result<Result<bool, ApiResponse>> {
    let superowner = Some(PlannerLevel::Superowner);
    let actor_level = levels::effective_level(tx, config, &actor.id, actor.email.as_deref())?;
    if actor_level != superowner {
        return Ok(Err(ApiResponse::error(
            403,
            "forbidden_level",
            "Only a superowner can change levels.",
        )));
    }
    let Some(subject_email) = level_store::person_email(tx, subject)? else {
        return Ok(Err(ApiResponse::error(
            404,
            "unknown_person",
            "Nobody by that name has signed in.",
        )));
    };
    let self_change = actor.id == *subject;
    let current = if self_change {
        actor_level
    } else {
        levels::effective_level(tx, config, subject, subject_email.as_deref())?
    };
    if current == superowner && level != superowner {
        if let Some(refusal) = step_down_refusal(tx, config, actor, self_change)? {
            return Ok(Err(refusal));
        }
    }
    if current == level {
        return Ok(Ok(false));
    }
    level_store::write_level(tx, subject, level, Some(&actor.id))?;
    Ok(Ok(true))
}

fn step_down_refusal(
    conn: &Connection,
    config: &HostedConfig,
    actor: &Person,
    self_change: bool,
) -> Result<Option<ApiResponse>> {
    if !self_change {
        return Ok(Some(ApiResponse::error(
            403,
            "superowner_protected",
            "Nobody can lower another superowner.",
        )));
    }
    if levels::is_configured(config, &actor.id.0, actor.email.as_deref()) {
        return Ok(Some(ApiResponse::error(
            409,
            "configured_superowner",
            "Your operator named you a superowner. Only the operator can change that.",
        )));
    }
    let none_configured = levels::matchable_superowners(config).next().is_none();
    if none_configured && !level_store::has_other_superowner(conn, &actor.id)? {
        return Ok(Some(ApiResponse::error(
            409,
            "last_superowner",
            "Make someone else a superowner first.",
        )));
    }
    Ok(None)
}

//! Planner-wide levels: who creates features and who edits standalone plans.

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::level_store;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::oplog::OpEvent;
use crate::plan_server::hosted::push;
use crate::plan_server::wire::hosted::LevelChangedView;
use crate::plan_server::wire::message::PlanMessage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlannerLevel {
    Owner,
    Superowner,
}

/// One committed change to a person's level. `actor` is `None` for the first sign-in raise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelChange {
    pub person: PersonId,
    pub level: Option<PlannerLevel>,
    pub actor: Option<PersonId>,
}

/// The acting person's level, including the first sign-in raise if it is still available.
pub fn level_of(ctx: &PlanContext, person: &Person) -> Option<PlannerLevel> {
    let hosted = ctx.hosted().filter(|h| h.config.provider.is_some())?;
    let config = &hosted.config;
    let records = &hosted.records;
    if matchable_superowners(config).next().is_none() {
        let raised = records
            .read(level_store::first_raise_available)
            .and_then(|available| {
                if !available {
                    return Ok(false);
                }
                records.write(|tx| {
                    if !level_store::first_raise_available(tx)? {
                        return Ok(false);
                    }
                    let level = Some(PlannerLevel::Superowner);
                    level_store::write_level(tx, &person.id, level, None)?;
                    level_store::close_first_raise(tx)?;
                    Ok::<_, anyhow::Error>(true)
                })
            });
        match raised {
            Ok(true) => {
                let level = Some(PlannerLevel::Superowner);
                publish_change(
                    ctx,
                    LevelChange {
                        person: person.id.clone(),
                        level,
                        actor: None,
                    },
                );
                return level;
            }
            Ok(false) => {}
            Err(error) => tracing::warn!("raise the first signed-in person: {error:#}"),
        }
    }
    read_level(
        records.read(|conn| effective_level(conn, config, &person.id, person.email.as_deref())),
    )
}

/// Another person's level, read only.
pub fn level_of_id(ctx: &PlanContext, id: &PersonId) -> Option<PlannerLevel> {
    let hosted = ctx.hosted().filter(|h| h.config.provider.is_some())?;
    read_level(hosted.records.read(|conn| {
        let email = if hosted.config.email_identifies() && !hosted.config.superowners.is_empty() {
            level_store::person_email(conn, id)?.flatten()
        } else {
            None
        };
        effective_level(conn, &hosted.config, id, email.as_deref())
    }))
}

fn read_level(result: Result<Option<PlannerLevel>>) -> Option<PlannerLevel> {
    match result {
        Ok(level) => level,
        Err(error) => {
            tracing::warn!("read a planner level: {error:#}");
            None
        }
    }
}

/// Whether a `plan.superowners` entry can name anyone under the configured provider: an email
/// entry cannot where email does not identify a person.
pub(super) fn entry_can_match(config: &HostedConfig, entry: &str) -> bool {
    config.email_identifies() || !entry.contains('@')
}

/// The configured superowners that can match someone; only these count and are listed.
pub(super) fn matchable_superowners(config: &HostedConfig) -> impl Iterator<Item = &String> + '_ {
    let entries = config.superowners.iter();
    entries.filter(|entry| entry_can_match(config, entry))
}

pub(super) fn superowner_warnings(config: &HostedConfig) -> impl Iterator<Item = OpEvent> + '_ {
    config
        .superowners
        .iter()
        .filter(|entry| !entry_can_match(config, entry))
        .map(|entry| OpEvent::Warning {
            // Entra App Proxy is the only provider that disables email matching.
            message: format!("plan.superowners: {entry} cannot match anyone under entra-app-proxy"),
        })
}

pub(super) fn matches_entry(
    config: &HostedConfig,
    entry: &str,
    id: &str,
    email: Option<&str>,
) -> bool {
    entry == id
        || (config.email_identifies()
            && email.is_some_and(|email| email.to_lowercase() == entry.to_lowercase()))
}

pub(super) fn is_configured(config: &HostedConfig, id: &str, email: Option<&str>) -> bool {
    config
        .superowners
        .iter()
        .any(|entry| matches_entry(config, entry, id, email))
}

pub(super) fn effective_level(
    conn: &Connection,
    config: &HostedConfig,
    id: &PersonId,
    email: Option<&str>,
) -> Result<Option<PlannerLevel>> {
    if is_configured(config, &id.0, email) {
        return Ok(Some(PlannerLevel::Superowner));
    }
    level_store::stored_level(conn, id).context("read stored planner level")
}

pub(super) fn publish_change(ctx: &PlanContext, change: LevelChange) {
    push::to_person(
        ctx,
        &change.person,
        &PlanMessage::LevelChanged(LevelChangedView {
            level: change.level,
        }),
    );
    super::notify_level(ctx, &change);
}

/// Run `hook` after every committed level change.
pub fn on_level_change(ctx: &PlanContext, hook: Box<super::Hook<LevelChange>>) {
    super::register(&ctx.services().membership_hooks().level, hook);
}

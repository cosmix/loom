//! Feature creation permissions and pending kickoff ownership.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use anyhow::{ensure, Context, Result};
use chrono::{DateTime, TimeDelta, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::{levels, publish_change, store, MembershipChange, MembershipChangeKind, RoleSubject};
use crate::git::runner::run_git;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::oplog::{self, OpEvent};
use crate::plan_server::records::{deletion, Records};
use crate::plan_session::scope::{kickoff_target, KickoffSize};
use crate::planning::kinds::is_feature_name;

const PENDING_LIFETIME: TimeDelta = TimeDelta::hours(1);
pub(crate) const CANNOT_CREATE: &str = "You cannot create features on this planner.";
pub(crate) const NAME_TAKEN: &str = "Pick another name.";

pub fn may_create(ctx: &PlanContext, person: &Person) -> bool {
    ctx.hosted()
        .is_some_and(|hosted| hosted.config.provider.is_none())
        || levels::level_of(ctx, person).is_some()
}

/// Reserve a feature name for a kickoff whose caller has already been authorized.
pub fn record_pending(
    ctx: &PlanContext,
    person: &PersonId,
    feature: &str,
    kickoff: &str,
) -> Result<()> {
    check_name(ctx, feature)?;
    let records = Records::of(ctx).context("feature creation requires hosted records")?;
    records.write(|tx| reserve(tx, person, feature, kickoff))
}

/// Reserve a name for a chat command, checking the level in the same transaction.
pub(crate) fn reserve_for_kickoff(
    ctx: &PlanContext,
    person: &Person,
    feature: &str,
    kickoff: &str,
) -> Result<()> {
    check_name(ctx, feature)?;
    let hosted = ctx
        .hosted()
        .context("feature creation requires hosted records")?;
    hosted.records.write(|tx| {
        if hosted.config.provider.is_some() {
            let level =
                levels::effective_level(tx, &hosted.config, &person.id, person.email.as_deref())?;
            ensure!(level.is_some(), CANNOT_CREATE);
        }
        reserve(tx, &person.id, feature, kickoff)
    })
}

pub(crate) fn check_name(ctx: &PlanContext, feature: &str) -> Result<()> {
    ensure!(
        is_feature_name(feature),
        "{feature:?} is not a valid feature or plan name."
    );
    ensure!(
        !ctx.project().tree.feature_names().contains(feature),
        NAME_TAKEN
    );
    Ok(())
}

fn reserve(tx: &Transaction<'_>, person: &PersonId, feature: &str, kickoff: &str) -> Result<()> {
    let now = Utc::now();
    if let Some(pending) = pending_at(tx, feature, now)? {
        ensure!(pending == *person, NAME_TAKEN);
    }
    tx.execute(
        "INSERT INTO pending_creations (feature, person_id, kickoff, at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (feature) DO UPDATE SET
         person_id = excluded.person_id, kickoff = excluded.kickoff, at = excluded.at",
        params![feature, person.0, kickoff, now.to_rfc3339()],
    )
    .context("reserve feature name")?;
    Ok(())
}

/// Remove the reservation for `feature`, returning its owner if it was still live.
pub fn take_pending(ctx: &PlanContext, feature: &str) -> Result<Option<PersonId>> {
    let Some(records) = Records::of(ctx) else {
        return Ok(None);
    };
    records.write(|tx| {
        let person = pending_at(tx, feature, Utc::now())?;
        delete_pending(tx, feature)?;
        Ok::<_, anyhow::Error>(person)
    })
}

/// Remove the reservation of a kickoff that is set aside, discarded or rolled back.
pub fn drop_kickoff(ctx: &PlanContext, kickoff: &str) -> Result<()> {
    if let Some(records) = Records::of(ctx) {
        records.write(|tx| {
            tx.execute(
                "DELETE FROM pending_creations WHERE kickoff = ?1",
                [kickoff],
            )
            .context("drop kickoff reservation")
        })?;
    }
    Ok(())
}

fn delete_pending(tx: &Transaction<'_>, feature: &str) -> Result<()> {
    tx.execute(
        "DELETE FROM pending_creations WHERE feature = ?1",
        [feature],
    )
    .context("delete pending creation")?;
    Ok(())
}

/// The person whose unexpired pending creation names `feature`.
pub fn pending_of(ctx: &PlanContext, feature: &str) -> Option<PersonId> {
    let records = Records::of(ctx)?;
    match records.read(|conn| pending_at(conn, feature, Utc::now())) {
        Ok(person) => person,
        Err(error) => {
            tracing::warn!("read a pending creation: {error:#}");
            None
        }
    }
}

fn pending_at(conn: &Connection, feature: &str, now: DateTime<Utc>) -> Result<Option<PersonId>> {
    let Some(pending) = pending_row(conn, feature)? else {
        return Ok(None);
    };
    Ok(pending.live_at(now)?.then_some(pending.person))
}

#[derive(PartialEq, Eq)]
struct Pending {
    feature: String,
    person: PersonId,
    kickoff: String,
    at: String,
}

impl Pending {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            feature: row.get(0)?,
            person: PersonId(row.get(1)?),
            kickoff: row.get(2)?,
            at: row.get(3)?,
        })
    }

    fn live_at(&self, now: DateTime<Utc>) -> Result<bool> {
        let at = DateTime::parse_from_rfc3339(&self.at).context("parse pending creation time")?;
        Ok(now.signed_duration_since(at) < PENDING_LIFETIME)
    }
}

fn pending_row(conn: &Connection, feature: &str) -> Result<Option<Pending>> {
    conn.query_row(
        "SELECT feature, person_id, kickoff, at FROM pending_creations WHERE feature = ?1",
        [feature],
        Pending::read,
    )
    .optional()
    .context("look up pending creation")
}

pub(super) fn install(ctx: &PlanContext) {
    let previous = Mutex::new(document_paths(ctx));
    ctx.on_batch(Box::new(move |ctx, batch| {
        let added = {
            let mut previous = previous.lock().unwrap_or_else(PoisonError::into_inner);
            let current = document_paths(ctx);
            let added: BTreeSet<&Path> = batch
                .added
                .iter()
                .filter(|path| current.contains(*path) && !previous.contains(*path))
                .map(PathBuf::as_path)
                .collect();
            *previous = current;
            added
        };
        let Some(records) = Records::of(ctx) else {
            return;
        };
        let pending = match prune_expired(&records, !added.is_empty(), Utc::now()) {
            Ok(pending) => pending,
            Err(error) => {
                tracing::warn!("prune pending creations: {error:#}");
                return;
            }
        };
        let docs_root = match ctx.docs_root() {
            Ok(docs_root) => docs_root,
            Err(error) => {
                tracing::warn!(
                    "pending creations wait: the docs root cannot be resolved: {error:#}"
                );
                return;
            }
        };
        for pending in pending {
            let document =
                kickoff_target(KickoffSize::Feature, &pending.feature, &docs_root).document;
            if added.contains(document.as_path()) {
                if let Err(error) = finish_added(ctx, &records, &document, pending) {
                    tracing::warn!("fulfil a pending creation: {error:#}");
                }
            }
        }
    }));
}

fn document_paths(ctx: &PlanContext) -> BTreeSet<PathBuf> {
    ctx.project()
        .tree
        .docs
        .iter()
        .map(|doc| doc.path.clone())
        .collect()
}

fn prune_expired(records: &Records, needs_live: bool, now: DateTime<Utc>) -> Result<Vec<Pending>> {
    let cutoff = (now - PENDING_LIFETIME).to_rfc3339();
    let (live, expired) = records.read(|conn| {
        // SQLite rounds fractional seconds. Use it as a probe, then check exact expiry.
        let maybe_expired: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM pending_creations
             WHERE julianday(at) <= julianday(?1) OR julianday(at) IS NULL)",
            [&cutoff],
            |row| row.get(0),
        )?;
        let mut live = Vec::new();
        let mut expired = Vec::new();
        if maybe_expired || needs_live {
            let mut statement =
                conn.prepare("SELECT feature, person_id, kickoff, at FROM pending_creations")?;
            for row in statement.query_map([], Pending::read)? {
                let row = row?;
                if !row.live_at(now)? {
                    expired.push(row);
                } else if needs_live {
                    live.push(row);
                }
            }
        }
        Ok::<_, anyhow::Error>((live, expired))
    })?;
    if !expired.is_empty() {
        records.write(|tx| {
            for row in expired {
                // A concurrent kickoff may have replaced this reservation.
                if pending_row(tx, &row.feature)?.as_ref() == Some(&row) {
                    delete_pending(tx, &row.feature)?;
                }
            }
            Ok::<_, anyhow::Error>(())
        })?;
    }
    Ok(live)
}

fn finish_added(
    ctx: &PlanContext,
    records: &Records,
    document: &Path,
    pending: Pending,
) -> Result<()> {
    let spec = format!("HEAD:./{}", document.display());
    let restored = run_git(&["cat-file", "-e", &spec], ctx.root())?
        .status
        .success();
    let Some(cleared) = records.write(|tx| settle(tx, &pending, restored))? else {
        return Ok(());
    };
    if cleared > 0 {
        records.run_feature_deleted(ctx, &pending.feature);
        oplog::emit(&OpEvent::Note {
            message: format!(
                "records of feature {} cleared: a new feature took its name",
                pending.feature
            ),
        });
    }
    publish_change(
        ctx,
        &MembershipChange {
            feature: pending.feature,
            subject: RoleSubject::Person(pending.person.clone()),
            kind: MembershipChangeKind::Granted,
            role: FeatureRole::Owner,
            actor: Some(pending.person),
        },
    );
    Ok(())
}

fn settle(tx: &Transaction<'_>, pending: &Pending, restored: bool) -> Result<Option<usize>> {
    // A kickoff can be dropped or replaced while HEAD is being checked.
    if pending_row(tx, &pending.feature)?.as_ref() != Some(pending) {
        return Ok(None);
    }
    delete_pending(tx, &pending.feature)?;
    if restored || !pending.live_at(Utc::now())? {
        return Ok(None);
    }
    let cleared = deletion::clear_feature(tx, &pending.feature)?;
    store::write_grant(
        tx,
        &pending.feature,
        &store::GrantSubject::Person(pending.person.clone()),
        FeatureRole::Owner,
        MembershipChangeKind::Granted,
        &pending.person,
    )?;
    Ok(Some(cleared))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::hosted::membership::store;

    #[test]
    fn test_pending_creation_expires_after_one_hour() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(store::SCHEMA.sql).unwrap();
        let at = DateTime::parse_from_rfc3339("2026-12-04T10:00:00+02:00")
            .unwrap()
            .with_timezone(&Utc);
        conn.execute(
            "INSERT INTO pending_creations (feature, person_id, kickoff, at) VALUES (?1, ?2, ?3, ?4)",
            ["alpha", "ada", "kickoff-1", "2026-12-04T10:00:00+02:00"],
        )
        .unwrap();
        let before_expiry = at + TimeDelta::minutes(59);
        assert_eq!(
            pending_at(&conn, "alpha", before_expiry).unwrap(),
            Some(PersonId("ada".into()))
        );
        assert_eq!(
            pending_at(&conn, "alpha", at + TimeDelta::hours(1)).unwrap(),
            None
        );
        assert_eq!(pending_at(&conn, "beta", before_expiry).unwrap(), None);
    }

    #[test]
    fn test_pruning_respects_offsets_and_exact_expiry() {
        let dir = tempfile::tempdir().unwrap();
        let records = Records::open(dir.path(), &[store::SCHEMA]).unwrap();
        records
            .write(|tx| {
                tx.execute_batch(
                    "INSERT INTO pending_creations VALUES
                     ('alpha', 'ada', 'kickoff-1', '2026-12-04T10:00:00.123456+02:00'),
                     ('beta', 'bo', 'kickoff-2', '2026-12-04T08:00:00.123457Z');",
                )
            })
            .unwrap();
        let now = "2026-12-04T09:00:00.123456Z".parse().unwrap();

        assert!(prune_expired(&records, false, now).unwrap().is_empty());
        assert!(records
            .read(|conn| pending_row(conn, "alpha"))
            .unwrap()
            .is_none());
        let live = prune_expired(&records, true, now).unwrap();
        assert_eq!(live.len(), 1);
        assert_eq!(live[0].feature, "beta");
    }
}

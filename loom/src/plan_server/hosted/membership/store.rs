//! The `roles` records part: feature grants, their log and pending feature creations.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use chrono::{SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::MembershipChangeKind;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{FeatureTable, SchemaPart};
use crate::plan_server::wire::hosted::{RoleLogKind, RoleSubjectKind};

pub(crate) const SCHEMA: SchemaPart = SchemaPart {
    name: "roles",
    sql: "CREATE TABLE role_grants (feature TEXT NOT NULL, person_id TEXT NOT NULL,
            role TEXT NOT NULL, granted_by TEXT NOT NULL, granted_at TEXT NOT NULL,
            PRIMARY KEY (feature, person_id));
        CREATE TABLE group_grants (feature TEXT NOT NULL, group_name TEXT NOT NULL,
            role TEXT NOT NULL, granted_by TEXT NOT NULL, granted_at TEXT NOT NULL,
            PRIMARY KEY (feature, group_name));
        CREATE TABLE pending_grants (feature TEXT NOT NULL, invitee TEXT NOT NULL,
            role TEXT NOT NULL, granted_by TEXT NOT NULL, at TEXT NOT NULL,
            PRIMARY KEY (feature, invitee));
        CREATE TABLE role_log (id INTEGER PRIMARY KEY, feature TEXT NOT NULL,
            actor_id TEXT NOT NULL, subject_kind TEXT NOT NULL, subject TEXT NOT NULL,
            kind TEXT NOT NULL, role TEXT NOT NULL, at TEXT NOT NULL, invitee TEXT);
        CREATE TABLE pending_creations (feature TEXT PRIMARY KEY, person_id TEXT NOT NULL,
            kickoff TEXT NOT NULL, at TEXT NOT NULL);",
    feature_tables: &[
        FeatureTable {
            table: "role_grants",
            column: "feature",
        },
        FeatureTable {
            table: "group_grants",
            column: "feature",
        },
        FeatureTable {
            table: "pending_grants",
            column: "feature",
        },
        FeatureTable {
            table: "role_log",
            column: "feature",
        },
    ],
};

pub(super) enum GrantSubject {
    Person(PersonId),
    Group(String),
    Pending(String),
}

impl GrantSubject {
    fn key(&self) -> &str {
        match self {
            Self::Person(id) => &id.0,
            Self::Group(group) => group,
            Self::Pending(invitee) => invitee,
        }
    }

    pub(super) fn role(&self, conn: &Connection, feature: &str) -> Result<FeatureRole> {
        let sql = match self {
            Self::Person(_) => "SELECT role FROM role_grants WHERE feature = ?1 AND person_id = ?2",
            Self::Group(_) => {
                "SELECT role FROM group_grants WHERE feature = ?1 AND group_name = ?2"
            }
            Self::Pending(_) => {
                "SELECT role FROM pending_grants WHERE feature = ?1 AND invitee = ?2"
            }
        };
        let role: Option<String> = conn
            .query_row(sql, params![feature, self.key()], |row| row.get(0))
            .optional()
            .context("read current feature grant")?;
        Ok(role
            .as_deref()
            .map(parse_role)
            .transpose()?
            .unwrap_or(FeatureRole::Viewer))
    }

    fn save(
        &self,
        tx: &Transaction<'_>,
        feature: &str,
        role: FeatureRole,
        actor: &PersonId,
        at: &str,
    ) -> Result<()> {
        if role == FeatureRole::Viewer {
            let sql = match self {
                Self::Person(_) => "DELETE FROM role_grants WHERE feature = ?1 AND person_id = ?2",
                Self::Group(_) => "DELETE FROM group_grants WHERE feature = ?1 AND group_name = ?2",
                Self::Pending(_) => {
                    "DELETE FROM pending_grants WHERE feature = ?1 AND invitee = ?2"
                }
            };
            tx.execute(sql, params![feature, self.key()])
                .context("delete feature grant")?;
            return Ok(());
        }
        let sql = match self {
            Self::Person(_) => "INSERT INTO role_grants (feature, person_id, role, granted_by, granted_at)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (feature, person_id) DO UPDATE SET
                role = excluded.role, granted_by = excluded.granted_by, granted_at = excluded.granted_at",
            Self::Group(_) => "INSERT INTO group_grants (feature, group_name, role, granted_by, granted_at)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (feature, group_name) DO UPDATE SET
                role = excluded.role, granted_by = excluded.granted_by, granted_at = excluded.granted_at",
            Self::Pending(_) => "INSERT INTO pending_grants (feature, invitee, role, granted_by, at)
                VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (feature, invitee) DO UPDATE SET
                role = excluded.role, granted_by = excluded.granted_by, at = excluded.at",
        };
        tx.execute(
            sql,
            params![feature, self.key(), role_name(role), actor.0, at],
        )
        .context("save feature grant")?;
        Ok(())
    }
}

/// Check a stable id first. Return at most two email matches so an ambiguous email can be refused.
pub(super) fn matching_people(
    conn: &Connection,
    who: &str,
    email_identifies: bool,
) -> Result<Vec<PersonId>> {
    let id = PersonId(who.into());
    if super::level_store::person_email(conn, &id)?.is_some() {
        return Ok(vec![id]);
    }
    if !email_identifies {
        return Ok(Vec::new());
    }
    let email = who.to_lowercase();
    let mut statement = conn
        .prepare("SELECT id, email FROM people WHERE email IS NOT NULL")
        .context("prepare grant email lookup")?;
    let mut rows = statement.query([]).context("look up grant email")?;
    let mut matches = Vec::new();
    while let Some(row) = rows.next().context("read grant email match")? {
        let candidate: String = row.get(1)?;
        if candidate.to_lowercase() == email {
            matches.push(PersonId(row.get(0)?));
            if matches.len() == 2 {
                break;
            }
        }
    }
    Ok(matches)
}

pub(super) fn write_grant(
    tx: &Transaction<'_>,
    feature: &str,
    subject: &GrantSubject,
    role: FeatureRole,
    kind: MembershipChangeKind,
    actor: &PersonId,
) -> Result<()> {
    let at = Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true);
    subject.save(tx, feature, role, actor, &at)?;
    let (subject_kind, invitee) = match subject {
        GrantSubject::Person(_) => ("person", None),
        GrantSubject::Group(_) => ("group", None),
        GrantSubject::Pending(who) => ("person", Some(who)),
    };
    let kind = match kind {
        MembershipChangeKind::Granted => "granted",
        MembershipChangeKind::RoleChanged => "role_changed",
    };
    tx.execute(
        "INSERT INTO role_log (feature, actor_id, subject_kind, subject, kind, role, at, invitee)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            feature,
            actor.0,
            subject_kind,
            subject.key(),
            kind,
            role_name(role),
            at,
            invitee
        ],
    )
    .context("log feature grant change")?;
    Ok(())
}

pub(super) fn people_to_check_for_claims(conn: &Connection) -> Result<Vec<PersonId>> {
    let mut statement = conn
        .prepare("SELECT id FROM people WHERE EXISTS (SELECT 1 FROM pending_grants) ORDER BY id")
        .context("prepare startup pending grant check")?;
    let ids = statement
        .query_map([], |row| row.get(0).map(PersonId))
        .context("list people for pending grant check")?;
    ids.collect::<rusqlite::Result<_>>()
        .context("read people for pending grant check")
}

struct PendingGrant {
    feature: String,
    invitee: String,
    role: String,
    granted_by: PersonId,
    at: String,
}

fn pending_for(conn: &Connection, id: &PersonId, email: Option<&str>) -> Result<Vec<PendingGrant>> {
    let mut statement = conn
        .prepare(
            "SELECT feature, invitee, role, granted_by, at FROM pending_grants
         WHERE invitee IN (?1, ?2) ORDER BY feature, invitee",
        )
        .context("prepare pending grant lookup")?;
    let grants = statement
        .query_map(params![id.0, email], |row| {
            Ok(PendingGrant {
                feature: row.get(0)?,
                invitee: row.get(1)?,
                role: row.get(2)?,
                granted_by: PersonId(row.get(3)?),
                at: row.get(4)?,
            })
        })
        .context("look up pending grants")?;
    grants
        .collect::<rusqlite::Result<_>>()
        .context("read pending grants")
}

/// Return the new direct role and change kind for each feature whose grant rose.
pub(super) fn claim_pending_grants(
    tx: &Transaction<'_>,
    id: &PersonId,
    email_identifies: bool,
) -> Result<BTreeMap<String, (FeatureRole, MembershipChangeKind)>> {
    // Another upsert can commit before the hook runs. Match the current stored email.
    let Some(email) = super::level_store::person_email(tx, id)? else {
        return Ok(BTreeMap::new());
    };
    let email = email
        .filter(|_| email_identifies)
        .map(|email| email.to_lowercase());
    let mut pending = pending_for(tx, id, email.as_deref())?;
    if let Some(email) = email.filter(|_| pending.iter().any(|grant| grant.invitee != id.0)) {
        // Use the same exact-id precedence and ambiguity checks as a direct grant.
        if matching_people(tx, &email, email_identifies)?.as_slice() != std::slice::from_ref(id) {
            pending.retain(|grant| grant.invitee == id.0);
        }
    }
    let subject = GrantSubject::Person(id.clone());
    let mut claimed = BTreeMap::new();
    for grant in pending {
        let current = subject.role(tx, &grant.feature)?;
        let role = parse_role(&grant.role)?;
        if role > current {
            subject.save(tx, &grant.feature, role, &grant.granted_by, &grant.at)?;
            let kind = match current {
                FeatureRole::Viewer => MembershipChangeKind::Granted,
                _ => MembershipChangeKind::RoleChanged,
            };
            let change = claimed.entry(grant.feature.clone()).or_insert((role, kind));
            change.0 = role;
        }
        settle_pending_grant(tx, id, &grant)?;
    }
    Ok(claimed)
}

fn settle_pending_grant(tx: &Transaction<'_>, id: &PersonId, grant: &PendingGrant) -> Result<()> {
    tx.execute(
        "UPDATE role_log SET subject = ?3 WHERE feature = ?1 AND invitee = ?2 AND subject = ?2
         AND subject_kind = 'person' AND kind = 'granted'",
        params![grant.feature, grant.invitee, id.0],
    )
    .context("attribute pending grant log to person")?;
    tx.execute(
        "DELETE FROM pending_grants WHERE feature = ?1 AND invitee = ?2",
        params![grant.feature, grant.invitee],
    )
    .context("remove claimed pending grant")?;
    Ok(())
}

pub(super) struct Grants {
    pub people: Vec<(String, FeatureRole)>,
    pub groups: Vec<(String, FeatureRole)>,
    pub pending: Vec<(String, FeatureRole)>,
    pub log: Vec<LogEntry>,
    pub groups_known: bool,
}

pub(super) fn grants(conn: &Connection, feature: &str) -> Result<Grants> {
    Ok(Grants {
        people: grants_from(
            conn,
            feature,
            "SELECT person_id, role FROM role_grants WHERE feature = ?1",
        )?,
        groups: grants_from(
            conn,
            feature,
            "SELECT group_name, role FROM group_grants WHERE feature = ?1 ORDER BY group_name",
        )?,
        pending: grants_from(
            conn,
            feature,
            "SELECT invitee, role FROM pending_grants WHERE feature = ?1 ORDER BY invitee",
        )?,
        log: role_log(conn, feature)?,
        groups_known: conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM people WHERE json_array_length(groups_json) > 0)",
                [],
                |row| row.get(0),
            )
            .context("check for known provider groups")?,
    })
}

fn grants_from(conn: &Connection, feature: &str, sql: &str) -> Result<Vec<(String, FeatureRole)>> {
    let mut statement = conn.prepare(sql).context("prepare feature grant list")?;
    let mut rows = statement.query([feature]).context("list feature grants")?;
    let mut grants = Vec::new();
    while let Some(row) = rows.next().context("read listed feature grant")? {
        let role: String = row.get(1)?;
        grants.push((row.get(0)?, parse_role(&role)?));
    }
    Ok(grants)
}

pub(super) struct LogEntry {
    pub actor: String,
    pub subject_kind: RoleSubjectKind,
    pub subject: String,
    pub kind: RoleLogKind,
    pub role: FeatureRole,
    pub at: String,
}

fn role_log(conn: &Connection, feature: &str) -> Result<Vec<LogEntry>> {
    let mut statement = conn
        .prepare(
            "SELECT actor_id, subject_kind, subject, kind, role, at FROM role_log
         WHERE feature = ?1 ORDER BY id DESC",
        )
        .context("prepare feature roles log")?;
    let mut rows = statement
        .query([feature])
        .context("list feature roles log")?;
    let mut log = Vec::new();
    while let Some(row) = rows.next().context("read feature roles log")? {
        let subject_kind: String = row.get(1)?;
        let kind: String = row.get(3)?;
        let role: String = row.get(4)?;
        log.push(LogEntry {
            actor: row.get(0)?,
            subject_kind: match subject_kind.as_str() {
                "person" => RoleSubjectKind::Person,
                "group" => RoleSubjectKind::Group,
                _ => anyhow::bail!("unknown role log subject kind"),
            },
            subject: row.get(2)?,
            kind: match kind.as_str() {
                "granted" => RoleLogKind::Granted,
                "role_changed" => RoleLogKind::RoleChanged,
                _ => anyhow::bail!("unknown role log change kind"),
            },
            role: parse_role(&role)?,
            at: row.get(5)?,
        });
    }
    Ok(log)
}

fn parse_role(role: &str) -> Result<FeatureRole> {
    match role {
        "viewer" => Ok(FeatureRole::Viewer),
        "commenter" => Ok(FeatureRole::Commenter),
        "editor" => Ok(FeatureRole::Editor),
        "owner" => Ok(FeatureRole::Owner),
        _ => anyhow::bail!("unknown feature role"),
    }
}

fn role_name(role: FeatureRole) -> &'static str {
    match role {
        FeatureRole::Viewer => "viewer",
        FeatureRole::Commenter => "commenter",
        FeatureRole::Editor => "editor",
        FeatureRole::Owner => "owner",
    }
}

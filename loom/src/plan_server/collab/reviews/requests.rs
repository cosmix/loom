use std::collections::{BTreeMap, BTreeSet};

use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, Transaction};
use uuid::Uuid;

use super::panel::{self, ReviewDocument};
use super::records::{self, RequestRow, WithdrawReason};
use super::{require, withdraw_on_change};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::membership::{MembershipChange, RoleSubject};
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::reviews::ReviewPanelView;

pub fn request(
    ctx: &PlanContext,
    actor: &Person,
    doc: &ReviewDocument,
    reviewers: &[PersonId],
    note: Option<&str>,
) -> Result<ReviewPanelView> {
    require(ctx, actor, &doc.feature, Action::RequestReview)?;
    validate_note(note)?;
    ensure!(!reviewers.is_empty(), "Choose at least one reviewer.");
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let reviewers: Vec<_> = reviewers
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    ensure!(
        people::get_many(&store, &reviewers)?.len() == reviewers.len(),
        "Unknown reviewer."
    );
    let access = ctx.access();
    for reviewer in &reviewers {
        ensure!(
            access
                .role_of_id(reviewer, &doc.feature)
                .is_some_and(|role| role >= FeatureRole::Commenter),
            "Reviewers need comment rights."
        );
    }
    let changed = store.write(|tx| insert_requests(tx, actor, doc, &reviewers, note))?;
    if changed {
        panel::publish(ctx, doc, Some(&actor.id))
    } else {
        panel::panel(ctx, actor, doc)
    }
}

fn insert_requests(
    tx: &Transaction<'_>,
    actor: &Person,
    doc: &ReviewDocument,
    reviewers: &[PersonId],
    note: Option<&str>,
) -> Result<bool> {
    let active: BTreeSet<_> = records::requests_of(tx, &doc.feature, &doc.doc_key)?
        .into_iter()
        .filter(|row| row.withdrawn_at.is_none())
        .map(|row| row.reviewer)
        .collect();
    let now = Utc::now().to_rfc3339();
    let mut changed = false;
    for reviewer in reviewers.iter().filter(|id| !active.contains(*id)) {
        records::insert_request(
            tx,
            &RequestRow {
                id: Uuid::new_v4().to_string(),
                feature: doc.feature.clone(),
                doc_key: doc.doc_key.clone(),
                doc_path: doc.doc_path.clone(),
                reviewer: reviewer.clone(),
                requested_by: actor.id.clone(),
                note: note.map(str::to_owned),
                requested_at: now.clone(),
                withdrawn_at: None,
                withdrawn_by: None,
                withdrawn_reason: None,
            },
        )?;
        changed = true;
    }
    Ok(changed)
}

pub fn withdraw(
    ctx: &PlanContext,
    actor: &Person,
    doc: &ReviewDocument,
    reviewer: &PersonId,
) -> Result<ReviewPanelView> {
    require(ctx, actor, &doc.feature, Action::RequestReview)?;
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let changed = store.write(|tx| {
        let rows = records::requests_of(tx, &doc.feature, &doc.doc_key)?;
        let mut changed = false;
        let now = Utc::now().to_rfc3339();
        for row in rows
            .iter()
            .filter(|row| &row.reviewer == reviewer && row.withdrawn_at.is_none())
        {
            changed |=
                records::withdraw(tx, &row.id, Some(&actor.id), WithdrawReason::Owner, &now)?;
        }
        anyhow::Ok(changed)
    })?;
    if changed {
        panel::publish(ctx, doc, Some(&actor.id))
    } else {
        panel::panel(ctx, actor, doc)
    }
}

pub(super) fn validate_note(note: Option<&str>) -> Result<()> {
    ensure!(
        note.is_none_or(|note| note.chars().count() <= 1_000),
        "A review note holds at most 1,000 characters."
    );
    Ok(())
}

pub(super) fn reconcile_document(ctx: &PlanContext, doc: &ReviewDocument) -> Result<bool> {
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let rows = store.read(|conn| records::requests_of(conn, &doc.feature, &doc.doc_key))?;
    Ok(!withdraw_ineligible(ctx, &store, &doc.feature, rows, None)?.is_empty())
}

pub(super) fn membership_changed(ctx: &PlanContext, change: &MembershipChange) -> Result<()> {
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let rows = store.read(|conn| requests_on_change(conn, change))?;
    let ids: BTreeSet<_> = withdraw_on_change(change, &rows).into_iter().collect();
    let candidates = rows
        .into_iter()
        .filter(|row| ids.contains(&row.id))
        .collect();
    let actor = change.actor.as_ref();
    for (key, path) in withdraw_ineligible(ctx, &store, &change.feature, candidates, actor)? {
        match ReviewDocument::load(ctx, &path) {
            Ok(doc) if doc.feature == change.feature && doc.doc_key == key => {
                if panel::publish(ctx, &doc, actor).is_err() {
                    tracing::warn!("Could not publish review withdrawal.");
                }
            }
            _ => panel::emit(ctx, &change.feature, &key, actor),
        }
    }
    Ok(())
}

fn requests_on_change(conn: &Connection, change: &MembershipChange) -> Result<Vec<RequestRow>> {
    let reviewer = match &change.subject {
        RoleSubject::Person(id) => Some(id.0.as_str()),
        RoleSubject::Group(_) => None,
    };
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT doc_key FROM review_requests
         WHERE feature = ?1 AND (?2 IS NULL OR reviewer = ?2) AND withdrawn_at IS NULL",
        )
        .context("Find documents with review requests.")?;
    let keys = stmt.query_map(params![change.feature, reviewer], |row| {
        row.get::<_, String>(0)
    })?;
    let mut requests = Vec::new();
    for key in keys {
        requests.extend(records::requests_of(conn, &change.feature, &key?)?);
    }
    Ok(requests)
}

fn withdraw_ineligible(
    ctx: &PlanContext,
    store: &Records,
    feature: &str,
    rows: Vec<RequestRow>,
    actor: Option<&PersonId>,
) -> Result<BTreeMap<String, String>> {
    let access = ctx.access();
    let mut roles = BTreeMap::new();
    let candidates: Vec<_> = rows
        .into_iter()
        .filter(|row| row.withdrawn_at.is_none())
        .filter(|row| {
            *roles
                .entry(row.reviewer.clone())
                .or_insert_with(|| access.role_of_id(&row.reviewer, feature))
                == Some(FeatureRole::Viewer)
        })
        .collect();
    if candidates.is_empty() {
        return Ok(BTreeMap::new());
    }
    store.write(|tx| {
        let now = Utc::now().to_rfc3339();
        let mut documents = BTreeMap::new();
        for row in candidates {
            if withdraw_pending(tx, &row.id, actor, &now)? {
                documents.insert(row.doc_key, row.doc_path);
            }
        }
        anyhow::Ok(documents)
    })
}

fn withdraw_pending(
    tx: &Transaction<'_>,
    id: &str,
    actor: Option<&PersonId>,
    at: &str,
) -> Result<bool> {
    // An answer may have committed between selecting a candidate and checking its role.
    let answered: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM review_answers WHERE request = ?1)",
            [id],
            |row| row.get(0),
        )
        .context("Check whether the review request has been answered.")?;
    if answered {
        return Ok(false);
    }
    records::withdraw(tx, id, actor, WithdrawReason::CannotComment, at)
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path, sync::Arc};

    use super::*;
    use crate::plan_server::context::BindInfo;
    use crate::plan_server::context_hosted::Hosted;
    use crate::plan_server::hosted::config::HostedConfig;
    use crate::plan_server::hosted::identity::IdentityGate;
    use crate::plan_server::hosted::membership::MembershipChangeKind;
    use crate::plan_server::prereq::ReadOnly;
    use crate::plan_server::records::schema;
    use crate::planning::runtime::runtime_paths_under;

    fn hosted(root: &Path) -> Result<PlanContext> {
        let vision = root.join("doc/product/alpha");
        fs::create_dir_all(&vision)?;
        fs::write(vision.join("index.md"), "# Alpha\n")?;
        let config = HostedConfig::for_tests(root.to_owned());
        let ctx = PlanContext::unloaded(
            root.to_owned(),
            runtime_paths_under(root, root)?,
            BindInfo::hosted(config.listen, &config),
            Default::default(),
        )?;
        ctx.load_project(ReadOnly::from_problems(Vec::new()))?;
        assert!(ctx
            .hosted
            .set(Hosted {
                gate: IdentityGate::new(&config, None),
                config: Arc::new(config),
                records: Arc::new(Records::open(root, &schema::all_parts())?),
                leases: Default::default(),
            })
            .is_ok());
        Ok(ctx)
    }

    fn drop_to_viewer(subject: RoleSubject) -> MembershipChange {
        MembershipChange {
            feature: "alpha".into(),
            subject,
            kind: MembershipChangeKind::RoleChanged,
            role: FeatureRole::Viewer,
            actor: None,
        }
    }

    #[test]
    fn test_withdraw_rechecks_group_grants_after_a_person_grant_drops() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let _config = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
        let ctx = hosted(dir.path())?;
        let store = Records::of(&ctx).context("hosted records")?;
        let reviewer = Person {
            id: PersonId("reviewer".into()),
            display_name: "Reviewer".into(),
            email: None,
            avatar: None,
            groups: vec!["team".into()],
        };
        let path = "doc/product/alpha/section_01.md";
        let key = format!("path:{path}");
        let doc = ReviewDocument::for_test("alpha", key.clone(), path.into());
        people::upsert_person(&store, &reviewer, Utc::now())?;
        store.write(|tx| {
            tx.execute(
                "INSERT INTO group_grants VALUES (?1, ?2, 'commenter', ?3, ?4)",
                params!["alpha", "team", "owner", Utc::now().to_rfc3339()],
            )?;
            insert_requests(
                tx,
                &reviewer,
                &doc,
                std::slice::from_ref(&reviewer.id),
                None,
            )
        })?;

        membership_changed(
            &ctx,
            &drop_to_viewer(RoleSubject::Person(reviewer.id.clone())),
        )?;
        let requests = || store.read(|conn| records::requests_of(conn, "alpha", &key));
        assert_eq!(requests()?[0].withdrawn_reason, None);

        store.write(|tx| {
            tx.execute(
                "DELETE FROM group_grants WHERE feature = ?1 AND group_name = ?2",
                ["alpha", "team"],
            )
        })?;
        membership_changed(&ctx, &drop_to_viewer(RoleSubject::Group("team".into())))?;
        assert_eq!(
            requests()?[0].withdrawn_reason,
            Some(WithdrawReason::CannotComment)
        );
        Ok(())
    }
}

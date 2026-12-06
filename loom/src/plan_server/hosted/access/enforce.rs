//! Effective roles and visibility for one request.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;

use super::{permits, Action, FeatureRole, Target};
use crate::fs::docs_root::DocsRoot;
use crate::plan_server::context::PlanContext;
use crate::plan_server::gate::Denied;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::membership::levels::{level_of, level_of_id, PlannerLevel};
use crate::plan_server::records::Records;
use crate::plan_server::request::ApiResponse;
use crate::plan_session::scope::writes;

pub const NOT_FOUND_MESSAGE: &str = "No feature here.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDenied {
    NotFound,
    RoleTooLow { needed: FeatureRole },
    ReadOnlyDocument,
}

pub fn denied_text(denied: &AccessDenied) -> &'static str {
    match denied {
        AccessDenied::NotFound => NOT_FOUND_MESSAGE,
        AccessDenied::RoleTooLow { .. } => writes::ROLE_TOO_LOW,
        AccessDenied::ReadOnlyDocument => writes::READ_ONLY_DOCUMENT,
    }
}

impl From<&AccessDenied> for Denied {
    fn from(reason: &AccessDenied) -> Self {
        let (status, code) = match reason {
            AccessDenied::NotFound => (404, "not_found"),
            AccessDenied::RoleTooLow { .. } => (403, "forbidden_role"),
            AccessDenied::ReadOnlyDocument => (403, "read_only_document"),
        };
        Self {
            status,
            code,
            message: denied_text(reason).into(),
        }
    }
}

pub fn denied_response(denied: &AccessDenied) -> ApiResponse {
    let denial = Denied::from(denied);
    ApiResponse::error(denial.status, denial.code, &denial.message)
}

// The route gate logs the refusal with its request path before the router writes it.
pub(crate) fn gate_require(
    ctx: &PlanContext,
    person: &Person,
    target: &Target,
    action: Action,
) -> Result<(), Denied> {
    ctx.access()
        .require(person, target, action, false)
        .map_err(|why| Denied::from(&why))
}

#[derive(Clone)]
pub struct Visible {
    features: Option<Arc<BTreeSet<String>>>,
    /// The docs root of the project snapshot this view was taken from.
    docs_root: DocsRoot,
}

impl Visible {
    #[cfg(test)]
    pub(crate) fn of_features(names: &[&str]) -> Self {
        let names = names.iter().map(|name| (*name).to_owned()).collect();
        Self {
            features: Some(Arc::new(names)),
            docs_root: DocsRoot::default(),
        }
    }

    pub fn feature(&self, name: &str) -> bool {
        self.features
            .as_ref()
            .is_none_or(|names| names.contains(name))
    }

    pub fn doc(&self, path: &Path) -> bool {
        self.target(&Target::of_doc(path, &self.docs_root))
    }

    pub fn target(&self, target: &Target) -> bool {
        match target {
            Target::Feature(feature) => self.feature(feature),
            Target::Standalone | Target::ProjectWide => true,
        }
    }
}

type Grants = HashMap<String, FeatureRole>;

struct CachedGrants {
    id: PersonId,
    // None selects the groups on the stored profile.
    groups: Option<Vec<String>>,
    grants: Grants,
}

pub struct AccessCheck<'a> {
    ctx: &'a PlanContext,
    visible: Visible,
    cached: RefCell<Option<CachedGrants>>,
}

impl PlanContext {
    pub fn access(&self) -> AccessCheck<'_> {
        let project = self.project();
        let features = self
            .is_hosted()
            .then(|| Arc::new(project.tree.feature_names()));
        let docs_root = project.tree.docs_root.clone();
        drop(project);
        AccessCheck {
            ctx: self,
            visible: Visible {
                features,
                docs_root,
            },
            cached: RefCell::default(),
        }
    }
}

impl AccessCheck<'_> {
    pub fn visible(&self, _person: &Person) -> Visible {
        self.visible.clone()
    }

    pub fn role_of(&self, person: &Person, feature: &str) -> Option<FeatureRole> {
        self.role(feature, &person.id, Some(&person.groups), || {
            level_of(self.ctx, person)
        })
    }

    pub fn role_of_id(&self, id: &PersonId, feature: &str) -> Option<FeatureRole> {
        self.role(feature, id, None, || level_of_id(self.ctx, id))
    }

    fn role(
        &self,
        feature: &str,
        id: &PersonId,
        groups: Option<&[String]>,
        level: impl FnOnce() -> Option<PlannerLevel>,
    ) -> Option<FeatureRole> {
        if !self.visible.feature(feature) {
            return None;
        }
        let Some(hosted) = self.ctx.hosted() else {
            return Some(FeatureRole::Owner);
        };
        if hosted.config.provider.is_none() || level() == Some(PlannerLevel::Superowner) {
            return Some(FeatureRole::Owner);
        }
        let mut cached = self.cached.borrow_mut();
        if let Some(entry) = cached.as_ref() {
            if entry.id == *id && entry.groups.as_deref() == groups {
                return Some(
                    entry
                        .grants
                        .get(feature)
                        .copied()
                        .unwrap_or(FeatureRole::Viewer),
                );
            }
        }
        let grants = read_grants(&hosted.records, id, groups).unwrap_or_else(|error| {
            tracing::warn!("read feature grants: {error:#}");
            Grants::new()
        });
        let role = grants.get(feature).copied().unwrap_or(FeatureRole::Viewer);
        *cached = Some(CachedGrants {
            id: id.clone(),
            groups: groups.map(|groups| groups.to_owned()),
            grants,
        });
        Some(role)
    }

    pub fn require(
        &self,
        person: &Person,
        target: &Target,
        action: Action,
        own: bool,
    ) -> Result<(), AccessDenied> {
        let role = |feature: &str| self.role_of(person, feature);
        self.require_with(target, action, own, role, || level_of(self.ctx, person))
    }

    /// [`Self::require`] for a person known by id only: their stored groups stand in for the
    /// request's.
    pub fn require_id(
        &self,
        id: &PersonId,
        target: &Target,
        action: Action,
        own: bool,
    ) -> Result<(), AccessDenied> {
        let role = |feature: &str| self.role_of_id(id, feature);
        self.require_with(target, action, own, role, || level_of_id(self.ctx, id))
    }

    fn require_with(
        &self,
        target: &Target,
        action: Action,
        own: bool,
        role_of: impl Fn(&str) -> Option<FeatureRole>,
        level: impl FnOnce() -> Option<PlannerLevel>,
    ) -> Result<(), AccessDenied> {
        let Some(hosted) = self.ctx.hosted() else {
            return Ok(());
        };
        let role = match target {
            Target::Feature(feature) => role_of(feature).ok_or(AccessDenied::NotFound)?,
            Target::Standalone if hosted.config.provider.is_none() => FeatureRole::Owner,
            Target::Standalone if action == Action::GrantRoles => {
                return Err(AccessDenied::RoleTooLow {
                    needed: FeatureRole::Owner,
                });
            }
            Target::Standalone if level().is_some() => FeatureRole::Owner,
            Target::Standalone => FeatureRole::Viewer,
            Target::ProjectWide => return require_project_read(action),
        };
        if permits(role, action, own) {
            return Ok(());
        }
        let needed = [
            FeatureRole::Commenter,
            FeatureRole::Editor,
            FeatureRole::Owner,
        ]
        .into_iter()
        .find(|&r| permits(r, action, own))
        .unwrap_or(FeatureRole::Commenter); // Only the author may edit a comment.
        Err(AccessDenied::RoleTooLow { needed })
    }

    pub fn require_for_id(
        &self,
        person: &Person,
        owner: Option<&str>,
        action: Action,
        own: bool,
    ) -> Result<(), AccessDenied> {
        if !self.ctx.is_hosted() {
            return Ok(());
        }
        let feature = owner.ok_or(AccessDenied::NotFound)?;
        self.require(person, &Target::Feature(feature.into()), action, own)
    }
}

fn require_project_read(action: Action) -> Result<(), AccessDenied> {
    match action {
        Action::SeeFeature
        | Action::ReadDocuments
        | Action::ReadHistory
        | Action::SeePresence
        | Action::SeeRoles
        | Action::ReadComments
        | Action::JoinChat => Ok(()),
        _ => Err(AccessDenied::ReadOnlyDocument),
    }
}

fn read_grants(
    records: &Records,
    id: &PersonId,
    groups: Option<&[String]>,
) -> anyhow::Result<Grants> {
    let groups = groups
        .map(serde_json::to_string)
        .transpose()
        .context("encode request groups")?;
    records.read(|conn| {
        let mut stmt = conn
            .prepare(
                "SELECT feature, role FROM role_grants WHERE person_id = ?1
             UNION ALL
             SELECT feature, role FROM group_grants WHERE group_name IN
               (SELECT value FROM json_each(COALESCE(?2,
                   (SELECT groups_json FROM people WHERE id = ?1), '[]')))",
            )
            .context("prepare effective feature grants")?;
        let mut rows = stmt
            .query(rusqlite::params![id.0, groups])
            .context("query feature grants")?;
        let mut grants = Grants::new();
        while let Some(row) = rows.next().context("read feature grant")? {
            let text: String = row.get(1)?;
            let role = match text.as_str() {
                "viewer" => FeatureRole::Viewer,
                "commenter" => FeatureRole::Commenter,
                "editor" => FeatureRole::Editor,
                "owner" => FeatureRole::Owner,
                _ => anyhow::bail!("unknown feature role"),
            };
            let current = grants.entry(row.get::<_, String>(0)?).or_insert(role);
            *current = (*current).max(role);
        }
        Ok::<_, anyhow::Error>(grants)
    })
}

//! The missing documents and brief bundles a team drafting session may write, and the write
//! scope of every team run.

use std::path::PathBuf;

use super::opening::plan_bundle;
use super::{address_run, AuthoringStart, StartError};
use crate::plan_session::scope::SessionScope;
use crate::planning::checklist::Offer;
use crate::planning::kinds::{plan_path, section_path};
use crate::planning::project::Project;

/// The maximum number of in-process drafting teammates.
pub const MAX_TEAMMATES: usize = 5;

/// A feature's currently offered team drafting run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftRun {
    /// The owning feature.
    pub feature: String,
    /// Whether this run drafts plans rather than sections.
    pub plans: bool,
    /// Missing documents, repository-relative, in reading order.
    pub documents: Vec<PathBuf>,
    /// Brief bundle directories of the missing plans; empty for sections.
    pub bundles: Vec<PathBuf>,
    /// The document count capped at `MAX_TEAMMATES`.
    pub teammates: usize,
}

/// Resolve a currently offered draft-all action and its individual document offers.
pub fn draft_run(project: &Project, offer_id: &str, feature: &str) -> Result<DraftRun, StartError> {
    if !matches!(offer_id, "draft-all-sections" | "draft-all-plans") {
        return Err(StartError::NotOffered(offer_id.into()));
    }
    let start = AuthoringStart::from_offer_id(offer_id, project, Some(feature))?;
    let plans = match start {
        AuthoringStart::Offer(Offer::DraftAllSections { .. }) => false,
        AuthoringStart::Offer(Offer::DraftAllPlans { .. }) => true,
        _ => return Err(StartError::NotOffered(offer_id.into())),
    };
    let feature_state = project
        .feature(feature)
        .ok_or_else(|| StartError::NotOffered(offer_id.into()))?;
    let offers = feature_state
        .checklist
        .primary
        .iter()
        .chain(&feature_state.checklist.secondary);
    let root = &project.tree.docs_root;
    let mut documents = Vec::new();
    let mut bundles = Vec::new();
    for offer in offers {
        match offer {
            Offer::WriteSection { number, .. } if !plans => {
                documents.push(section_path(feature, *number, root));
            }
            Offer::WritePlan { slug, .. } if plans => {
                documents.push(plan_path(Some(feature), slug, root));
                bundles.push(plan_bundle(feature, slug, root));
            }
            _ => {}
        }
    }
    Ok(DraftRun {
        feature: feature.into(),
        plans,
        teammates: documents.len().min(MAX_TEAMMATES),
        documents,
        bundles,
    })
}

/// The write scope of a team offer's session over `project`, `None` for an offer that runs no
/// team. The guidance writes it with the opening and brief, from the one snapshot they read, so
/// the opening never names a document the scope lacks.
pub fn team_scope(
    project: &Project,
    offer_id: &str,
    feature: &str,
) -> anyhow::Result<Option<SessionScope>> {
    if offer_id == Offer::AddressFindings.id() {
        let run = address_run(project, feature)?;
        return Ok(Some(SessionScope::address(
            run.documents,
            run.ledger,
            &project.tree.docs_root,
        )?));
    }
    if !matches!(offer_id, "draft-all-sections" | "draft-all-plans") {
        return Ok(None);
    }
    let run = draft_run(project, offer_id, feature)?;
    Ok(Some(SessionScope::team(
        run.documents,
        run.bundles,
        &project.tree.docs_root,
    )?))
}

#[cfg(test)]
pub(super) mod tests;

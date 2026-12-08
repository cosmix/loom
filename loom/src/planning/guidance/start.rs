//! Authoring entry points, their visible labels and model-selection classes.

use std::path::{Path, PathBuf};

use crate::planning::checklist::Offer;
use crate::planning::kinds::{is_feature_name, root_of};
use crate::planning::paths::check_relpath_syntax;
use crate::planning::project::Project;
use crate::planning::trace::gate::metaplan_settled;

mod error;
pub use error::StartError;

/// The action that starts an authoring session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthoringStart {
    /// Shape new work before confirming its size and name.
    Kickoff {
        /// Whether to begin with a standalone plan in mind.
        small: bool,
    },
    /// A feature checklist action.
    Offer(Offer),
    /// Refine a loaded document or an attached passage from it.
    Refine {
        /// The repository-relative document path.
        target: PathBuf,
        /// Whether the next message carries a selected passage.
        passage: bool,
    },
    /// Discuss changes to the knowledge base.
    Knowledge {
        /// An optional document providing context.
        open_file: Option<PathBuf>,
    },
    /// The user's opening message supplies the text and its parsed attachment paths.
    Message {
        /// Repository-relative attachments, in message order.
        paths: Vec<PathBuf>,
    },
    /// The opening message carries a findings chip over entries of the feature's ledger.
    Findings {
        /// The chosen entry ids, in chip order.
        ids: Vec<String>,
        /// The group, when the chosen scope is one.
        group: Option<String>,
    },
}

impl AuthoringStart {
    /// Convert an offer, refusing file moves and separate execution flows.
    pub fn from_offer(offer: &Offer) -> Result<AuthoringStart, StartError> {
        match offer {
            Offer::MoveIntoFeature { .. } => Err(StartError::FileMove(offer.id())),
            Offer::PressureTest { .. } | Offer::StartRun => {
                Err(StartError::NotAuthoring(offer.id()))
            }
            _ => Ok(Self::Offer(offer.clone())),
        }
    }

    /// Look up an offer in the requested feature or a loaded document relative to the docs root.
    /// `None` selects no feature checklist; offer ids are not unique across features.
    pub fn from_offer_id(
        id: &str,
        project: &Project,
        feature: Option<&str>,
    ) -> Result<AuthoringStart, StartError> {
        validate_feature(feature)?;
        match id {
            "kickoff" => return Ok(Self::Kickoff { small: false }),
            "kickoff-small" => return Ok(Self::Kickoff { small: true }),
            _ if id == Offer::PlanFollowUps.id() => return follow_up_start(project, feature, id),
            _ => {}
        }
        let checklist = feature.and_then(|name| project.feature(name));
        let offers = checklist.into_iter().flat_map(|feature| {
            feature
                .checklist
                .primary
                .iter()
                .chain(&feature.checklist.secondary)
        });
        if let Some(offer) = offers.chain(&project.moves).find(|offer| offer.id() == id) {
            let gated = matches!(offer, Offer::WritePlan { .. } | Offer::DraftAllPlans { .. });
            let settled = match checklist {
                Some(feature) => metaplan_settled(feature),
                None => false,
            };
            if gated && !settled {
                return Err(StartError::MetaplanUnsettled);
            }
            return Self::from_offer(offer);
        }
        document_start(id, project).ok_or_else(|| StartError::NotOffered(id.into()))
    }

    /// Validate the requested scope and prevent a start from crossing feature boundaries.
    pub(super) fn feature<'a>(
        &self,
        requested: Option<&'a str>,
    ) -> Result<Option<&'a str>, StartError> {
        validate_feature(requested)?;
        if matches!(self, Self::Kickoff { .. }) {
            return Ok(None);
        }
        if let Self::Offer(offer) = self {
            Self::from_offer(offer)?;
            let selected = requested.ok_or(StartError::FeatureRequired)?;
            if offer.feature().is_some_and(|owner| owner != selected) {
                return Err(StartError::FeatureMismatch(offer.id()));
            }
        }
        Ok(requested)
    }

    /// The action label displayed on the opening message.
    pub fn label(&self) -> String {
        match self {
            Self::Kickoff { small: false } => "New feature".into(),
            Self::Kickoff { small: true } => "New standalone plan".into(),
            Self::Offer(offer) => offer.label(),
            Self::Refine { target, .. } => format!("Refine {}", target.display()),
            Self::Knowledge {
                open_file: Some(path),
            } => {
                format!(
                    "Change the knowledge base, starting from {}",
                    path.display()
                )
            }
            Self::Knowledge { open_file: None } => "Change the knowledge base".into(),
            Self::Message { .. } => "New chat".into(),
            Self::Findings {
                group: Some(group), ..
            } => format!("Findings in {group}"),
            Self::Findings { ids, .. } => match ids.as_slice() {
                [id] => format!("Finding {id}"),
                ids => format!("{} findings", ids.len()),
            },
        }
    }
}

/// Whether Plan follow-ups can start in `feature`: the feature has its metaplan.
pub fn follow_ups_open(project: &Project, feature: &str) -> bool {
    project
        .feature(feature)
        .is_some_and(|feature| !feature.metaplans.is_empty())
}

/// Plan follow-ups for a feature that has its metaplan, done or not; the checklist offers it
/// only once every plan is done, so it is not looked up there.
fn follow_up_start(
    project: &Project,
    feature: Option<&str>,
    id: &str,
) -> Result<AuthoringStart, StartError> {
    let feature = feature.ok_or(StartError::FeatureRequired)?;
    if follow_ups_open(project, feature) {
        Ok(AuthoringStart::Offer(Offer::PlanFollowUps))
    } else {
        Err(StartError::NotOffered(id.into()))
    }
}

fn validate_feature(feature: Option<&str>) -> Result<(), StartError> {
    if let Some(name) = feature.filter(|name| !is_feature_name(name)) {
        return Err(StartError::InvalidTarget(name.into()));
    }
    Ok(())
}

fn document_start(id: &str, project: &Project) -> Option<AuthoringStart> {
    if id == "knowledge" {
        return Some(AuthoringStart::Knowledge { open_file: None });
    }
    let (kind, raw) = id.split_once(':')?;
    if !matches!(kind, "refine" | "refine-passage" | "knowledge") {
        return None;
    }
    let target = check_relpath_syntax(raw, &project.tree.docs_root).ok()?;
    if !project.docs.contains_key(&target) {
        return None;
    }
    Some(match kind {
        "knowledge" => AuthoringStart::Knowledge {
            open_file: Some(target),
        },
        _ => AuthoringStart::Refine {
            target,
            passage: kind == "refine-passage",
        },
    })
}

/// Which authoring model and effort pair a start uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepClass {
    /// Product vision, sections and general discussion.
    Spec,
    /// Metaplans and execution plans.
    Plan,
}

/// Whether the repo-relative `path` lies on the `shelf` (`product`, `plans`) of the docs root
/// it starts with. A start carries paths without the project's root, and the first component
/// of a path that passed `check_relpath_syntax` is that root.
fn on_shelf(path: &Path, shelf: &str) -> bool {
    root_of(path).is_some_and(|root| path.starts_with(root.path().join(shelf)))
}

/// Classify starts by the step, document, or first message attachment.
pub fn step_class(start: &AuthoringStart) -> StepClass {
    match start {
        AuthoringStart::Offer(offer) => match offer {
            Offer::StartVision { .. }
            | Offer::FixVisionTable { .. }
            | Offer::AddSectionToVision { .. }
            | Offer::WriteSection { .. }
            | Offer::DraftAllSections { .. } => StepClass::Spec,
            _ => StepClass::Plan,
        },
        AuthoringStart::Refine { target, .. } => {
            if on_shelf(target, "product") {
                StepClass::Spec
            } else {
                StepClass::Plan
            }
        }
        AuthoringStart::Message { paths } => {
            if paths.first().is_some_and(|path| on_shelf(path, "plans")) {
                StepClass::Plan
            } else {
                StepClass::Spec
            }
        }
        AuthoringStart::Kickoff { .. }
        | AuthoringStart::Knowledge { .. }
        | AuthoringStart::Findings { .. } => StepClass::Spec,
    }
}

#[cfg(test)]
mod follow_up_contract_tests;
#[cfg(test)]
mod gate_contract_tests;
#[cfg(test)]
mod tests;

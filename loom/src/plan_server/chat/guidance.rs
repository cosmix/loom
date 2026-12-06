//! The guidance provider and owner validation for authoring chats.

#[cfg(test)]
use std::os::fd::AsRawFd;
#[cfg(test)]
use std::path::Path;

use anyhow::{ensure, Result};

#[cfg(test)]
use crate::fs::safe_fs::{
    safe_create_dir_all_in_workdir, safe_open_dirfd, safe_write_with_mode_in_workdir,
};
use crate::plan_server::context::PlanContext;
use crate::plan_session::bridge::LaunchGuidance;
use crate::plan_session::kind::SessionDir;
#[cfg(test)]
use crate::planning::guidance::CLOSING_MESSAGE;
use crate::planning::kinds::is_feature_name;
#[cfg(test)]
use crate::planning::kinds::{plans_dir, product_dir, vision_path};
#[cfg(test)]
use crate::planning::project::Feature;
use crate::planning::project::Project;

#[cfg(test)]
const BRIEF: &str = "You are a planning session started by `loom plan`. Write only under doc/. Ask in plain text, never with a question tool.";
#[cfg(test)]
const PLUGIN: &str =
    r#"{"name": "loom-plan", "version": "0.0.0", "description": "loom plan session"}"#;

/// Supplies launch files and messages without coupling guidance to the bridge.
pub trait GuidanceProvider: Send + Sync {
    /// Prepare a private brief and opening for an authoring session.
    /// `feature` selects the checklist containing the offer id.
    fn authoring(
        &self,
        ctx: &PlanContext,
        dir: &SessionDir,
        offer: Option<&str>,
        first_message: Option<&str>,
        feature: Option<&str>,
    ) -> Result<LaunchGuidance>;

    /// The instruction sent when the session is asked to finish.
    fn closing_message(&self) -> String;
}

/// Fixed launch files and opening for any offer id; it accepts every id it is given.
#[cfg(test)]
pub struct FixedGuidance;

#[cfg(test)]
impl GuidanceProvider for FixedGuidance {
    fn authoring(
        &self,
        ctx: &PlanContext,
        dir: &SessionDir,
        offer: Option<&str>,
        first_message: Option<&str>,
        feature: Option<&str>,
    ) -> Result<LaunchGuidance> {
        let project = ctx.project();
        validate_feature(&project, feature)?;
        let feature = match feature {
            Some(name) => project.feature(name),
            None => session_feature(&project, offer),
        };
        let brief = session_brief(&project, feature);
        let opening_message = opening(feature, offer, first_message);
        drop(project);
        let fd = safe_open_dirfd(dir.path())?;
        safe_write_with_mode_in_workdir(
            fd.as_raw_fd(),
            Path::new("brief.md"),
            brief.as_bytes(),
            0o600,
        )?;
        safe_create_dir_all_in_workdir(fd.as_raw_fd(), Path::new("plugin/.claude-plugin"), 0o700)?;
        safe_write_with_mode_in_workdir(
            fd.as_raw_fd(),
            Path::new("plugin/.claude-plugin/plugin.json"),
            PLUGIN.as_bytes(),
            0o600,
        )?;
        Ok(LaunchGuidance {
            brief_path: dir.brief(),
            plugin_dir: dir.plugin(),
            opening_message,
            model: "opus".to_owned(),
            effort: "medium".to_owned(),
            display_name: "loom plan: chat".to_owned(),
            opening_on_argv: false,
        })
    }

    fn closing_message(&self) -> String {
        CLOSING_MESSAGE.to_owned()
    }
}

/// Reject malformed or unknown feature selections before rendering guidance.
pub(crate) fn validate_feature(project: &Project, feature: Option<&str>) -> Result<()> {
    if let Some(name) = feature {
        ensure!(is_feature_name(name), "invalid feature name: {name}");
        ensure!(project.feature(name).is_some(), "unknown feature: {name}");
    }
    Ok(())
}

/// Reject a plan the project does not list as standalone, and a chat named for both a feature
/// and a plan. A listed slug came from a file name, so it needs no shape check of its own.
pub(crate) fn validate_plan(
    project: &Project,
    feature: Option<&str>,
    plan: Option<&str>,
) -> Result<()> {
    if let Some(name) = plan {
        ensure!(
            feature.is_none(),
            "a chat belongs to a feature or a plan, not both"
        );
        let known = project.standalone.iter().any(|slug| slug == name);
        ensure!(known, "unknown plan: {name}");
    }
    Ok(())
}

#[cfg(test)]
fn offers_step(feature: &Feature, offer: &str) -> bool {
    feature
        .checklist
        .primary
        .iter()
        .chain(&feature.checklist.secondary)
        .any(|candidate| candidate.id() == offer)
}

#[cfg(test)]
fn session_feature<'a>(project: &'a Project, offer: Option<&str>) -> Option<&'a Feature> {
    if let Some(offer) = offer {
        let mut features = project
            .features
            .iter()
            .filter(|feature| offers_step(feature, offer));
        let first = features.next();
        if features.next().is_some() {
            return None;
        }
        if first.is_some() {
            return first;
        }
    }
    (project.features.len() == 1).then(|| &project.features[0])
}

#[cfg(test)]
fn session_brief(project: &Project, selected: Option<&Feature>) -> String {
    let features: Vec<_> = selected
        .into_iter()
        .chain(project.features.iter().filter(|_| selected.is_none()))
        .collect();
    if features.is_empty() {
        return BRIEF.to_owned();
    }
    let mut brief = BRIEF.to_owned();
    for feature in features {
        brief.push_str(&format!(
            "\nFeature \"{}\": vision {}; product sections under {}; metaplans and plans under {}.",
            feature.name,
            vision_path(&feature.name, &crate::fs::docs_root::DocsRoot::default()).display(),
            product_dir(&feature.name, &crate::fs::docs_root::DocsRoot::default()).display(),
            plans_dir(
                Some(&feature.name),
                &crate::fs::docs_root::DocsRoot::default()
            )
            .display(),
        ));
    }
    if selected.is_none() {
        brief.push_str("\nAsk which feature to work on before editing feature documents.");
    }
    brief
}

#[cfg(test)]
fn opening(feature: Option<&Feature>, offer: Option<&str>, first_message: Option<&str>) -> String {
    // Preserve a delivered message verbatim; blank input still needs a usable opening.
    if let Some(text) = first_message.filter(|text| !text.trim().is_empty()) {
        return text.to_owned();
    }
    let target = feature
        .map(|feature| format!(" for feature \"{}\"", feature.name))
        .unwrap_or_default();
    match offer {
        Some(id) => format!("Start the step \"{id}\"{target}."),
        None => format!("Start a planning session{target}."),
    }
}

#[cfg(test)]
mod tests;

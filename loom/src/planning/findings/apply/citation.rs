//! Checking what a closure cites.

use std::path::{Component, Path};

use super::{ApplyContext, Citation, GoneCitation, PathCitation, PlanCitation};
use crate::planning::findings::Finding;
use crate::planning::run_review::reference_location;

/// A repository-relative path of plain components, in a form a status line can carry.
pub(in crate::planning::findings) fn plain_relative(path: &str) -> bool {
    let rest = path.trim_start_matches("./");
    reference_location(path) == Some((path, None))
        && !rest.is_empty()
        && Path::new(rest)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

/// The text of a citation the server can vouch for.
pub(super) fn cite(
    finding: &Finding,
    citation: &Citation,
    ctx: &ApplyContext<'_>,
) -> Result<String, &'static str> {
    match citation {
        Citation::Path(PathCitation { path, line }) => {
            if !plain_relative(path) {
                return Err("unsafe citation path");
            }
            if !(ctx.path_exists)(path, *line) {
                return Err("missing citation path");
            }
            Ok(line.map_or_else(|| path.clone(), |line| format!("{path}:{line}")))
        }
        Citation::Plan(PlanCitation { plan, stage }) => {
            if !(ctx.plan_exists)(plan, stage.as_deref()) {
                return Err("missing plan or stage");
            }
            Ok(match stage {
                Some(stage) => format!("{plan} › {stage}"),
                None => plan.clone(),
            })
        }
        Citation::Gone(GoneCitation { gone }) => {
            let own = finding.where_.as_deref().and_then(reference_location);
            let own = own.map(|(path, _)| path.trim_start_matches("./"));
            if own != Some(gone.trim_start_matches("./")) {
                return Err("the gone citation is not the entry's own Where path");
            }
            if !plain_relative(gone) {
                return Err("unsafe citation path");
            }
            if (ctx.path_exists)(gone, None) || (ctx.blocked)(gone) {
                return Err("the cited path still exists");
            }
            Ok(format!("{gone} no longer exists"))
        }
    }
}

//! Operator-facing text for a hold: the one-line alert, the accept command
//! and the commands that restore the accepted tip.

use anyhow::Result;
use std::fmt;
use std::path::Path;

use super::{abbrev, target_key, Hold, HoldReason};
use crate::git::branch::{branch_ref, current_branch};

/// Paths a reason names before "and N more".
const SHOWN_PATHS: usize = 3;

impl fmt::Display for HoldReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFastForward => f.write_str("not a fast-forward"),
            Self::ControlPaths { paths } => write!(f, "touches {}", path_list(paths)),
            Self::Unattested { from, to, paths } if paths.is_empty() => write!(
                f,
                "unattested move {}..{} (commits with no net path change)",
                short(from),
                short(to)
            ),
            Self::Unattested { from, to, paths } => write!(
                f,
                "unattested move {}..{} touching {}",
                short(from),
                short(to),
                path_list(paths)
            ),
            Self::StageWork { branches } => write!(f, "carries work of {}", branches.join(", ")),
            Self::Unevaluable { error } => write!(f, "could not evaluate: {error}"),
        }
    }
}

/// An object id cut by [`abbrev`]; "unknown" for the empty id of a hold
/// built from an unreadable record or tip.
pub(crate) fn short(id: &str) -> &str {
    if id.is_empty() {
        "unknown"
    } else {
        abbrev(id)
    }
}

/// At most [`SHOWN_PATHS`] paths, control characters escaped so a path
/// cannot break the line, then "and N more".
fn path_list(paths: &[String]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(SHOWN_PATHS)
        .map(|path| path.escape_debug().to_string())
        .collect();
    match paths.len().saturating_sub(SHOWN_PATHS) {
        0 => shown.join(", "),
        rest => format!("{} and {rest} more", shown.join(", ")),
    }
}

/// One line for status views and logs: what moved, why it is held, and
/// where to review it.
pub fn hold_alert(target: &str, hold: &Hold) -> String {
    let target = target_key(target);
    let reasons: Vec<String> = hold.reasons.iter().map(ToString::to_string).collect();
    format!(
        "Target {target} held: moved outside loom {}→{} ({}). Merges into {target} wait. \
         Review: loom target status",
        short(&hold.accepted),
        short(&hold.observed),
        reasons.join("; ")
    )
}

/// The command that accepts the held tip of `target`; the CLI resolves the
/// target itself.
pub fn accept_command(_target: &str, hold: &Hold) -> String {
    format!("loom target accept --to {}", hold.observed)
}

/// The commands that put `target` back at the accepted tip: `update-ref`
/// guarded by the observed tip, plus a `read-tree` that moves the files of
/// the checkout at `repo_root` back when the target is checked out there.
pub fn restore_commands(repo_root: &Path, target: &str, hold: &Hold) -> Result<Vec<String>> {
    let (accepted, observed) = (&hold.accepted, &hold.observed);
    let key = target_key(target);
    let mut commands = vec![format!(
        "git update-ref {} {accepted} {observed}",
        branch_ref(key)
    )];
    if current_branch(repo_root)? == key {
        commands.push(format!(
            "git read-tree -m -u {observed} {accepted}  # run in {}",
            repo_root.display()
        ));
    }
    Ok(commands)
}

//! A hook's settings source decides how to report incomplete verification.
//! A known writable path refuses in either source.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::walk::Walk;
use super::{resolved, HookDocument, HookFindings, WritableRoots, PATH_ADVICE};
use crate::fs::permissions::constants::LOOM_HOOKS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookTrust {
    Operator,
    Repository,
}

pub(super) fn record_hook(
    findings: &mut HookFindings,
    document: &HookDocument,
    event: &str,
    walk: Walk,
    roots: &WritableRoots,
    repo: &Path,
) {
    let origin = format!("hook `{event}` in {}", document.label);
    // Proven reasons supply their own remedy. Naming a literal executable
    // does not change which project a working-directory resolver reads.
    for reason in walk.proven {
        findings
            .refusals
            .push(format!("{origin} cannot be verified: {reason}."));
    }
    match document.trust {
        HookTrust::Repository => findings.refusals.extend(
            walk.unverified
                .into_iter()
                .map(|reason| format!("{origin} cannot be verified: {reason}. {PATH_ADVICE}.")),
        ),
        HookTrust::Operator => {
            if let Some(reason) = walk.unverified.first() {
                findings.warnings.push(format!(
                    "{origin} runs a command loom cannot verify ({reason}); loom runs it as written. \
                     It runs unsandboxed in every session, so anything it executes from the checkout \
                     is code a session could have written. Remove it or keep it knowingly."
                ));
            }
        }
    }
    for target in walk.targets {
        let target = resolved(&target);
        let hook = format!("{origin} runs {}", target.display());
        if let Some(root) = roots.containing(&target) {
            findings.refusals.push(refusal(&hook, &target, repo, root));
        } else if let Some(links) = extra_links(&target) {
            findings.warnings.push(format!(
                "{hook}, which has {links} hard links: another link can change it. \
                 Replace it with a single-link copy."
            ));
        }
    }
}

/// The refusal for a hook running `target` under the writable `root`; a loom
/// script inside the repository gets the `R/loom-hooks/**` wording.
fn refusal(hook: &str, target: &Path, repo: &Path, root: &Path) -> String {
    if is_loom_script(target) && target.starts_with(repo) {
        format!(
            "loom {hook}, inside the repository: stages write the repository by design, so \
             the hook would run session-written code unsandboxed. Register the installed copy \
             under {} instead.",
            crate::assets::install::claude_hooks_dir_text()
        )
    } else {
        format!(
            "{hook}, under the session-writable root {}: a session could replace it, and hooks \
             run unsandboxed in every session. Move it outside every writable root.",
            root.display()
        )
    }
}

/// Whether `path` is named like one of loom's own hook scripts.
fn is_loom_script(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| LOOM_HOOKS.iter().any(|(script, _)| *script == name))
}

/// The hard-link count of a regular file the operator owns and that has more
/// than one. A file owned by someone else cannot be changed through any of
/// its links, so its link count says nothing.
fn extra_links(path: &Path) -> Option<u64> {
    let metadata = std::fs::metadata(path).ok()?;
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let operator = unsafe { libc::getuid() };
    let linked = metadata.is_file() && metadata.uid() == operator && metadata.nlink() > 1;
    linked.then(|| metadata.nlink())
}

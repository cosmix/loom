//! Layer 1 of a planning session: the `sandbox` object of its settings.
//!
//! The project's existing sensitive files (`fs::sensitive`), the user's extra
//! ones included, join `denyRead` here, so that `cat .env` in Bash fails; the file tools are judged by name,
//! live, by the guard. They are not part of [`read_denies`]: the guard
//! recomputes that on every tool call, and the list takes a walk of the project.
//!
//! Not covered: a file created after the launch, a file the walk skips or does
//! not reach within its bounds, and every file when `plan.sandbox` is off,
//! which drops this layer.

use std::path::Path;

use anyhow::Result;
use serde_json::{json, Value};

use super::{filesystem, read_denies, Build};
use crate::fs::sensitive::{sensitive_files, LinkReach, SensitiveFiles};

/// The `sandbox` object: the full OS-sandbox block, or `{"enabled": false}` alone when
/// `plan.sandbox` is off (the filesystem and network blocks would be dead config).
pub(super) fn sandbox_layer(build: &Build<'_>) -> Result<Value> {
    let inputs = build.inputs;
    if !inputs.sandbox {
        return Ok(json!({ "enabled": false }));
    }
    let (deny_write, allow_write) = filesystem::write_lists(build)?;
    let session = inputs.session_dir.path();
    let reads = read_denies(
        inputs.home,
        inputs.project_root,
        &inputs.runtime.dir,
        session,
    )?;
    let mut deny_read = reads.denied;
    deny_read.extend(sensitive_denies(inputs.project_root));
    let mut allow_read = reads.carve_outs;
    if let Some(own) = &build.own {
        allow_read.push(filesystem::text(own)?);
    }
    Ok(json!({
        "enabled": true,
        "failIfUnavailable": true,
        "autoAllowBashIfSandboxed": false,
        "allowUnsandboxedCommands": false,
        "network": { "strictAllowlist": true },
        "credentials": crate::process::sign_in::credential_denies(),
        "filesystem": {
            "denyWrite": deny_write,
            "allowWrite": allow_write,
            "denyRead": deny_read,
            "allowRead": allow_read,
        },
    }))
}

/// The `denyRead` entries of the existing sensitive files of the project at
/// `root`, and of what an absolute extra entry names elsewhere; a directory the
/// user closed as a whole is one entry. Only existing files are listed: an absent `denyRead` path mounts
/// nothing (the placeholder bubblewrap leaves on the host is a `denyWrite`
/// matter), so naming a file ahead of its creation would not close it.
fn sensitive_denies(root: &Path) -> Vec<String> {
    let policy = SensitiveFiles::load();
    sensitive_files(root, &policy, LinkReach::Anywhere)
        .into_iter()
        .filter_map(|file| {
            let entry = file.to_str().and_then(literal_entry);
            if entry.is_none() {
                tracing::warn!(
                    "{file:?} stays readable from Bash: the sandbox settings cannot name it"
                );
            }
            entry
        })
        .collect()
}

/// The `denyRead` entry naming exactly `path`. The sandbox reads an entry
/// holding `*`, `?`, `[` or `]` as a glob, in which `[[]` matches a literal
/// `[` and a `]` outside a class is literal. `*` and `?` have no literal
/// spelling there.
fn literal_entry(path: &str) -> Option<String> {
    (!path.contains(['*', '?'])).then(|| path.replace('[', "[[]"))
}

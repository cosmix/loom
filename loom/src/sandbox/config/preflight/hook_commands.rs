//! Check 5 of plan section 12 and the `R/loom-hooks/**` rule of section 11:
//! user and project hooks run unsandboxed in every session.
//!
//! The bounded shell walk follows known wrappers and inline shell strings.
//! Writable targets, arguments and environment values refuse preflight in
//! either document, as do programs that choose what to run from a potentially
//! writable working directory. Incomplete verification refuses repository
//! hooks and warns for operator hooks. The scan is incomplete: it does not read
//! plugin hooks, MCP launchers, `statusLine`, `apiKeyHelper` or managed settings.

use serde_json::Value;
use std::path::{Path, PathBuf};

use super::{resolved, WritableRoots};

mod cd_state;
mod compound;
mod paths;
mod session_cwd;
mod trust;
mod walk;

pub(crate) use trust::HookTrust;

const PATH_ADVICE: &str =
    "Use a literal executable and script path or move the logic into a protected script";

/// A settings document whose `hooks` block Claude Code runs, and the label
/// findings name it by.
pub(crate) struct HookDocument {
    pub label: String,
    pub settings: Value,
    pub trust: HookTrust,
}

/// What `scan_hook_registrations` reads.
pub(crate) struct HookScan<'a> {
    pub documents: &'a [HookDocument],
    pub repo_root: &'a Path,
    pub home: Option<&'a Path>,
    /// The PATH a bare program name resolves through; hooks inherit the
    /// session's own.
    pub path: &'a [PathBuf],
    pub writable_roots: &'a [PathBuf],
    /// Root containing the session's starting directory, when known.
    pub session_cwd_root: Option<&'a Path>,
}

/// Refusals, and warnings that do not refuse.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct HookFindings {
    pub refusals: Vec<String>,
    pub warnings: Vec<String>,
}

/// The two documents whose hooks every loom session runs: `R/.claude/settings.json`
/// and `~/.claude/settings.json`. Skip absent or unparseable documents. Revisit
/// the local scope if a session adds it to its setting sources.
pub(crate) fn hook_documents(repo_root: &Path, home: Option<&Path>) -> Vec<HookDocument> {
    std::iter::once((repo_root, HookTrust::Repository))
        .chain(home.map(|home| (home, HookTrust::Operator)))
        .filter_map(|(base, trust)| {
            let path = base.join(".claude/settings.json");
            let settings = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
            Some(HookDocument {
                label: path.display().to_string(),
                settings,
                trust,
            })
        })
        .collect()
}

/// Check 5 and the `R/loom-hooks/**` rule over every registration in
/// `scan.documents`, plus a warning for a hook file with more than one hard
/// link.
pub(crate) fn scan_hook_registrations(scan: &HookScan<'_>) -> HookFindings {
    let roots = WritableRoots::new(scan.writable_roots);
    let repo = resolved(scan.repo_root);
    let mut findings = HookFindings::default();
    for document in scan.documents {
        for (event, command) in hook_commands(&document.settings) {
            let walk = walk::command_targets(&command, scan, &roots);
            trust::record_hook(&mut findings, document, &event, walk, &roots, &repo);
        }
    }
    findings
}

/// Every `(event, command)` pair in a settings document's `hooks` block;
/// malformed entries are skipped. Delegates the walk to
/// `fs::permissions::flatten_hook_triples`, dropping the matcher this scan
/// does not need.
fn hook_commands(settings: &Value) -> Vec<(String, String)> {
    let Some(hooks) = settings.get("hooks") else {
        return Vec::new();
    };
    crate::fs::permissions::flatten_hook_triples(hooks)
        .into_iter()
        .map(|(event, _matcher, command)| (event, command))
        .collect()
}

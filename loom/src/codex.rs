//! Shared Codex binary resolution utilities.

use anyhow::{bail, Result};
use std::path::PathBuf;

/// Codex model for implementation, integration tests, boilerplate, scaffolding and simple unit tests (sonnet's peer tier).
pub const CODEX_IMPLEMENTER_MODEL_TERRA: &str = "gpt-6.1-terra";

/// Codex model for a substantial well-specified unit (about 4 to 6 file-sized changes) or a terra unit that failed once.
pub const CODEX_IMPLEMENTER_MODEL_SOL: &str = "gpt-6.2-sol";

/// Codex model used only when the user or the plan asks, like [`CODEX_IMPLEMENTER_MODEL_LUNA`].
pub const CODEX_IMPLEMENTER_MODEL_ASTRA: &str = "gpt-6.3-astra";

/// Codex model used only when the user or the plan asks.
pub const CODEX_IMPLEMENTER_MODEL_LUNA: &str = "gpt-6-luna";

/// Reasoning effort used for Codex implementation runs.
pub const CODEX_IMPLEMENTER_EFFORT: &str = "high";

/// Codex models supported by native workers and `loom pressure`. Ids follow
/// `gpt-<version>-<family>`, and `loom pressure` falls back within a family
/// when the account cannot use the requested model (see
/// [`codex_model_candidates`]); tiers never mix. Each family currently has one
/// member, so the fallback chain is the requested id alone until a second
/// version of a family is listed. An id of a listed family whose version is
/// not newer than the family's newest member is read as that member (see
/// [`resolve_codex_model`]).
pub const CODEX_MODELS: &[&str] = &[
    "gpt-6.3-astra",
    "gpt-6.2-sol",
    "gpt-6.1-terra",
    "gpt-6-luna",
];

/// Codex model the pressure run defaults to.
pub const DEFAULT_PRESSURE_CODEX_MODEL: &str = "gpt-6.2-sol";

/// The models `loom pressure` tries, in order, for a requested codex model:
/// the requested one first, then the rest of its family from
/// [`CODEX_MODELS`] — newer versions ascending (nearest newer first), then
/// older versions descending (nearest older first). A newly announced model
/// is often not yet enabled for every account, so its siblings stand in for
/// it. An id outside [`CODEX_MODELS`] gets no fallbacks.
pub fn codex_model_candidates(requested: &str) -> Vec<&str> {
    candidates_in(CODEX_MODELS, requested)
}

/// The [`CODEX_MODELS`] entry a configured or requested id stands for: the id
/// itself when listed, else the newest listed member of its family when the
/// id's version is not newer than that member (a superseded id). `None` for an
/// unknown family, a malformed id, or a version newer than every listed member.
pub fn resolve_codex_model(id: &str) -> Option<&'static str> {
    resolve_in(CODEX_MODELS, id)
}

/// [`resolve_codex_model`] against an explicit model list, so the rules stay
/// testable with multi-member families.
fn resolve_in<'a>(models: &[&'a str], id: &str) -> Option<&'a str> {
    if let Some(&listed) = models.iter().find(|&&m| m == id) {
        return Some(listed);
    }
    let (version, family) = parse_codex_model(id)?;
    let (newest_version, newest) = family_members(models, family)
        .into_iter()
        .max_by(|a, b| compare_versions(&a.0, &b.0))?;
    compare_versions(&version, &newest_version)
        .is_le()
        .then_some(newest)
}

/// [`codex_model_candidates`] against an explicit model list, so the ordering
/// rules stay testable while [`CODEX_MODELS`] has no multi-member family.
fn candidates_in<'a>(models: &[&'a str], requested: &'a str) -> Vec<&'a str> {
    let Some((version, family)) = parse_codex_model(requested) else {
        return vec![requested];
    };
    if !models.contains(&requested) {
        return vec![requested];
    }
    let (mut newer, mut older): (Vec<_>, Vec<_>) = family_members(models, family)
        .into_iter()
        .filter(|(member, _)| compare_versions(member, &version).is_ne())
        .partition(|(member, _)| compare_versions(member, &version).is_gt());
    newer.sort_by(|a, b| compare_versions(&a.0, &b.0));
    older.sort_by(|a, b| compare_versions(&b.0, &a.0));
    std::iter::once(requested)
        .chain(newer.into_iter().chain(older).map(|(_, id)| id))
        .collect()
}

/// Every entry of `models` in `family`, paired with its parsed version, so
/// [`candidates_in`] can order siblings without reparsing.
fn family_members<'a>(models: &[&'a str], family: &str) -> Vec<(Vec<u32>, &'a str)> {
    models
        .iter()
        .filter_map(|&id| parse_codex_model(id).map(|(version, fam)| (version, fam, id)))
        .filter(|(_, fam, _)| *fam == family)
        .map(|(version, _, id)| (version, id))
        .collect()
}

/// Split `gpt-<version>-<family>` into its dotted numeric version segments
/// and its family. `None` for an id outside that shape, which then never
/// gains fallbacks.
fn parse_codex_model(id: &str) -> Option<(Vec<u32>, &str)> {
    let (version, family) = id.strip_prefix("gpt-")?.split_once('-')?;
    if family.is_empty() {
        return None;
    }
    let segments = version
        .split('.')
        .map(|segment| segment.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    Some((segments, family))
}

/// Compare dotted versions segment-wise, a missing segment counting as 0, so
/// `6 < 6.1`, `5.6 < 6` and `6 == 6.0` — the order the fallback chain needs.
fn compare_versions(a: &[u32], b: &[u32]) -> std::cmp::Ordering {
    let segment = |v: &[u32], i: usize| v.get(i).copied().unwrap_or(0);
    (0..a.len().max(b.len()))
        .map(|i| segment(a, i).cmp(&segment(b, i)))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}

/// Reasoning efforts the Codex CLI accepts, cheapest first. `loom pressure`
/// validates `--codex-effort` and `pressure.codex_effort` against this list
/// because the value reaches the command line as
/// `-c model_reasoning_effort=<value>`.
pub const CODEX_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh"];

/// Codex reasoning effort the pressure run defaults to.
pub const DEFAULT_PRESSURE_CODEX_EFFORT: &str = "high";

/// Domains the native worker proxy allows for Codex authentication and requests.
pub const CODEX_SANDBOX_DOMAINS: [&str; 4] = [
    "chatgpt.com",
    "*.chatgpt.com",
    "api.openai.com",
    "auth.openai.com",
];

/// The fixed install locations [`find_codex_path`] checks after `PATH` and the home directory;
/// neither `PATH` nor `HOME` can hide a codex installed here.
pub(crate) const SYSTEM_CODEX_PATHS: [&str; 2] =
    ["/usr/local/bin/codex", "/opt/homebrew/bin/codex"];

/// The Codex executable the native worker lifecycle fixture runs, answered by
/// [`find_codex_path`] in place of a `PATH` search. Process-wide: set only from
/// `#[serial]` tests, which restore it.
#[cfg(all(test, target_os = "macos"))]
pub(crate) static TEST_CODEX_PATH: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Find the absolute path to the codex binary.
///
/// Mirrors [`crate::claude::find_claude_path`]: try `which::which` first (uses
/// the current PATH), then fall back to a fixed list of common install
/// locations. Spawned terminals/children may not inherit the parent's PATH, so
/// resolve eagerly. The candidate list differs from claude's because codex is
/// typically installed via bun/npm rather than the Claude Code installer.
pub fn find_codex_path() -> Result<PathBuf> {
    #[cfg(all(test, target_os = "macos"))]
    if let Some(path) = TEST_CODEX_PATH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
    {
        return Ok(path);
    }
    // First try which::which (uses current PATH)
    if let Ok(path) = which::which("codex") {
        return Ok(path);
    }

    // Common installation locations for the codex CLI.
    let candidates = [
        dirs::home_dir().map(|h| h.join(".bun/bin/codex")),
        dirs::home_dir().map(|h| h.join(".local/bin/codex")),
        dirs::home_dir().map(|h| h.join(".npm-global/bin/codex")),
        dirs::home_dir().map(|h| h.join(".cargo/bin/codex")),
        Some(PathBuf::from(SYSTEM_CODEX_PATHS[0])),
        Some(PathBuf::from(SYSTEM_CODEX_PATHS[1])),
    ];

    for candidate in candidates.into_iter().flatten() {
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    bail!("codex binary not found in PATH or common locations. Checked: ~/.bun/bin/codex, ~/.local/bin/codex, ~/.npm-global/bin/codex, ~/.cargo/bin/codex, /usr/local/bin/codex, /opt/homebrew/bin/codex")
}

const CODEX_CLI_MISSING: &str = "codex CLI not found in PATH or common install locations";

#[path = "codex_backend.rs"]
mod backend;
pub mod limits;
pub use backend::{codex_lane, CodexLane};

#[cfg(test)]
#[path = "codex_tests.rs"]
mod tests;

#[cfg(test)]
mod limits_contract_tests;

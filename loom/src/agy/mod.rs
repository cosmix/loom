//! agy (Google Antigravity CLI): models, path lookup, lane verdict, loom-owned
//! login and private run homes, launch descriptions and the confined one-shot runner.

use std::path::PathBuf;

use anyhow::{bail, Result};

pub mod home;
pub(crate) mod lane;
pub mod launch;
pub mod print;

pub use lane::{agy_lane, AgyLane};

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;

#[cfg(test)]
mod contract_tests;

/// Gemini helium model family, run at effort low through xhigh.
pub const AGY_MODEL_HELIUM: &str = "gemini-helium";
/// Gemini 4 neon model family, run at effort low through xhigh.
pub const AGY_MODEL_NEON: &str = "gemini-4-neon";
/// Gemini 4 carbon model family, run at effort low through high.
pub const AGY_MODEL_CARBON: &str = "gemini-4-carbon";
/// The model families loom uses, in the order agy lists them.
pub const AGY_MODELS: &[&str] = &[AGY_MODEL_HELIUM, AGY_MODEL_NEON, AGY_MODEL_CARBON];
/// Effort levels a model family accepts.
pub const AGY_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh"];
/// Effort an implementation unit runs at.
pub const AGY_IMPLEMENTER_EFFORT: &str = "high";
/// Effort a substantial or retried implementation unit runs at.
pub const AGY_SUBSTANTIAL_EFFORT: &str = "medium";
/// Model the pressure review defaults to.
pub const DEFAULT_PRESSURE_AGY_MODEL: &str = AGY_MODEL_CARBON;
/// Effort the pressure review defaults to.
pub const DEFAULT_PRESSURE_AGY_EFFORT: &str = "high";
/// Hosts an agy model call needs through the boundary's proxy allowlist.
pub const AGY_SANDBOX_DOMAINS: [&str; 3] = [
    "daily-cloudcode-pa.googleapis.com",
    "www.googleapis.com",
    "oauth2.googleapis.com",
];
/// Reason the lane gives when no agy binary is found.
pub const AGY_CLI_MISSING: &str = "agy CLI not found in PATH or common install locations";
/// Reason the lane gives when loom's agy login is absent.
pub const AGY_NOT_SIGNED_IN: &str = "agy is not signed in for loom; run loom agy login";

/// Effort levels `model` accepts; empty for an unknown model.
pub fn agy_efforts(model: &str) -> &'static [&'static str] {
    match model {
        AGY_MODEL_CARBON => &["low", "medium", "high"],
        AGY_MODEL_HELIUM | AGY_MODEL_NEON => AGY_EFFORTS,
        _ => &[],
    }
}

/// The listed model family equal to `id`, if any; no prefix matching.
pub fn resolve_agy_model(id: &str) -> Option<&'static str> {
    AGY_MODELS.iter().copied().find(|model| *model == id)
}

/// The id agy takes for `model` at `effort`, `<model>-<effort>`, when the
/// model is listed and accepts that effort.
pub fn agy_model_id(model: &str, effort: &str) -> Option<String> {
    let model = resolve_agy_model(model)?;
    agy_efforts(model)
        .contains(&effort)
        .then(|| format!("{model}-{effort}"))
}

/// Find the absolute path to the agy binary.
///
/// Mirrors [`crate::codex::find_codex_path`]: `which::which` first (current
/// PATH), then fixed install locations, since spawned terminals may not
/// inherit the parent's PATH.
pub fn find_agy_path() -> Result<PathBuf> {
    if let Ok(path) = which::which("agy") {
        return Ok(path);
    }
    let candidates = [
        dirs::home_dir().map(|h| h.join(".local/bin/agy")),
        Some(PathBuf::from("/usr/local/bin/agy")),
        Some(PathBuf::from("/opt/homebrew/bin/agy")),
    ];
    for candidate in candidates.into_iter().flatten() {
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    bail!("agy binary not found in PATH or common locations. Checked: ~/.local/bin/agy, /usr/local/bin/agy, /opt/homebrew/bin/agy")
}

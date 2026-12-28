//! Reading `~/.loom/config.toml` leniently: a key with an invalid value is
//! dropped and reported, and every other key still applies.

use std::path::PathBuf;

use anyhow::{Context, Result};
use toml_edit::DocumentMut;

use super::{
    ceilings, docs, guard, models, native, parse, plan, plan_hosted, pressure, read_user_file,
    ConfigProblem, UserConfig,
};

/// The user config together with the keys that were dropped from it.
pub struct LoadedUserConfig {
    pub config: UserConfig,
    /// One entry per key whose value was invalid; the key reads as unset.
    pub problems: Vec<ConfigProblem>,
    /// The file that was read; `None` when no user config file is in play.
    pub path: Option<PathBuf>,
}

impl LoadedUserConfig {
    /// [`UserConfig::load`] that keeps the dropped keys. Never fails: a file
    /// that cannot be read or is not valid TOML yields all defaults and one
    /// `tracing::warn!`.
    pub fn load() -> Self {
        match load_reporting() {
            Ok(loaded) => {
                warn_problems(&loaded);
                loaded
            }
            Err(error) => {
                tracing::warn!(
                    error = %format!("{error:#}"),
                    "user config discarded, using defaults"
                );
                Self {
                    config: UserConfig::default(),
                    problems: Vec::new(),
                    path: None,
                }
            }
        }
    }

    /// One `warning: <path>: <key>: <message>; the key is ignored` line per
    /// problem, for a command to print on stderr.
    pub fn warnings(&self) -> Vec<String> {
        let path = self.path.as_deref().map(|p| p.display().to_string());
        self.problems
            .iter()
            .map(|problem| {
                let path = path.as_deref().unwrap_or("user config");
                format!(
                    "warning: {path}: {}: {}; the key is ignored",
                    problem.key, problem.message
                )
            })
            .collect()
    }
}

/// Read and leniently parse `~/.loom/config.toml`. Fails only on a read error
/// or a file that is not valid TOML, naming the file.
pub fn load_reporting() -> Result<LoadedUserConfig> {
    let Some((path, text)) = read_user_file()? else {
        return Ok(LoadedUserConfig {
            config: UserConfig::default(),
            problems: Vec::new(),
            path: None,
        });
    };
    let (config, problems) = parse_document_lenient(&text)
        .with_context(|| format!("failed to parse {}", path.display()))?;
    Ok(LoadedUserConfig {
        config,
        problems,
        path: Some(path),
    })
}

pub(super) fn warn_problems(loaded: &LoadedUserConfig) {
    for problem in &loaded.problems {
        tracing::warn!(
            key = %problem.key,
            "dropping invalid user config value, the key is ignored: {}",
            problem.message
        );
    }
}

/// Parse `text` as `~/.loom/config.toml`, validating every present key
/// against its type. A key that fails its check reads as unset and comes back
/// as a [`ConfigProblem`]; only text that is not TOML is an `Err`.
/// `pub(crate)` so `UserConfig::load`/`load_strict` and the write path share
/// one parser, and so tests can exercise parsing/rendering against a TOML
/// string without touching the real `$HOME`.
pub(crate) fn parse_document_lenient(text: &str) -> Result<(UserConfig, Vec<ConfigProblem>)> {
    let doc = parse::Doc::new(text.parse::<DocumentMut>().context("invalid TOML")?);
    let config = UserConfig {
        update_check: parse::get_bool(&doc, "update", "check"),
        update_check_interval_hours: parse::get_u32(&doc, "update", "check_interval_hours"),
        context_ceiling_tokens: parse::get_u32(&doc, "context", "ceiling_tokens"),
        plan: plan::PlanSection::parse(&doc),
        hosted_plan: plan_hosted::HostedPlanSection::parse(&doc),
        pressure: pressure::PressureSection::parse(&doc),
        models: models::ModelsSection::parse(&doc),
        efforts: super::efforts::EffortSection::parse(&doc),
        docs: docs::DocsSection::parse(&doc),
        guard: guard::GuardSection::parse(&doc),
        native: native::NativeSection::parse(&doc),
        ceilings: ceilings::CeilingsSection::parse(&doc),
    };
    Ok((config, doc.into_problems()))
}

/// [`parse_document_lenient`] that treats the first problem as an error, for
/// tests asserting one key's message.
#[cfg(test)]
pub(crate) fn parse_document(text: &str) -> Result<UserConfig> {
    let (config, problems) = parse_document_lenient(text)?;
    match problems.first() {
        Some(problem) => Err(anyhow::anyhow!("{problem}")),
        None => Ok(config),
    }
}

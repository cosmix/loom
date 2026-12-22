//! Projecting the user-config key registry onto the `/api/config` wire shape.
//!
//! Everything here is derived from [`KEYS`]; there is no second table of key
//! names, help text or value kinds to drift out of step with the registry.
//! Operator keys are managed through `loom config`.

use std::path::Path;

use anyhow::Result;

use crate::fs::docs_root::{docs_root_preference, resolve_docs_root};
use crate::plan_stats::waits;
use crate::user_config::keys::{KeySpec, KEYS};
use crate::user_config::keys_hosted::is_operator_key;
use crate::user_config::workspace::{self, Workspace};
use crate::user_config::{ConfigValue, LoadedUserConfig, Origin, UserConfig};

use super::wire::{ConfigEntry, ConfigKind, EffectiveValue, ScopeValue, Source};

/// Whether `spec` accepts a project-scope write.
///
/// Asks the resolver rather than keeping a list of key names here: a key is
/// project-scoped exactly when `crate::fs::work_dir` already resolves a
/// workspace section for it, and [`workspace::backs`] is that same fact read
/// off the one table that implements it.
pub(super) fn project_scoped(spec: &KeySpec) -> bool {
    workspace::backs(spec)
}

/// Dashboard-editable keys, in [`KEYS`] order.
pub(super) fn all(
    user: &LoadedUserConfig,
    workspace: Option<&Workspace>,
    base: &Path,
) -> Result<Vec<ConfigEntry>> {
    KEYS.iter()
        .filter(|spec| !is_operator_key(spec))
        .map(|spec| entry(spec, user, workspace, base))
        .collect()
}

/// One registry key, resolved across both tiers.
pub(super) fn entry(
    spec: &KeySpec,
    loaded: &LoadedUserConfig,
    workspace: Option<&Workspace>,
    base: &Path,
) -> Result<ConfigEntry> {
    let (value, origin) = loaded.config.value_of(spec);
    let user_scope = ScopeValue {
        value,
        set: origin == Origin::Set,
    };
    let figure = waits::figure_for(spec.name, workspace);
    let workspace = workspace.filter(|_| project_scoped(spec));
    let project = match workspace {
        Some(workspace) => Some(ScopeValue {
            value: workspace.value_of(spec)?,
            set: workspace.has_key(spec),
        }),
        None => None,
    };
    // Per key: only a project that actually supplies the key (directly, or
    // via `context.ceiling_tokens`'s `model_window_tokens` qualification)
    // shadows the user tier; an omitted key falls through.
    let project_wins = workspace.is_some_and(|workspace| workspace.shadows(spec));
    Ok(ConfigEntry {
        name: spec.name.to_owned(),
        help: spec.help.to_owned(),
        kind: ConfigKind::from(&spec.kind),
        scopes: scopes(spec),
        default: built_in(spec),
        effective: effective(&user_scope, project.as_ref().filter(|_| project_wins)),
        user: user_scope,
        project,
        note: user_problem(spec, loaded).or_else(|| note(spec, base)),
        figure,
    })
}

/// Why the user file's value for `spec` is being ignored, when it is: the key
/// reads as unset and `effective` shows the value loom actually uses.
fn user_problem(spec: &KeySpec, loaded: &LoadedUserConfig) -> Option<String> {
    let problem = loaded
        .problems
        .iter()
        .find(|problem| problem.key == spec.name)?;
    Some(format!(
        "the value in the user config is ignored: {}",
        problem.message
    ))
}

/// The `docs.root` entry's note: the project keeps its docs somewhere other than the
/// preference, or the root cannot be resolved at all (the error text, so the payload still
/// renders). `None` for every other key and for a project whose tree matches.
fn note(spec: &KeySpec, base: &Path) -> Option<String> {
    if spec.name != "docs.root" {
        return None;
    }
    let resolution = docs_root_preference(base)
        .map_err(|error| format!("{error:#}"))
        .and_then(|preference| {
            resolve_docs_root(base, preference.as_ref()).map_err(|error| error.to_string())
        });
    match resolution {
        Ok(found) if found.mismatch => found.preference.map(|preference| {
            format!(
                "this project keeps its docs in {}/; run loom docs move {} to move them",
                found.root.name(),
                preference.name()
            )
        }),
        Ok(_) => None,
        Err(message) => Some(message),
    }
}

/// The built-in `spec` resolves to with neither file setting it.
///
/// Read through the resolved getters against an all-`None` [`UserConfig`],
/// which is where each default is spelled out — never a second table of
/// default values here, which would be one more thing to drift. `pub(super)`
/// because `workspace`'s key-level resolution needs this exact value for a
/// key a present section omits, rather than writing the expression a second
/// time.
pub(super) fn built_in(spec: &KeySpec) -> ConfigValue {
    UserConfig::default().value_of(spec).0
}

fn scopes(spec: &KeySpec) -> Vec<String> {
    let mut scopes = vec!["user".to_owned()];
    if project_scoped(spec) {
        scopes.push("project".to_owned());
    }
    scopes
}

/// The tier in force: the workspace section when one is present, else the user
/// file when it sets the key, else loom's built-in.
fn effective(user: &ScopeValue, project: Option<&ScopeValue>) -> EffectiveValue {
    match project {
        Some(project) => EffectiveValue {
            value: project.value.clone(),
            source: Source::Project,
        },
        None if user.set => EffectiveValue {
            value: user.value.clone(),
            source: Source::User,
        },
        None => EffectiveValue {
            value: user.value.clone(),
            source: Source::Default,
        },
    }
}

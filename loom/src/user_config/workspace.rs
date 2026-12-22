//! The workspace tier of a config key: `<repo>/.loom/work/config.toml` read as
//! the fallback layer above `~/.loom/config.toml`.
//!
//! Lives beside [`UserConfig`] rather than under the dashboard that first
//! needed it, because both editors of the project tier — the web config API and
//! `loom config`'s screen — must resolve it identically. A second resolver
//! would be a second opinion about which value is in force.
//!
//! # One shadowing rule: every workspace-backed key resolves per KEY
//!
//! `[ceilings]`, `[context]`, `[pressure]`, `[models]`, `[docs]` and
//! `[planning]` (the registry's `plan` section; see [`workspace_table`]) all
//! shadow `~/.loom/config.toml` a KEY at a time: a present section that omits a
//! key falls through to the user tier for that key rather than shadowing it
//! with a built-in the operator never asked for — a plan's stage can leave
//! `standard_effort` unset while pinning `standard_model`, and the effort
//! must still come from whatever the user tier (or the built-in) says.
//! [`resolve`] is the one `match` that names which keys the workspace tier
//! backs and what each resolves to; [`Workspace::shadows`] is what a caller
//! asks instead of re-deriving that from the key's section.
//!
//! `context.ceiling_tokens` carries one qualification: the project supplies
//! it by setting either `ceiling_tokens` or `model_window_tokens` — a window
//! is a project-tier statement about the
//! ceiling too, so a user ceiling sized for a different window must not
//! override a plan's smaller one. `ContextConfig::resolve_with_user_ceiling`
//! (`pub(crate)`, so a plain code span rather than a link) is the one place
//! that predicate is decided; `resolve` calls through to it rather than
//! re-deriving it here.
//!
//! [`Workspace::value_of`] answers "what does the project tier's own value for
//! this key look like" regardless of whether it shadows — for a key the file
//! does not set, that is the user tier's value, the one the fallback leaves in
//! force, while [`Workspace::shadows`] is what keeps the project tier out of
//! `effective` in that case.
//!
//! The config API's own tests (`commands::status::web::config_api::tests`) pin
//! all of this against the runtime readers —
//! [`crate::fs::work_dir::resolve_context_ceiling_tokens`] for the context key,
//! [`crate::fs::work_dir::read_pressure_config`] and
//! [`crate::fs::work_dir::resolve_stage_model_effort`] for the `[pressure]`/`[models]`/`[planning]`
//! ones — because a settings page that disagrees with
//! the daemon about the value in force is worse than no settings page.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use toml_edit::DocumentMut;

use crate::fs::work_dir::{
    insert_key, read_config, remove_key, update_config, ContextConfig, ModelsConfig, PlanConfig,
    PressureConfig, WorkDir,
};
use crate::user_config::keys::{KeySpec, ValueKind};
use crate::user_config::{ConfigValue, UserConfig};

use super::write::{clears_key, require_writable};

/// A tree's `.loom/work` and its parsed `config.toml`.
pub(crate) struct Workspace {
    /// The `.loom/work` directory itself — what the write path locks.
    root: PathBuf,
    /// The parsed config, an empty table when the file does not exist yet.
    doc: toml::Value,
}

impl Workspace {
    /// The workspace under `base`, or `None` when the tree has none.
    ///
    /// Absence is reported rather than created: an editor's write must not
    /// materialize a workspace the operator never ran `loom init` for, so a
    /// project-scope write against `None` is refused by the caller instead.
    pub(crate) fn open(base: &Path) -> Result<Option<Self>> {
        let root = WorkDir::new(base)
            .context("failed to resolve the work directory")?
            .root()
            .to_path_buf();
        if !root.exists() {
            return Ok(None);
        }
        let text = read_config(&root)?.to_string();
        Ok(Some(Self {
            doc: parse(&text)?,
            root,
        }))
    }

    /// The `.loom/work` directory this workspace writes to.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Raw project section corresponding to a user-config section name.
    pub(crate) fn raw_section(&self, section: &str) -> Option<&toml::Value> {
        self.doc.get(workspace_table(section))
    }

    /// The same view over an in-flight document, so the write path can report
    /// the values either side of its own edit using this exact resolution.
    pub(crate) fn from_document(root: &Path, doc: &DocumentMut) -> Result<Self> {
        Ok(Self {
            root: root.to_path_buf(),
            doc: parse(&doc.to_string())?,
        })
    }

    /// Whether the file sets `spec`'s key itself.
    pub(crate) fn has_key(&self, spec: &KeySpec) -> bool {
        backs(spec) && setting(self.raw_section(spec.section), spec).is_some()
    }

    /// The project value in force, including the inherited standard reviewer.
    fn project_value(&self, spec: &KeySpec) -> Option<Result<Option<ConfigValue>>> {
        let section = self.raw_section(spec.section);
        let value = resolve(spec, section);
        if matches!(value, Some(Ok(None)))
            && spec.name == "models.standard_code_reviewer_model"
            && UserConfig::load()
                .configured_standard_code_reviewer_model()
                .is_none()
        {
            let parent =
                super::keys::spec("models.code_reviewer_model").expect("registered model key");
            return resolve(parent, section);
        }
        value
    }

    /// The effective value after project overrides and user defaults.
    pub(crate) fn value_of(&self, spec: &KeySpec) -> Result<ConfigValue> {
        match self.project_value(spec) {
            Some(value) => Ok(value?.unwrap_or_else(|| UserConfig::load().value_of(spec).0)),
            None => bail!("{} has no project scope", spec.name),
        }
    }

    /// Whether the project supplies the effective value directly or by inheritance.
    pub(crate) fn shadows(&self, spec: &KeySpec) -> bool {
        matches!(self.project_value(spec), Some(Ok(Some(_))))
    }

    /// Write or clear `spec` in this workspace's `config.toml`, reporting what
    /// the project tier resolved to either side of the edit, inside one lock
    /// hold.
    ///
    /// `value` is `None` for a clear. The old/new pair is captured inside
    /// [`update_config`]'s lock — the same discipline `user_config::write`'s
    /// `locked_edit` keeps, and for the same reason: a pair read outside the
    /// lock can describe a state that never existed.
    pub(crate) fn write(
        &self,
        spec: &KeySpec,
        value: Option<ConfigValue>,
    ) -> Result<(ConfigValue, ConfigValue)> {
        let root = self.root();
        let mut old_new: Option<(ConfigValue, ConfigValue)> = None;
        self.update(|doc| {
            let old = Self::from_document(root, doc)?.value_of(spec)?;
            edit_key(doc, spec, value.as_ref())?;
            let new = Self::from_document(root, doc)?.value_of(spec)?;
            old_new = Some((old, new));
            Ok(())
        })?;
        old_new.ok_or_else(|| anyhow!("update_config returned without a captured value"))
    }

    pub(super) fn write_all(&self, entries: &[(&KeySpec, &ConfigValue)]) -> Result<()> {
        self.update(|doc| {
            for &(spec, value) in entries {
                edit_key(doc, spec, Some(value))?;
            }
            Ok(())
        })
    }

    fn update(&self, edit: impl FnOnce(&mut DocumentMut) -> Result<()>) -> Result<()> {
        update_config(&self.root, |doc| {
            require_writable(&self.root.join("config.toml"))?;
            edit(doc)
        })
    }
}

fn edit_key(doc: &mut DocumentMut, spec: &KeySpec, value: Option<&ConfigValue>) -> Result<()> {
    let section = workspace_table(spec.section);
    if let Some(value) = value.filter(|value| !clears_key(spec, value)) {
        insert_key(doc, section, spec.field, value.to_toml_edit())?;
    } else {
        remove_key(doc, section, spec.field);
    }
    Ok(())
}

/// Read a key directly from its table, treating an empty free-text setting as absent.
pub(super) fn setting<'a>(
    section: Option<&'a toml::Value>,
    spec: &KeySpec,
) -> Option<&'a toml::Value> {
    section?
        .get(spec.field)
        .filter(|value| spec.kind != ValueKind::String || value.as_str() != Some(""))
}

/// The table of `<repo>/.loom/work/config.toml` that backs registry section
/// `section`: `plan` lives in `[planning]` because the run's own `[plan]` table
/// (`source_path`, `plan_id`, ...) belongs to `loom init` and the daemon.
fn workspace_table(section: &str) -> &str {
    match section {
        "plan" => "planning",
        other => other,
    }
}

/// What the workspace tier resolves `spec` to in `section` — `None` when the
/// key has no workspace tier at all, `Some(Ok(None))` when it has one but the
/// project does not supply it (the caller falls through to the user tier),
/// `Some(Ok(Some(_)))` when the project supplies it.
///
/// The ONE place the workspace-backed keys are named. [`backs`] asks this
/// question rather than keeping a second list of key names beside it: a list
/// and a `match` that must agree drift, and the drift would land as a panic on
/// a live request rather than as a build failure.
///
/// Pressure uses the runtime's validated accessors; other table-backed keys
/// validate their entire section through the same typed parser as runtime.
fn resolve(spec: &KeySpec, section: Option<&toml::Value>) -> Option<Result<Option<ConfigValue>>> {
    match spec.name {
        "plan.repository" => None,
        "context.ceiling_tokens" => Some(
            ContextConfig::resolve_with_user_ceiling(section.cloned(), None).map(
                |(config, supplied)| supplied.then_some(ConfigValue::Number(config.ceiling_tokens)),
            ),
        ),
        _ => match spec.section {
            "pressure" => Some(Ok(pressure_key(section, spec.field))),
            "models" | "plan" | "docs" | "ceilings" => Some(Ok(section_key(section, spec))),
            _ => None,
        },
    }
}

fn pressure_key(section: Option<&toml::Value>, field: &str) -> Option<ConfigValue> {
    let config: PressureConfig = section?.clone().try_into().ok()?;
    let text = match field {
        "claude_model" => config.claude_model(),
        "claude_effort" => config.claude_effort(),
        "codex_model" => config.codex_model(),
        "codex_effort" => config.codex_effort(),
        "agy_model" => config.agy_model(),
        "agy_effort" => config.agy_effort(),
        "address_model" => config.address_model(),
        "address_effort" => config.address_effort(),
        "rounds" => return config.rounds().map(ConfigValue::Number),
        "step_timeout_secs" => return config.step_timeout_secs().map(ConfigValue::Number),
        _ => None,
    };
    text.map(|value| ConfigValue::Text(value.to_owned()))
}

/// Whether the workspace tier resolves `spec` at all — see [`resolve`], which
/// answers this by having an arm for the key or not.
pub(crate) fn backs(spec: &KeySpec) -> bool {
    resolve(spec, None).is_some()
}

/// The section's own value for `spec.field`, parsed against the key's kind.
///
/// `None` means the section omits the key, is absent, or holds something the
/// daemon ignores. This mirrors the daemon so the page never shows a value as
/// in force that its readers drop: `section_readable` rejects an entire
/// unreadable section, while `ConfigValue::from_toml_value` rejects one key
/// with a warning that names it.
fn section_key(section: Option<&toml::Value>, spec: &KeySpec) -> Option<ConfigValue> {
    let section = section.filter(|section| section_readable(section, spec.section))?;
    let value = setting(Some(section), spec)?;
    match ConfigValue::from_toml_value(&spec.kind, spec.name, value) {
        Ok(value) => Some(value),
        Err(error) => {
            tracing::warn!(
                key = spec.name,
                error = %error,
                "workspace config value is invalid; falling through to the user tier as the daemon does"
            );
            None
        }
    }
}

/// Use the runtime's section types, including their unknown-field policy.
fn section_readable(section: &toml::Value, name: &str) -> bool {
    match name {
        "models" => section.clone().try_into::<ModelsConfig>().is_ok(),
        "plan" => section.clone().try_into::<PlanConfig>().is_ok(),
        // `[docs]` and `[ceilings]` have no runtime section type: their
        // readers inspect individual keys directly, so any table is readable.
        "docs" | "ceilings" => section.is_table(),
        _ => false,
    }
}

fn parse(text: &str) -> Result<toml::Value> {
    if text.trim().is_empty() {
        return Ok(toml::Value::Table(toml::map::Map::new()));
    }
    toml::from_str(text).context("failed to parse the workspace config as TOML")
}

//! The `[pressure]` section of `~/.loom/config.toml`: the model and
//! reasoning effort `loom pressure` uses for its three foreground steps
//! absent a CLI flag or a project-tier override. Split out of `mod.rs` to
//! keep that file under Rule 17's 400-line limit — the `[pressure]` surface
//! grew from three model keys to six model+effort keys.

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};

/// The `[pressure]` section as the file set it: every field `Option` so
/// "explicitly set" stays distinguishable from "fell through to the built-in",
/// which is what the project tier in `crate::fs::work_dir` and
/// `loom config --list` both need.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct PressureSection {
    claude_model: Option<String>,
    claude_effort: Option<String>,
    codex_model: Option<String>,
    codex_effort: Option<String>,
    agy_model: Option<String>,
    agy_effort: Option<String>,
    address_model: Option<String>,
    address_effort: Option<String>,
    rounds: Option<u32>,
    step_timeout_secs: Option<u32>,
}

impl PressureSection {
    /// Parse every `[pressure]` key out of `doc`, validating each against its
    /// value set.
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        let claude_efforts = crate::models::stage::ALLOWED_REASONING_EFFORTS;
        Self {
            claude_model: parse::get_enum(
                doc,
                "pressure",
                "claude_model",
                crate::claude::CLAUDE_MODELS,
            ),
            claude_effort: parse::get_enum(doc, "pressure", "claude_effort", claude_efforts),
            codex_model: parse::get_codex_model(doc, "pressure", "codex_model"),
            codex_effort: parse::get_enum(
                doc,
                "pressure",
                "codex_effort",
                crate::codex::CODEX_EFFORTS,
            ),
            agy_model: parse::get_enum(doc, "pressure", "agy_model", crate::agy::AGY_MODELS),
            agy_effort: parse::get_enum(doc, "pressure", "agy_effort", crate::agy::AGY_EFFORTS),
            address_model: parse::get_enum(
                doc,
                "pressure",
                "address_model",
                crate::claude::CLAUDE_MODELS,
            ),
            address_effort: parse::get_enum(doc, "pressure", "address_effort", claude_efforts),
            rounds: parse::get_u32(doc, "pressure", "rounds"),
            step_timeout_secs: parse::get_u32(doc, "pressure", "step_timeout_secs"),
        }
    }
}

impl UserConfig {
    /// Claude model `loom pressure` uses for the `/pressure` step, absent a
    /// `--claude-model` flag. Default:
    /// [`crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL`].
    pub fn pressure_claude_model(&self) -> &str {
        self.pressure
            .claude_model
            .as_deref()
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL)
    }

    /// Claude reasoning effort `loom pressure` uses for the `/pressure` step,
    /// absent a `--claude-effort` flag. Default:
    /// [`crate::claude::DEFAULT_PRESSURE_CLAUDE_EFFORT`].
    pub fn pressure_claude_effort(&self) -> &str {
        self.pressure
            .claude_effort
            .as_deref()
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_CLAUDE_EFFORT)
    }

    /// Codex model `loom pressure` uses for the `$pressure` step, absent a
    /// `--codex-model` flag. Default:
    /// [`crate::codex::DEFAULT_PRESSURE_CODEX_MODEL`].
    pub fn pressure_codex_model(&self) -> &str {
        self.pressure
            .codex_model
            .as_deref()
            .unwrap_or(crate::codex::DEFAULT_PRESSURE_CODEX_MODEL)
    }

    /// Codex reasoning effort `loom pressure` uses for the `$pressure` step,
    /// absent a `--codex-effort` flag. Default:
    /// [`crate::codex::DEFAULT_PRESSURE_CODEX_EFFORT`].
    pub fn pressure_codex_effort(&self) -> &str {
        self.pressure
            .codex_effort
            .as_deref()
            .unwrap_or(crate::codex::DEFAULT_PRESSURE_CODEX_EFFORT)
    }

    /// agy model `loom pressure` uses for the agy review, absent a
    /// `--agy-model` flag. Default: [`crate::agy::DEFAULT_PRESSURE_AGY_MODEL`].
    pub fn pressure_agy_model(&self) -> &str {
        self.pressure
            .agy_model
            .as_deref()
            .unwrap_or(crate::agy::DEFAULT_PRESSURE_AGY_MODEL)
    }

    /// agy reasoning effort `loom pressure` uses for the agy review, absent a
    /// `--agy-effort` flag. Default: [`crate::agy::DEFAULT_PRESSURE_AGY_EFFORT`].
    pub fn pressure_agy_effort(&self) -> &str {
        self.pressure
            .agy_effort
            .as_deref()
            .unwrap_or(crate::agy::DEFAULT_PRESSURE_AGY_EFFORT)
    }

    /// Claude model `loom pressure` uses for the `/address` reconciliation
    /// step, absent an `--address-model` flag. Default:
    /// [`crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL`].
    pub fn pressure_address_model(&self) -> &str {
        self.pressure
            .address_model
            .as_deref()
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_CLAUDE_MODEL)
    }

    /// Claude reasoning effort `loom pressure` uses for the `/address`
    /// reconciliation step, absent an `--address-effort` flag. Default:
    /// [`crate::claude::DEFAULT_PRESSURE_ADDRESS_EFFORT`].
    pub fn pressure_address_effort(&self) -> &str {
        self.pressure
            .address_effort
            .as_deref()
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_ADDRESS_EFFORT)
    }

    /// Pressure/address rounds `loom pressure` runs absent a `--rounds` flag.
    /// Default: [`crate::claude::DEFAULT_PRESSURE_ROUNDS`].
    pub fn pressure_rounds(&self) -> u32 {
        self.pressure
            .rounds
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_ROUNDS)
    }

    /// Seconds a pressure step may show no progress before it is stopped.
    /// Default: [`crate::claude::DEFAULT_PRESSURE_STEP_TIMEOUT_SECS`].
    pub fn pressure_step_timeout_secs(&self) -> u32 {
        self.pressure
            .step_timeout_secs
            .unwrap_or(crate::claude::DEFAULT_PRESSURE_STEP_TIMEOUT_SECS)
    }

    /// The typed value and origin for a `pressure.*` key, or `None` when
    /// `spec` is not one — the arm `UserConfig::value_of` delegates to.
    pub(super) fn pressure_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        Some(match spec.name {
            "pressure.claude_model" => (
                ConfigValue::Text(self.pressure_claude_model().to_string()),
                self.origin_of(self.pressure.claude_model.as_ref()),
            ),
            "pressure.claude_effort" => (
                ConfigValue::Text(self.pressure_claude_effort().to_string()),
                self.origin_of(self.pressure.claude_effort.as_ref()),
            ),
            "pressure.codex_model" => (
                ConfigValue::Text(self.pressure_codex_model().to_string()),
                self.origin_of(self.pressure.codex_model.as_ref()),
            ),
            "pressure.codex_effort" => (
                ConfigValue::Text(self.pressure_codex_effort().to_string()),
                self.origin_of(self.pressure.codex_effort.as_ref()),
            ),
            "pressure.agy_model" => (
                ConfigValue::Text(self.pressure_agy_model().to_string()),
                self.origin_of(self.pressure.agy_model.as_ref()),
            ),
            "pressure.agy_effort" => (
                ConfigValue::Text(self.pressure_agy_effort().to_string()),
                self.origin_of(self.pressure.agy_effort.as_ref()),
            ),
            "pressure.address_model" => (
                ConfigValue::Text(self.pressure_address_model().to_string()),
                self.origin_of(self.pressure.address_model.as_ref()),
            ),
            "pressure.address_effort" => (
                ConfigValue::Text(self.pressure_address_effort().to_string()),
                self.origin_of(self.pressure.address_effort.as_ref()),
            ),
            "pressure.rounds" => (
                ConfigValue::Number(self.pressure_rounds()),
                self.origin_of(self.pressure.rounds),
            ),
            "pressure.step_timeout_secs" => (
                ConfigValue::Number(self.pressure_step_timeout_secs()),
                self.origin_of(self.pressure.step_timeout_secs),
            ),
            _ => return None,
        })
    }

    /// The `[pressure]` block of `loom config --print`, every key resolved.
    /// Ends with a single newline — [`UserConfig::to_toml_string`] supplies
    /// the blank line separating sections.
    pub(super) fn pressure_toml(&self) -> String {
        format!(
            "[pressure]\nclaude_model = {}\nclaude_effort = {}\ncodex_model = {}\ncodex_effort = {}\nagy_model = {}\nagy_effort = {}\naddress_model = {}\naddress_effort = {}\nrounds = {}\nstep_timeout_secs = {}\n",
            ConfigValue::Text(self.pressure_claude_model().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_claude_effort().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_codex_model().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_codex_effort().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_agy_model().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_agy_effort().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_address_model().to_string()).to_toml_literal(),
            ConfigValue::Text(self.pressure_address_effort().to_string()).to_toml_literal(),
            ConfigValue::Number(self.pressure_rounds()).to_toml_literal(),
            ConfigValue::Number(self.pressure_step_timeout_secs()).to_toml_literal(),
        )
    }
}

//! The `[plan]` section of the user configuration.

use std::fmt::Write as _;

use anyhow::Result;
use toml_edit::DocumentMut;

use super::{keys::KEYS, parse, ConfigValue, KeySpec, Origin, UserConfig};

/// Default model for document summaries.
pub const DEFAULT_PLAN_DOCUMENT_SUMMARY_MODEL: &str = "haiku";
/// Default reasoning effort for document summaries.
pub const DEFAULT_PLAN_DOCUMENT_SUMMARY_EFFORT: &str = "high";
/// Default model for overviews and summary sessions.
pub const DEFAULT_PLAN_OVERVIEW_MODEL: &str = "sonnet";
/// Default reasoning effort for overviews and summary sessions.
pub const DEFAULT_PLAN_OVERVIEW_EFFORT: &str = "high";
/// Backends that can build summaries and overviews.
pub const SUMMARY_BACKENDS: &[&str] = &["claude", "codex"];
/// Default backend for document summaries and overviews.
pub const DEFAULT_PLAN_SUMMARY_BACKEND: &str = "claude";
/// Default Codex model for document summaries and overviews.
pub const DEFAULT_PLAN_SUMMARY_CODEX_MODEL: &str = "gpt-6.1-terra";
/// Default Codex reasoning effort for document summaries and overviews.
pub const DEFAULT_PLAN_SUMMARY_CODEX_EFFORT: &str = "high";
/// Whether planning sessions run under Claude Code's OS sandbox.
pub const DEFAULT_PLAN_SANDBOX: bool = true;
/// When a feature's findings are sorted: on page load, only when asked, or never.
pub const FINDINGS_SORT_MODES: &[&str] = &["auto", "manual", "off"];
/// Default for `plan.findings_sort`.
pub const DEFAULT_PLAN_FINDINGS_SORT: &str = "auto";

/// Values explicitly set in the user-tier `[plan]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct PlanSection {
    document_summary_model: Option<String>,
    document_summary_effort: Option<String>,
    overview_model: Option<String>,
    overview_effort: Option<String>,
    summary_backend: Option<String>,
    summary_codex_model: Option<String>,
    summary_codex_effort: Option<String>,
    pub(super) spec_authoring_model: Option<String>,
    pub(super) spec_authoring_effort: Option<String>,
    pub(super) plan_authoring_model: Option<String>,
    pub(super) plan_authoring_effort: Option<String>,
    sandbox: Option<bool>,
    findings_sort: Option<String>,
}

impl PlanSection {
    /// Parse and validate each `[plan]` value.
    pub(super) fn parse(doc: &DocumentMut) -> Result<Self> {
        let models = crate::claude::CLAUDE_MODELS;
        let efforts = crate::models::stage::ALLOWED_REASONING_EFFORTS;
        Ok(Self {
            document_summary_model: parse::get_enum(doc, "plan", "document_summary_model", models)?,
            document_summary_effort: parse::get_enum(
                doc,
                "plan",
                "document_summary_effort",
                efforts,
            )?,
            overview_model: parse::get_enum(doc, "plan", "overview_model", models)?,
            overview_effort: parse::get_enum(doc, "plan", "overview_effort", efforts)?,
            summary_backend: parse::get_enum(doc, "plan", "summary_backend", SUMMARY_BACKENDS)?,
            summary_codex_model: parse::get_enum(
                doc,
                "plan",
                "summary_codex_model",
                crate::codex::CODEX_MODELS,
            )?,
            summary_codex_effort: parse::get_enum(
                doc,
                "plan",
                "summary_codex_effort",
                crate::codex::CODEX_EFFORTS,
            )?,
            spec_authoring_model: parse::get_enum(doc, "plan", "spec_authoring_model", models)?,
            spec_authoring_effort: parse::get_enum(doc, "plan", "spec_authoring_effort", efforts)?,
            plan_authoring_model: parse::get_enum(doc, "plan", "plan_authoring_model", models)?,
            plan_authoring_effort: parse::get_enum(doc, "plan", "plan_authoring_effort", efforts)?,
            sandbox: parse::get_bool(doc, "plan", "sandbox")?,
            findings_sort: parse::get_enum(doc, "plan", "findings_sort", FINDINGS_SORT_MODES)?,
        })
    }
}

impl UserConfig {
    /// Model used to build document summaries.
    pub fn plan_document_summary_model(&self) -> &str {
        self.plan
            .document_summary_model
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_DOCUMENT_SUMMARY_MODEL)
    }

    /// Reasoning effort used to build document summaries.
    pub fn plan_document_summary_effort(&self) -> &str {
        self.plan
            .document_summary_effort
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_DOCUMENT_SUMMARY_EFFORT)
    }

    /// Model used for overviews and summary sessions.
    pub fn plan_overview_model(&self) -> &str {
        self.plan
            .overview_model
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_OVERVIEW_MODEL)
    }

    /// Reasoning effort used for overviews and summary sessions.
    pub fn plan_overview_effort(&self) -> &str {
        self.plan
            .overview_effort
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_OVERVIEW_EFFORT)
    }

    /// Backend used for document summaries and overviews.
    pub fn plan_summary_backend(&self) -> &str {
        self.plan
            .summary_backend
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_SUMMARY_BACKEND)
    }

    /// Codex model used for document summaries and overviews.
    pub fn plan_summary_codex_model(&self) -> &str {
        self.plan
            .summary_codex_model
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_SUMMARY_CODEX_MODEL)
    }

    /// Codex reasoning effort used for document summaries and overviews.
    pub fn plan_summary_codex_effort(&self) -> &str {
        self.plan
            .summary_codex_effort
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_SUMMARY_CODEX_EFFORT)
    }

    /// Whether planning sessions run under the OS sandbox.
    pub fn plan_sandbox(&self) -> bool {
        self.plan.sandbox.unwrap_or(DEFAULT_PLAN_SANDBOX)
    }

    /// When a feature's findings are sorted.
    pub fn plan_findings_sort(&self) -> &str {
        self.plan
            .findings_sort
            .as_deref()
            .unwrap_or(DEFAULT_PLAN_FINDINGS_SORT)
    }

    /// Return the resolved value and origin for a `plan.*` key.
    pub(super) fn plan_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        if spec.name == "plan.sandbox" {
            return Some((
                ConfigValue::Bool(self.plan_sandbox()),
                self.origin_of(self.plan.sandbox.as_ref()),
            ));
        }
        match self.plan_text_of(spec.name) {
            Some((value, set)) => Some(self.plan_text(value, set)),
            None => self.hosted_plan.value_of(spec),
        }
    }

    /// The resolved value of a text-valued `plan.*` key, and the value the user set.
    fn plan_text_of(&self, name: &str) -> Option<(&str, &Option<String>)> {
        let plan = &self.plan;
        Some(match name {
            "plan.document_summary_model" => (
                self.plan_document_summary_model(),
                &plan.document_summary_model,
            ),
            "plan.document_summary_effort" => (
                self.plan_document_summary_effort(),
                &plan.document_summary_effort,
            ),
            "plan.overview_model" => (self.plan_overview_model(), &plan.overview_model),
            "plan.overview_effort" => (self.plan_overview_effort(), &plan.overview_effort),
            "plan.summary_backend" => (self.plan_summary_backend(), &plan.summary_backend),
            "plan.summary_codex_model" => {
                (self.plan_summary_codex_model(), &plan.summary_codex_model)
            }
            "plan.summary_codex_effort" => {
                (self.plan_summary_codex_effort(), &plan.summary_codex_effort)
            }
            "plan.spec_authoring_model" => {
                (self.plan_spec_authoring_model(), &plan.spec_authoring_model)
            }
            "plan.spec_authoring_effort" => (
                self.plan_spec_authoring_effort(),
                &plan.spec_authoring_effort,
            ),
            "plan.plan_authoring_model" => {
                (self.plan_plan_authoring_model(), &plan.plan_authoring_model)
            }
            "plan.plan_authoring_effort" => (
                self.plan_plan_authoring_effort(),
                &plan.plan_authoring_effort,
            ),
            "plan.findings_sort" => (self.plan_findings_sort(), &plan.findings_sort),
            _ => return None,
        })
    }

    /// A text-valued `plan.*` key's value and origin.
    fn plan_text<T>(&self, value: &str, set: &Option<T>) -> (ConfigValue, Origin) {
        (
            ConfigValue::Text(value.to_string()),
            self.origin_of(set.as_ref()),
        )
    }

    /// Render the resolved `[plan]` section with a final newline.
    pub(super) fn plan_toml(&self) -> String {
        let mut output = String::from("[plan]\n");
        for spec in KEYS.iter().filter(|key| key.section == "plan") {
            let (value, _) = self.value_of(spec);
            let _ = writeln!(output, "{} = {}", spec.field, value.to_toml_literal());
        }
        output
    }
}

#[cfg(test)]
mod tests;

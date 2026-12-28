//! Typed registry of `~/.loom/config.toml` keys.
//!
//! The single validator for `loom config -k <key> [<value>]`, and the surface
//! a later TUI's commit path and a later update-check lookup share. Deliberately
//! small: a new key is a new [`KeySpec`] in [`KEYS`] plus a matching field on
//! [`crate::user_config::UserConfig`] — the registry names and validates a
//! key, [`crate::user_config::UserConfig`] owns what it resolves to.

use anyhow::Result;

use super::efforts::EFFORT_KEYS;
use super::keys_ceilings::{CEILINGS_KEYS, NATIVE_KEYS};
use super::keys_hosted::HOSTED_KEYS;
use super::keys_models::MODELS_KEYS;
use super::value::ConfigValue;

/// The TOML value shape a [`KeySpec`] accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    /// `true` / `false`.
    Bool,
    /// A non-negative integer.
    Number,
    /// One of a fixed set of string variants.
    Enum(&'static [&'static str]),
    /// Free text: any string the operator types.
    String,
    /// Free text holding a comma-separated list. It is parsed, stored and
    /// typed as [`Self::String`]; an editor may offer it entry by entry.
    List,
}

impl ValueKind {
    /// Whether the value is text the operator types, which empty text clears.
    pub(super) fn is_free_text(self) -> bool {
        matches!(self, Self::String | Self::List)
    }
}

/// One entry in the user config's typed key registry: a dotted CLI key, the
/// `[section].field` it maps to in `~/.loom/config.toml`, and the value shape
/// it accepts.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    /// Dotted key as typed on the CLI, e.g. `"update.check_interval_hours"`.
    pub name: &'static str,
    /// The `[section]` this key lives under.
    pub section: &'static str,
    /// The key within that section.
    pub field: &'static str,
    /// The value shape this key accepts.
    pub kind: ValueKind,
    /// One-line description for `--list`/help output.
    pub help: &'static str,
}

/// The smallest value a [`ValueKind::Number`] key accepts. Every number key
/// is non-negative. Zero is valid for worker ceilings and means no ceiling.
pub fn number_min(name: &str) -> u32 {
    match name {
        "pressure.rounds"
        | "pressure.step_timeout_secs"
        | "ceilings.max_parallel"
        | "ceilings.shift_percent"
        | "ceilings.check_commands" => 1,
        _ => 0,
    }
}

/// The largest value a [`ValueKind::Number`] key accepts.
/// Only `ceilings.check_commands` and `ceilings.shift_percent` have maxima below `u32::MAX`.
pub fn number_max(name: &str) -> u32 {
    match name {
        "ceilings.check_commands" => super::ceilings::MAX_CHECK_COMMANDS,
        "ceilings.shift_percent" => 100,
        _ => u32::MAX,
    }
}

/// Reject free text a [`ValueKind::String`] or [`ValueKind::List`] key cannot hold. `docs.root` is
/// spliced into globs, pathspecs and shell patterns, so it must pass
/// [`crate::fs::docs_root::DocsRoot::parse`]; the two `guard.*` lists close
/// and open files, so each glob must be valid and narrower than every file.
/// Every other string key takes any text.
/// Empty text passes: it clears a string key (`write::clears_key`).
pub fn check_text(name: &str, raw: &str) -> Result<()> {
    match name {
        "docs.root" if !raw.is_empty() => crate::fs::docs_root::DocsRoot::parse(raw)
            .map(drop)
            .map_err(|error| anyhow::anyhow!("{name}: {error}")),
        "guard.sensitive_files_extra" | "guard.sensitive_files_allow" => {
            crate::fs::sensitive::check_list(raw)
                .map_err(|error| anyhow::anyhow!("{name}: {error}"))
        }
        _ => Ok(()),
    }
}

/// Every key `loom config` knows about, in the order `--list`/`--print`
/// render them. The default for each key lives on
/// [`crate::user_config::UserConfig`]'s getters, not here — one source of
/// truth per default.
pub const KEYS: &[KeySpec] = &all_keys();

const HEAD_KEYS: &[KeySpec] = &[
    KeySpec {
        name: "update.check",
        section: "update",
        field: "check",
        kind: ValueKind::Bool,
        help: "Whether loom checks for updates on startup",
    },
    KeySpec {
        name: "update.check_interval_hours",
        section: "update",
        field: "check_interval_hours",
        kind: ValueKind::Number,
        help: "Hours between update checks",
    },
    KeySpec {
        name: "context.ceiling_tokens",
        section: "context",
        field: "ceiling_tokens",
        kind: ValueKind::Number,
        help: "Default context ceiling, in resident tokens, for a stage's agent session",
    },
    KeySpec {
        name: "pressure.claude_model",
        section: "pressure",
        field: "claude_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Claude model loom pressure uses for the /pressure step",
    },
    KeySpec {
        name: "pressure.claude_effort",
        section: "pressure",
        field: "claude_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Claude reasoning effort loom pressure uses for the /pressure step",
    },
    KeySpec {
        name: "pressure.codex_model",
        section: "pressure",
        field: "codex_model",
        kind: ValueKind::Enum(crate::codex::CODEX_MODELS),
        help: "Codex model loom pressure uses for the $pressure step",
    },
    KeySpec {
        name: "pressure.codex_effort",
        section: "pressure",
        field: "codex_effort",
        kind: ValueKind::Enum(crate::codex::CODEX_EFFORTS),
        help: "Codex reasoning effort loom pressure uses for the $pressure step",
    },
    KeySpec {
        name: "pressure.agy_model",
        section: "pressure",
        field: "agy_model",
        kind: ValueKind::Enum(crate::agy::AGY_MODELS),
        help: "agy model loom pressure uses for the agy review",
    },
    KeySpec {
        name: "pressure.agy_effort",
        section: "pressure",
        field: "agy_effort",
        kind: ValueKind::Enum(crate::agy::AGY_EFFORTS),
        help: "agy reasoning effort loom pressure uses for the agy review",
    },
    KeySpec {
        name: "pressure.address_model",
        section: "pressure",
        field: "address_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Claude model loom pressure uses for the /address reconciliation step",
    },
    KeySpec {
        name: "pressure.address_effort",
        section: "pressure",
        field: "address_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Claude reasoning effort loom pressure uses for the /address reconciliation step",
    },
    KeySpec {
        name: "pressure.rounds",
        section: "pressure",
        field: "rounds",
        kind: ValueKind::Number,
        help: "Pressure/address rounds loom pressure runs (at least 1)",
    },
    KeySpec {
        name: "pressure.step_timeout_secs",
        section: "pressure",
        field: "step_timeout_secs",
        kind: ValueKind::Number,
        help: "Seconds a Claude or Codex step of loom pressure or loom knowledge bootstrap may show no progress before it is stopped (at least 1)",
    },
];

const TAIL_KEYS: &[KeySpec] = &[
    KeySpec {
        name: "plan.document_summary_model",
        section: "plan",
        field: "document_summary_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Model the loom-plan summary agent builds document summaries on",
    },
    KeySpec {
        name: "plan.document_summary_effort",
        section: "plan",
        field: "document_summary_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Reasoning effort for document summaries",
    },
    KeySpec {
        name: "plan.overview_model",
        section: "plan",
        field: "overview_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Model overviews and background summary sessions run on",
    },
    KeySpec {
        name: "plan.overview_effort",
        section: "plan",
        field: "overview_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Reasoning effort for overviews and summary sessions",
    },
    KeySpec {
        name: "plan.summary_backend",
        section: "plan",
        field: "summary_backend",
        kind: ValueKind::Enum(super::plan::SUMMARY_BACKENDS),
        help: "Which agent builds summaries and overviews: Claude Code or Codex",
    },
    KeySpec {
        name: "plan.summary_codex_model",
        section: "plan",
        field: "summary_codex_model",
        kind: ValueKind::Enum(crate::codex::CODEX_MODELS),
        help: "Codex model for summaries when the backend is codex",
    },
    KeySpec {
        name: "plan.summary_codex_effort",
        section: "plan",
        field: "summary_codex_effort",
        kind: ValueKind::Enum(crate::codex::CODEX_EFFORTS),
        help: "Codex reasoning effort for summaries when the backend is codex",
    },
    KeySpec {
        name: "plan.spec_authoring_model",
        section: "plan",
        field: "spec_authoring_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Claude model a loom plan authoring session runs on for spec steps",
    },
    KeySpec {
        name: "plan.spec_authoring_effort",
        section: "plan",
        field: "spec_authoring_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Reasoning effort a loom plan authoring session runs at for spec steps",
    },
    KeySpec {
        name: "plan.plan_authoring_model",
        section: "plan",
        field: "plan_authoring_model",
        kind: ValueKind::Enum(crate::claude::CLAUDE_MODELS),
        help: "Claude model a loom plan authoring session runs on for plan steps",
    },
    KeySpec {
        name: "plan.plan_authoring_effort",
        section: "plan",
        field: "plan_authoring_effort",
        kind: ValueKind::Enum(crate::models::stage::ALLOWED_REASONING_EFFORTS),
        help: "Reasoning effort a loom plan authoring session runs at for plan steps",
    },
    KeySpec {
        name: "plan.sandbox",
        section: "plan",
        field: "sandbox",
        kind: ValueKind::Bool,
        help: "Run planning sessions (authoring chat, summaries, pressure) under Claude Code's OS sandbox; false lets their shell commands write anywhere you can and reach the network; read when the plan server starts",
    },
    KeySpec {
        name: "plan.findings_sort",
        section: "plan",
        field: "findings_sort",
        kind: ValueKind::Enum(super::plan::FINDINGS_SORT_MODES),
        help: "When loom plan sorts a feature's findings: auto on page load, manual only when asked, or off",
    },
    KeySpec {
        name: "docs.root",
        section: "docs",
        field: "root",
        kind: ValueKind::String,
        help: "First-level directory holding loom plans, product docs and knowledge (default doc); an existing loom tree wins",
    },
    KeySpec {
        name: "guard.sensitive_files_extra",
        section: "guard",
        field: "sensitive_files_extra",
        kind: ValueKind::List,
        help: "Comma-separated globs of files and directories closed to agents on top of .env, key and credential files (such as secrets/ or *.sql.gz)",
    },
    KeySpec {
        name: "guard.sensitive_files_allow",
        section: "guard",
        field: "sensitive_files_allow",
        kind: ValueKind::List,
        help: "Comma-separated globs of files agents may open although their names look sensitive or guard.sensitive_files_extra lists them (such as tests/fixtures/*.pem)",
    },
];

const KEY_COUNT: usize = HEAD_KEYS.len()
    + MODELS_KEYS.len()
    + TAIL_KEYS.len()
    + HOSTED_KEYS.len()
    + NATIVE_KEYS.len()
    + EFFORT_KEYS.len()
    + CEILINGS_KEYS.len();

const fn all_keys() -> [KeySpec; KEY_COUNT] {
    let groups = [
        HEAD_KEYS,
        MODELS_KEYS,
        TAIL_KEYS,
        HOSTED_KEYS,
        NATIVE_KEYS,
        EFFORT_KEYS,
        CEILINGS_KEYS,
    ];
    let mut keys = [HEAD_KEYS[0]; KEY_COUNT];
    let mut index = 0;
    let mut group = 0;
    while group < groups.len() {
        let mut item = 0;
        while item < groups[group].len() {
            keys[index] = groups[group][item];
            index += 1;
            item += 1;
        }
        group += 1;
    }
    keys
}

/// The spec for `name`, or an error listing every valid key.
pub fn spec(name: &str) -> Result<&'static KeySpec> {
    KEYS.iter().find(|k| k.name == name).ok_or_else(|| {
        let valid: Vec<&str> = KEYS.iter().map(|k| k.name).collect();
        anyhow::anyhow!(
            "unknown user config key {name:?}; valid keys: {}",
            valid.join(", ")
        )
    })
}

impl KeySpec {
    /// Parse an operator-supplied string into the typed value this key
    /// holds, erroring with the key name, the offending text and the
    /// expected type. Delegates to [`ConfigValue::parse`], which owns every
    /// kind's parsing rule.
    pub fn parse(&self, raw: &str) -> Result<ConfigValue> {
        ConfigValue::parse(&self.kind, self.name, raw)
    }
}

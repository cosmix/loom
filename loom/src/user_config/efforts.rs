//! The `[lanes]` and `[ask]` effort keys: their registry entries, built-in
//! values and the values the user file set.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::keys::{KeySpec, ValueKind};
use super::{parse, ConfigValue, Origin, UserConfig};

/// `ask.claude_effort` value that passes no `--effort` flag.
pub const ASK_NO_EFFORT: &str = "default";
const ASK_CLAUDE_EFFORTS: &[&str] = &[ASK_NO_EFFORT, "low", "medium", "high", "xhigh", "max"];

macro_rules! effort_key {
    ($section:literal, $field:literal, $allowed:expr, $help:literal) => {
        KeySpec {
            name: concat!($section, ".", $field),
            section: $section,
            field: $field,
            kind: ValueKind::Enum($allowed),
            help: $help,
        }
    };
}

pub const EFFORT_KEYS: &[KeySpec] = &[
    effort_key!(
        "lanes",
        "haiku_effort",
        crate::models::stage::ALLOWED_REASONING_EFFORTS,
        "Reasoning effort of a unit worker on the haiku lane; unset runs mechanical units at medium"
    ),
    effort_key!(
        "lanes",
        "sonnet_effort",
        crate::models::stage::ALLOWED_REASONING_EFFORTS,
        "Reasoning effort of a unit worker on the sonnet lane"
    ),
    effort_key!(
        "lanes",
        "opus_effort",
        crate::models::stage::ALLOWED_REASONING_EFFORTS,
        "Reasoning effort of a unit worker on the opus lane"
    ),
    effort_key!(
        "lanes",
        "codex_luna_effort",
        crate::codex::CODEX_EFFORTS,
        "Reasoning effort of a unit worker on the codex luna lane"
    ),
    effort_key!(
        "lanes",
        "codex_terra_effort",
        crate::codex::CODEX_EFFORTS,
        "Reasoning effort of a unit worker on the codex terra lane; unset runs mechanical units at medium"
    ),
    effort_key!(
        "lanes",
        "codex_sol_effort",
        crate::codex::CODEX_EFFORTS,
        "Reasoning effort of a unit worker on the codex sol lane"
    ),
    effort_key!(
        "lanes",
        "codex_astra_effort",
        crate::codex::CODEX_EFFORTS,
        "Reasoning effort of a unit worker on the codex astra lane"
    ),
    effort_key!(
        "lanes",
        "agy_helium_effort",
        crate::agy::AGY_EFFORTS,
        "Reasoning effort of a unit worker on the agy helium lane; unset runs mechanical units at medium"
    ),
    effort_key!(
        "lanes",
        "agy_neon_effort",
        crate::agy::AGY_EFFORTS,
        "Reasoning effort of a unit worker on the agy neon lane"
    ),
    effort_key!(
        "lanes",
        "agy_carbon_effort",
        &["low", "medium", "high"],
        "Reasoning effort of a unit worker on the agy carbon lane"
    ),
    effort_key!(
        "lanes",
        "exception_effort",
        crate::models::stage::ALLOWED_REASONING_EFFORTS,
        "Reasoning effort of the exception agent that takes over a unit at the top of its ladder"
    ),
    effort_key!(
        "ask",
        "claude_effort",
        ASK_CLAUDE_EFFORTS,
        "Reasoning effort of loom ask on the claude backend; default passes no --effort"
    ),
    effort_key!(
        "ask",
        "codex_effort",
        crate::codex::CODEX_EFFORTS,
        "Reasoning effort of loom ask on the codex backend"
    ),
    effort_key!(
        "ask",
        "agy_effort",
        crate::agy::AGY_EFFORTS,
        "Reasoning effort of loom ask on the agy backend"
    ),
];

/// The value in force for an effort key no file sets.
pub fn default_effort(name: &str) -> &'static str {
    match name {
        "lanes.sonnet_effort"
        | "lanes.opus_effort"
        | "lanes.codex_luna_effort"
        | "lanes.agy_neon_effort" => "medium",
        "ask.claude_effort" => ASK_NO_EFFORT,
        "ask.codex_effort" | "ask.agy_effort" => "low",
        _ => "high",
    }
}

/// The effort values the user file set, by key name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct EffortSection(BTreeMap<&'static str, String>);

impl EffortSection {
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        let set = EFFORT_KEYS.iter().filter_map(|key| {
            let ValueKind::Enum(allowed) = key.kind else {
                return None;
            };
            Some((
                key.name,
                parse::get_enum(doc, key.section, key.field, allowed)?,
            ))
        });
        Self(set.collect())
    }
}

impl UserConfig {
    /// The `[lanes]`/`[ask]` value the user file sets for `name`, if any.
    pub fn configured_effort(&self, name: &str) -> Option<&str> {
        self.efforts.0.get(name).map(String::as_str)
    }

    pub(super) fn effort_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        EFFORT_KEYS.iter().find(|key| key.name == spec.name)?;
        let set = self.configured_effort(spec.name);
        let value = set.unwrap_or_else(|| default_effort(spec.name));
        Some((ConfigValue::Text(value.to_owned()), self.origin_of(set)))
    }

    /// Render the resolved `[ask]` or `[lanes]` section with a final newline.
    pub(super) fn efforts_toml(&self, section: &str) -> String {
        let mut output = format!("[{section}]\n");
        for key in EFFORT_KEYS.iter().filter(|key| key.section == section) {
            // An unset key stays commented: written out, a lane value would
            // also apply to mechanical units, which otherwise run lower.
            let set = self.configured_effort(key.name);
            let comment = if set.is_some() { "" } else { "# " };
            let value = set.unwrap_or_else(|| default_effort(key.name));
            let literal = ConfigValue::Text(value.to_owned()).to_toml_literal();
            let _ = writeln!(output, "{comment}{} = {literal}", key.field);
        }
        output
    }
}

#[cfg(test)]
mod tests;

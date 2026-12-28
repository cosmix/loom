//! Hosted planner values explicitly set in the user-tier `[plan]` table.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;

use super::keys::ValueKind;
use super::keys_hosted::{is_operator_key, HOSTED_KEYS};
use super::workspace::Workspace;
use super::{parse, ConfigValue, KeySpec, Origin};

pub(crate) struct Tiers {
    pub(crate) user: Option<toml::Value>,
    pub(crate) project: Option<toml::Value>,
}

impl Tiers {
    pub(super) fn read(base: &Path, section: &str) -> Result<Self> {
        let user = super::read_user_toml()?.and_then(|doc| doc.get(section).cloned());
        let project =
            Workspace::open(base)?.and_then(|workspace| workspace.raw_section(section).cloned());
        Ok(Self { user, project })
    }
}

/// Read the raw planner settings from both files for per-key validation.
pub(crate) fn read_tiers(base: &Path) -> Result<Tiers> {
    Tiers::read(base, "plan")
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct HostedPlanSection {
    values: BTreeMap<&'static str, ConfigValue>,
}

impl HostedPlanSection {
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        let mut values = BTreeMap::new();
        for key in HOSTED_KEYS {
            let (section, field) = (key.section, key.field);
            let value = match key.kind {
                ValueKind::Bool => parse::get_bool(doc, section, field).map(ConfigValue::Bool),
                ValueKind::Number => parse::get_u32(doc, section, field).map(ConfigValue::Number),
                ValueKind::Enum(allowed) => {
                    parse::get_enum(doc, section, field, allowed).map(ConfigValue::Text)
                }
                ValueKind::String | ValueKind::List => {
                    parse::get_string(doc, section, field).map(ConfigValue::Text)
                }
            };
            if let Some(value) = value {
                values.insert(key.name, value);
            }
        }
        Self { values }
    }

    pub(super) fn value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        if !is_operator_key(spec) {
            return None;
        }
        Some(match self.values.get(spec.name) {
            Some(value) => (value.clone(), Origin::Set),
            None => (hosted_default(spec.name), Origin::Default),
        })
    }
}

// Provider-specific and path defaults are resolved at hosted startup.
fn hosted_default(name: &str) -> ConfigValue {
    match name {
        "plan.port" => ConfigValue::Number(7272),
        "plan.provider" => ConfigValue::Text("none".into()),
        "plan.identity" => ConfigValue::Text("headers".into()),
        "plan.version_pause_secs" => ConfigValue::Number(45),
        "plan.inbox_read_days" => ConfigValue::Number(30),
        "plan.claude_turns" => ConfigValue::Number(4),
        "plan.web_fetch_mode" => ConfigValue::Text("ask".into()),
        "plan.summaries_auto" => ConfigValue::Bool(true),
        _ => ConfigValue::Text(String::new()),
    }
}

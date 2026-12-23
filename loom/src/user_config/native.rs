//! User preferences for native subagents.

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct NativeSection {
    codex_subagents: Option<bool>,
    agy_subagents: Option<bool>,
}

impl NativeSection {
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        Self {
            codex_subagents: parse::get_bool(doc, "native", "codex_subagents"),
            agy_subagents: parse::get_bool(doc, "native", "agy_subagents"),
        }
    }
}

impl UserConfig {
    /// Whether the user allows Codex subagents after a successful probe. Defaults to true.
    pub fn native_codex_subagents(&self) -> bool {
        self.native.codex_subagents.unwrap_or(true)
    }

    /// Whether the user allows agy subagents after a successful probe. Defaults to true.
    pub fn native_agy_subagents(&self) -> bool {
        self.native.agy_subagents.unwrap_or(true)
    }

    pub(super) fn native_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        match spec.name {
            "native.codex_subagents" => Some((
                ConfigValue::Bool(self.native_codex_subagents()),
                self.origin_of(self.native.codex_subagents),
            )),
            "native.agy_subagents" => Some((
                ConfigValue::Bool(self.native_agy_subagents()),
                self.origin_of(self.native.agy_subagents),
            )),
            _ => None,
        }
    }

    pub(super) fn native_toml(&self) -> String {
        format!(
            "[native]\nagy_subagents = {}\ncodex_subagents = {}\n",
            self.native_agy_subagents(),
            self.native_codex_subagents(),
        )
    }
}

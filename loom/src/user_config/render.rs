//! Introspection and rendering for [`UserConfig`]: resolving a single key's
//! value + origin for `loom config -k`/`--list`, and rendering the whole
//! resolved config as TOML for `loom config --print`.
//!
//! Split out of `mod.rs` to keep that file under Rule 17's 400-line limit —
//! adding the `pressure.*` keys pushed the combined getters/parsing/rendering
//! surface over budget. `mod.rs` keeps the struct, the loaders, and the
//! resolved getters; this file owns everything that turns those getters into
//! operator-facing text, plus [`UserConfig::origin_of`], which `pressure.rs`
//! and `models.rs` reuse for their own sections' keys.

use super::{ConfigValue, KeySpec, Origin, UserConfig};

impl UserConfig {
    /// The typed value and origin for `spec`, for `loom config --list` and
    /// `loom config -k <key>`.
    pub fn value_of(&self, spec: &KeySpec) -> (ConfigValue, Origin) {
        if let Some(resolved) = self.plan_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.pressure_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.models_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.effort_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.docs_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.guard_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.ceilings_value_of(spec) {
            return resolved;
        }
        if let Some(resolved) = self.native_value_of(spec) {
            return resolved;
        }
        match spec.name {
            "update.check" => (
                ConfigValue::Bool(self.update_check()),
                self.origin_of(self.update_check),
            ),
            "update.check_interval_hours" => (
                ConfigValue::Number(self.update_check_interval_hours()),
                self.origin_of(self.update_check_interval_hours),
            ),
            "context.ceiling_tokens" => (
                ConfigValue::Number(self.context_ceiling_tokens()),
                self.origin_of(self.context_ceiling_tokens),
            ),
            other => unreachable!("value_of: {other} is not in keys::KEYS"),
        }
    }

    pub(super) fn origin_of<T>(&self, set: Option<T>) -> Origin {
        if set.is_some() {
            Origin::Set
        } else {
            Origin::Default
        }
    }

    /// The fully resolved config (every key, its effective value) as TOML,
    /// with sections in alphabetical order as rendered by `loom config --print`.
    pub fn to_toml_string(&self) -> String {
        format!(
            "{}\n{}\n[context]\nceiling_tokens = {}\n\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n[update]\ncheck = {}\ncheck_interval_hours = {}\n",
            self.efforts_toml("ask"),
            self.ceilings_toml(),
            ConfigValue::Number(self.context_ceiling_tokens()).to_toml_literal(),
            self.docs_toml(),
            self.guard_toml(),
            self.efforts_toml("lanes"),
            self.models_toml(),
            self.native_toml(),
            self.plan_toml(),
            self.pressure_toml(),
            ConfigValue::Bool(self.update_check()).to_toml_literal(),
            ConfigValue::Number(self.update_check_interval_hours()).to_toml_literal(),
        )
    }
}

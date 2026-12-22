//! The `[ceilings]` section of `~/.loom/config.toml` and
//! `<repo>/.loom/work/config.toml`: concurrency caps such as
//! `ceilings.check_commands`, which bounds how many project check commands
//! loom runs at once.

use std::path::Path;

use super::{parse, ConfigValue, KeySpec, Origin, UserConfig};

/// Default number of project check commands loom runs at once.
pub const DEFAULT_CHECK_COMMANDS: u32 = 4;

/// Maximum accepted value for `ceilings.check_commands`. The bound guards
/// against a typo that would open thousands of lock files.
pub const MAX_CHECK_COMMANDS: u32 = 256;

/// The `[ceilings]` section as the user config file set it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct CeilingsSection {
    check_commands: Option<u32>,
}

impl CeilingsSection {
    /// Parse the `[ceilings]` keys out of `doc`.
    pub(super) fn parse(doc: &parse::Doc) -> Self {
        Self {
            check_commands: parse::get_u32(doc, "ceilings", "check_commands"),
        }
    }
}

impl UserConfig {
    /// The `ceilings.check_commands` user-tier value, or
    /// `DEFAULT_CHECK_COMMANDS` (4) when unset.
    pub fn ceiling_check_commands(&self) -> u32 {
        self.ceilings
            .check_commands
            .unwrap_or(DEFAULT_CHECK_COMMANDS)
    }

    /// The typed value and origin for a `ceilings.*` key, or `None` when
    /// `spec` is not one — the arm `UserConfig::value_of` delegates to.
    pub(super) fn ceilings_value_of(&self, spec: &KeySpec) -> Option<(ConfigValue, Origin)> {
        match spec.name {
            "ceilings.check_commands" => Some((
                ConfigValue::Number(self.ceiling_check_commands()),
                self.origin_of(self.ceilings.check_commands),
            )),
            _ => None,
        }
    }

    /// The `[ceilings]` block of `loom config --print`. Ends with a single
    /// newline — [`UserConfig::to_toml_string`] supplies the blank line
    /// separating sections.
    pub(super) fn ceilings_toml(&self) -> String {
        format!(
            "[ceilings]\ncheck_commands = {}\n",
            ConfigValue::Number(self.ceiling_check_commands()).to_toml_literal(),
        )
    }
}

fn project_check_commands(work_dir: &Path) -> Option<u32> {
    let doc = crate::fs::work_dir::read_config(work_dir).ok()?;
    let int = doc.get("ceilings")?.get("check_commands")?.as_integer()?;
    let value = u32::try_from(int).ok()?;
    (1..=MAX_CHECK_COMMANDS).contains(&value).then_some(value)
}

/// The `ceilings.check_commands` ceiling in force for `work_dir`
/// (`.loom/work`): the project file's integer when in `1..=MAX_CHECK_COMMANDS`,
/// else the user config's value, else [`DEFAULT_CHECK_COMMANDS`]. Never fails,
/// reads both files on every call, and returns at least 1.
#[allow(dead_code)] // read by the slot taker of stage check-concurrency, which removes this allow
pub(crate) fn check_commands_in_force(work_dir: &Path) -> usize {
    let value = project_check_commands(work_dir)
        .unwrap_or_else(|| UserConfig::load().ceiling_check_commands());
    (value as usize).max(1)
}

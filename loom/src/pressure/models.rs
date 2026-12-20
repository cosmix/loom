//! Resolves the eight per-slot model/effort values one `loom pressure` run
//! spawns with.
//!
//! Each slot is independently selectable, precedence CLI flag > project
//! `.loom/work/config.toml` `[pressure]` > operator's `~/.loom/config.toml`
//! `[pressure]` > built-in default — the same precedence
//! [`crate::user_config::UserConfig`]'s other resolved getters follow, just
//! spread across eight getters and a fourth (project) tier instead of one.

use std::path::Path;
use std::time::Duration;

use crate::cli::types_pressure::PressureModelFlags;
use crate::fs::work_dir::{read_pressure_config, PressureConfig, WorkDir};
use crate::user_config::UserConfig;

/// The eight model/effort slots one pressure run spawns with, each resolved
/// flag > project `[pressure]` > user `[pressure]` > built-in default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PressureModels {
    /// Claude model for the `/pressure` step.
    pub claude: String,
    /// Claude reasoning effort for the `/pressure` step.
    pub claude_effort: String,
    /// Codex model for the `$pressure` step.
    pub codex: String,
    /// Codex reasoning effort for the `$pressure` step.
    pub codex_effort: String,
    /// Claude model for the `/address` step.
    pub address: String,
    /// Claude reasoning effort for the `/address` step.
    pub address_effort: String,
    /// agy model family for the agy review.
    pub agy: String,
    /// agy effort for the agy review.
    pub agy_effort: String,
}

/// Resolve one slot: the flag, else the project value, else the user value —
/// which itself already collapses "user set it" and "built-in default".
fn slot(flag: Option<String>, project: Option<&str>, user: &str) -> String {
    flag.or_else(|| project.map(str::to_string))
        .unwrap_or_else(|| user.to_string())
}

impl PressureModels {
    /// Resolve all eight slots. `project` and `user` are passed in (rather than
    /// read here) so tests can exercise precedence against constructed
    /// configs without touching the filesystem — `PressureConfig::default()`
    /// and `UserConfig::default()` give all-defaults.
    pub fn resolve(
        flags: PressureModelFlags,
        project: &PressureConfig,
        user: &UserConfig,
    ) -> PressureModels {
        PressureModels {
            claude: slot(
                flags.claude_model,
                project.claude_model(),
                user.pressure_claude_model(),
            ),
            claude_effort: slot(
                flags.claude_effort,
                project.claude_effort(),
                user.pressure_claude_effort(),
            ),
            codex: slot(
                flags.codex_model,
                project.codex_model(),
                user.pressure_codex_model(),
            ),
            codex_effort: slot(
                flags.codex_effort,
                project.codex_effort(),
                user.pressure_codex_effort(),
            ),
            address: slot(
                flags.address_model,
                project.address_model(),
                user.pressure_address_model(),
            ),
            address_effort: slot(
                flags.address_effort,
                project.address_effort(),
                user.pressure_address_effort(),
            ),
            agy: slot(
                flags.agy_model,
                project.agy_model(),
                user.pressure_agy_model(),
            ),
            agy_effort: slot(
                flags.agy_effort,
                project.agy_effort(),
                user.pressure_agy_effort(),
            ),
        }
    }
}

/// Resolve model slots using the project and user configuration for `root`.
pub fn resolve_for(root: &Path, flags: PressureModelFlags) -> PressureModels {
    PressureModels::resolve(flags, &project_pressure_config(root), &UserConfig::load())
}

/// The project tier for a run: `.loom/work/config.toml`'s `[pressure]`
/// section when `root` has a workspace, else nothing set. A repo that never
/// ran `loom init` has no workspace, and `loom pressure` still works there -
/// so an absent workspace is "no project tier", not an error.
pub fn project_pressure_config(root: &Path) -> PressureConfig {
    WorkDir::new(root)
        .ok()
        .map(|work_dir| read_pressure_config(work_dir.root()))
        .unwrap_or_default()
}

/// Rounds one pressure run executes: `--rounds`, else project
/// `[pressure] rounds`, else user `[pressure] rounds`, else the built-in.
pub fn resolve_rounds(flag: Option<u32>, project: &PressureConfig, user: &UserConfig) -> u32 {
    flag.or_else(|| project.rounds())
        .unwrap_or_else(|| user.pressure_rounds())
}

/// How long a step may show no progress: project `[pressure]
/// step_timeout_secs`, else user `[pressure] step_timeout_secs`, else the
/// built-in.
pub fn resolve_step_timeout(project: &PressureConfig, user: &UserConfig) -> Duration {
    let seconds = project
        .step_timeout_secs()
        .unwrap_or_else(|| user.pressure_step_timeout_secs());
    Duration::from_secs(u64::from(seconds))
}

/// The idle limit for a run at `root`, from its project and user configuration.
pub fn step_timeout_for(root: &Path) -> Duration {
    resolve_step_timeout(&project_pressure_config(root), &UserConfig::load())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_resolve_flag_then_project_then_user_then_default() {
        let user = crate::user_config::parse_document("[pressure]\nrounds = 3\n").unwrap();
        let project = PressureConfig::from_section_toml("rounds = 4\n").unwrap();
        let none = PressureConfig::default();
        assert_eq!(resolve_rounds(Some(5), &project, &user), 5);
        assert_eq!(resolve_rounds(None, &project, &user), 4);
        assert_eq!(resolve_rounds(None, &none, &user), 3);
        assert_eq!(resolve_rounds(None, &none, &UserConfig::default()), 1);
    }

    #[test]
    fn a_zero_project_rounds_falls_through() {
        let project = PressureConfig::from_section_toml("rounds = 0\n").unwrap();
        assert_eq!(resolve_rounds(None, &project, &UserConfig::default()), 1);
    }

    #[test]
    fn step_timeout_resolves_project_then_user_then_default() {
        let user =
            crate::user_config::parse_document("[pressure]\nstep_timeout_secs = 90\n").unwrap();
        let project = PressureConfig::from_section_toml("step_timeout_secs = 45\n").unwrap();
        let none = PressureConfig::default();
        let seconds = |project, user| resolve_step_timeout(project, user).as_secs();
        assert_eq!(seconds(&project, &user), 45);
        assert_eq!(seconds(&none, &user), 90);
        assert_eq!(seconds(&none, &UserConfig::default()), 1800);
    }

    #[test]
    fn a_zero_project_step_timeout_falls_through() {
        let project = PressureConfig::from_section_toml("step_timeout_secs = 0\n").unwrap();
        let timeout = resolve_step_timeout(&project, &UserConfig::default());
        assert_eq!(timeout, Duration::from_secs(1800));
    }

    fn flags() -> PressureModelFlags {
        PressureModelFlags::default()
    }

    #[test]
    fn all_defaults_when_nothing_set() {
        let models =
            PressureModels::resolve(flags(), &PressureConfig::default(), &UserConfig::default());
        assert_eq!(models.claude, "opus");
        assert_eq!(models.claude_effort, "high");
        assert_eq!(models.codex, "gpt-6.2-sol");
        assert_eq!(models.codex_effort, "high");
        assert_eq!(models.address, "opus");
        assert_eq!(models.address_effort, "high");
    }

    #[test]
    fn user_config_set_flag_absent_uses_user_config() {
        let toml = "[pressure]\nclaude_model = \"fable\"\ncodex_model = \"gpt-6.3-astra\"\naddress_model = \"sonnet\"\n";
        let user = crate::user_config::parse_document(toml).unwrap();
        let models = PressureModels::resolve(flags(), &PressureConfig::default(), &user);
        assert_eq!(models.claude, "fable");
        assert_eq!(models.codex, "gpt-6.3-astra");
        assert_eq!(models.address, "sonnet");
    }

    #[test]
    fn flag_overrides_both_config_tiers() {
        let toml = "[pressure]\nclaude_model = \"fable\"\ncodex_model = \"gpt-6.3-astra\"\naddress_model = \"sonnet\"\n";
        let user = crate::user_config::parse_document(toml).unwrap();
        let project = PressureConfig::from_section_toml("claude_model = \"haiku\"\n").unwrap();
        let mut f = flags();
        f.claude_model = Some("opus".to_string());
        f.codex_model = Some("gpt-6-luna".to_string());
        f.address_model = Some("opus".to_string());
        let models = PressureModels::resolve(f, &project, &user);
        assert_eq!(models.claude, "opus");
        assert_eq!(models.codex, "gpt-6-luna");
        assert_eq!(models.address, "opus");
    }

    #[test]
    fn address_slot_is_independent_of_pressure_slot() {
        // A flag on --claude-model alone must not leak into address, and vice
        // versa - the two Claude slots are separate steps in the pipeline.
        let mut f = flags();
        f.claude_model = Some("fable".to_string());
        let models = PressureModels::resolve(f, &PressureConfig::default(), &UserConfig::default());
        assert_eq!(models.claude, "fable");
        assert_eq!(models.address, "opus");

        let mut f = flags();
        f.address_model = Some("sonnet".to_string());
        let models = PressureModels::resolve(f, &PressureConfig::default(), &UserConfig::default());
        assert_eq!(models.claude, "opus");
        assert_eq!(models.address, "sonnet");
    }

    #[test]
    fn project_value_beats_user_file() {
        let user_toml = "[pressure]\nclaude_model = \"fable\"\n";
        let user = crate::user_config::parse_document(user_toml).unwrap();
        let project = PressureConfig::from_section_toml("claude_model = \"sonnet\"\n").unwrap();
        let models = PressureModels::resolve(flags(), &project, &user);
        assert_eq!(models.claude, "sonnet");
    }

    #[test]
    fn flag_beats_project_value() {
        let project = PressureConfig::from_section_toml("claude_model = \"sonnet\"\n").unwrap();
        let mut f = flags();
        f.claude_model = Some("haiku".to_string());
        let models = PressureModels::resolve(f, &project, &UserConfig::default());
        assert_eq!(models.claude, "haiku");
    }

    #[test]
    fn key_omitted_by_project_falls_through_to_user_file_not_builtin() {
        // The project section sets only claude_model - codex_model must fall
        // through to the user file's value, not skip straight to the built-in.
        let user_toml = "[pressure]\ncodex_model = \"gpt-6.3-astra\"\n";
        let user = crate::user_config::parse_document(user_toml).unwrap();
        let project = PressureConfig::from_section_toml("claude_model = \"sonnet\"\n").unwrap();
        let models = PressureModels::resolve(flags(), &project, &user);
        assert_eq!(models.claude, "sonnet");
        assert_eq!(models.codex, "gpt-6.3-astra");
    }

    #[test]
    fn every_effort_slot_is_independent_of_every_model_slot() {
        let project = PressureConfig::from_section_toml(
            "claude_effort = \"low\"\ncodex_effort = \"medium\"\naddress_effort = \"low\"\n",
        )
        .unwrap();
        let models = PressureModels::resolve(flags(), &project, &UserConfig::default());
        // Efforts come from the project tier...
        assert_eq!(models.claude_effort, "low");
        assert_eq!(models.codex_effort, "medium");
        assert_eq!(models.address_effort, "low");
        // ...while every model slot is untouched, still on the built-in.
        assert_eq!(models.claude, "opus");
        assert_eq!(models.codex, "gpt-6.2-sol");
        assert_eq!(models.address, "opus");
    }
}

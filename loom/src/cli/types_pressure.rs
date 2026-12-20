//! `loom pressure` CLI args: pressure-test a plan with Claude, Codex and agy
//! review rounds.
//!
//! `Commands::Pressure` wraps [`PressureArgs`] as a tuple variant
//! (`Pressure(PressureArgs)`), the same shape `Commands::Config` uses for
//! [`super::types_config::ConfigArgs`].

/// Value parser for a codex model flag: lists [`crate::codex::CODEX_MODELS`]
/// in `--help` and completions, and yields the model a superseded id resolves
/// to (see [`crate::codex::resolve_codex_model`]).
#[derive(Clone)]
pub struct CodexModelParser(clap::builder::PossibleValuesParser);

impl Default for CodexModelParser {
    fn default() -> Self {
        Self(clap::builder::PossibleValuesParser::new(
            crate::codex::CODEX_MODELS,
        ))
    }
}

impl clap::builder::TypedValueParser for CodexModelParser {
    type Value = String;

    fn parse_ref(
        &self,
        cmd: &clap::Command,
        arg: Option<&clap::Arg>,
        value: &std::ffi::OsStr,
    ) -> Result<String, clap::Error> {
        let resolved = value.to_str().and_then(crate::codex::resolve_codex_model);
        let value = resolved.map_or(value, std::ffi::OsStr::new);
        self.0.parse_ref(cmd, arg, value)
    }

    fn possible_values(
        &self,
    ) -> Option<Box<dyn Iterator<Item = clap::builder::PossibleValue> + '_>> {
        self.0.possible_values()
    }
}

/// Flags for `loom pressure`.
#[derive(Debug, clap::Args)]
#[command(
    after_help = "The Codex review is skipped when codex or its pressure skill is not installed, and the agy review when agy is unavailable; /address is skipped when neither reviews."
)]
pub struct PressureArgs {
    /// Path to the plan file (repo-relative or absolute; a bare filename
    /// resolves under doc/plans/)
    pub plan: String,

    /// Number of pressure/address rounds to run, at least 1 (default: 1, or pressure.rounds)
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    pub rounds: Option<u32>,

    /// Print the planned steps without spawning Claude, Codex or agy
    #[arg(long)]
    pub dry_run: bool,

    #[command(flatten)]
    pub models: PressureModelFlags,
}

/// The eight per-invocation model/effort overrides for one pressure run. Each
/// beats both config tiers; an omitted flag falls through to
/// `.loom/work/config.toml`, then `~/.loom/config.toml`, then the built-in.
#[derive(clap::Args, Debug, Clone, Default)]
pub struct PressureModelFlags {
    /// Claude model for the /pressure step (default: opus, or pressure.claude_model)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::claude::CLAUDE_MODELS))]
    pub claude_model: Option<String>,

    /// Claude reasoning effort for the /pressure step (default: high, or pressure.claude_effort)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::models::stage::ALLOWED_REASONING_EFFORTS))]
    pub claude_effort: Option<String>,

    /// Codex model for the $pressure step (default: gpt-6.2-sol, or pressure.codex_model); falls back within its family when unavailable
    #[arg(long, value_parser = CodexModelParser::default())]
    pub codex_model: Option<String>,

    /// Codex reasoning effort for the $pressure step (default: high, or pressure.codex_effort)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::codex::CODEX_EFFORTS))]
    pub codex_effort: Option<String>,

    /// Claude model for the /address step (default: opus, or pressure.address_model)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::claude::CLAUDE_MODELS))]
    pub address_model: Option<String>,

    /// Claude reasoning effort for the /address step (default: high, or pressure.address_effort)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::models::stage::ALLOWED_REASONING_EFFORTS))]
    pub address_effort: Option<String>,

    /// Agy model for the agy review (default: gemini-4-carbon, or pressure.agy_model)
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::agy::AGY_MODELS))]
    pub agy_model: Option<String>,

    /// Agy effort for the agy review (default: high, or pressure.agy_effort); checked against the model when the run starts
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(crate::agy::AGY_EFFORTS))]
    pub agy_effort: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        flags: PressureModelFlags,
    }

    fn parse_model(id: &str) -> Result<Option<String>, clap::Error> {
        Cli::try_parse_from(["loom", "--codex-model", id]).map(|cli| cli.flags.codex_model)
    }

    #[test]
    fn codex_model_flag_resolves_a_superseded_id() {
        assert_eq!(
            parse_model("gpt-0.1-astra").unwrap().as_deref(),
            Some(crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA)
        );
        assert_eq!(
            parse_model(crate::codex::CODEX_IMPLEMENTER_MODEL_SOL)
                .unwrap()
                .as_deref(),
            Some(crate::codex::CODEX_IMPLEMENTER_MODEL_SOL)
        );
    }

    #[test]
    fn codex_model_flag_rejects_an_id_that_does_not_resolve() {
        assert!(parse_model("gpt-0.1-nova").is_err());
        assert!(parse_model("gpt-999-astra").is_err());
    }

    #[test]
    fn agy_effort_flag_rejects_an_effort_agy_does_not_name() {
        assert!(Cli::try_parse_from(["loom", "--agy-effort", "max"]).is_err());
        let cli = Cli::try_parse_from(["loom", "--agy-effort", "xhigh"]).unwrap();
        assert_eq!(cli.flags.agy_effort.as_deref(), Some("xhigh"));
    }

    #[test]
    fn agy_model_flag_lists_the_three_models() {
        let mut command = <Cli as clap::CommandFactory>::command();
        let help = command.render_long_help().to_string();
        for model in crate::agy::AGY_MODELS {
            assert!(help.contains(model), "{model} missing from help");
        }
        assert!(Cli::try_parse_from(["loom", "--agy-model", "gemini-9"]).is_err());
    }

    #[test]
    fn codex_model_flag_still_lists_the_current_ids() {
        let mut command = <Cli as clap::CommandFactory>::command();
        let help = command.render_long_help().to_string();
        for model in crate::codex::CODEX_MODELS {
            assert!(help.contains(model), "{model} missing from help");
        }
    }
}

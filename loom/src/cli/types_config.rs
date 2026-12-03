//! `loom config` CLI args for user and project settings.
//!
//! `Commands::Config` wraps [`ConfigArgs`] as a tuple variant (`Config(ConfigArgs)`).

/// Flags for `loom config`.
#[derive(Debug, clap::Args)]
pub struct ConfigArgs {
    /// Config key to read, or to write when a value follows (e.g. update.check_interval_hours)
    #[arg(short = 'k', long = "key")]
    pub key: Option<String>,

    /// New value for --key; omit to print the key's current value
    #[arg(requires = "key")]
    pub value: Option<String>,

    /// List every key with its effective value and source (project, user, or default)
    #[arg(long, conflicts_with_all = ["key", "value"])]
    pub list: bool,

    /// Print the effective config as TOML, with project settings overriding user settings
    #[arg(long, conflicts_with_all = ["key", "value", "list"])]
    pub print: bool,

    /// Write to the project's .loom/work/config.toml instead of the user config
    #[arg(long, requires = "value", conflicts_with_all = ["list", "print"])]
    pub project: bool,
}

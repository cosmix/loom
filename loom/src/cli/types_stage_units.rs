//! `loom stage units` subcommands: the unit claims of a stage.

use crate::validation::clap_id_validator;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum UnitsCommands {
    /// Print the stage's unit claim record: each unit's state, its failures,
    /// and the amend command for a held unit
    Show {
        /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,
    },

    /// Replace a unit's claims and check them again; a unit whose claims
    /// resolve is released. A stage session relays it to the daemon; the plan
    /// file is never rewritten. A flag you do not pass keeps the unit's
    /// current value for that claim; an empty value (`--changes ""`) clears it.
    Amend {
        /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
        #[arg(value_parser = clap_id_validator)]
        stage_id: String,

        /// Unit ID, as in the plan's `units` list
        #[arg(value_parser = clap_id_validator)]
        unit_id: String,

        /// A path the unit owns. Repeatable.
        #[arg(long, value_name = "PATH")]
        owns: Vec<String>,

        /// A symbol the unit creates. Repeatable.
        #[arg(long, value_name = "SYMBOL")]
        creates: Vec<String>,

        /// A symbol the unit changes. Repeatable.
        #[arg(long, value_name = "SYMBOL")]
        changes: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::types::{Cli, Commands, StageCommands};
    use clap::Parser;

    #[test]
    fn units_amend_collects_repeated_flags() {
        let argv = [
            "loom",
            "stage",
            "units",
            "amend",
            "s1",
            "u-py",
            "--owns",
            "src/a.py",
            "--owns",
            "src/b.py",
            "--creates",
            "load_args",
            "--changes",
            "parse_args",
        ];
        let cli = Cli::try_parse_from(argv).unwrap();
        let Commands::Stage {
            command:
                StageCommands::Units {
                    command:
                        UnitsCommands::Amend {
                            stage_id,
                            unit_id,
                            owns,
                            creates,
                            changes,
                        },
                },
        } = cli.command
        else {
            panic!("units amend parsed as another command");
        };
        assert_eq!((stage_id.as_str(), unit_id.as_str()), ("s1", "u-py"));
        assert_eq!(owns, ["src/a.py", "src/b.py"]);
        assert_eq!(creates, ["load_args"]);
        assert_eq!(changes, ["parse_args"]);
    }
}

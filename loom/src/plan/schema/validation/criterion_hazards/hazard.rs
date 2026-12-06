//! The hazards a stage command can carry and the text each one reports.

use crate::fs::docs_root::DocsRoot;

/// A hazard found in a stage command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Hazard {
    MaskedExit,
    NegatedSearch,
    HomeFromExpansion,
    BareMktempDir,
    Network(&'static str),
    PlanPath,
    VitestNameFilter,
    PipeStatus,
    RgReplace,
    TestRunnerInWiring,
    HardcodedTmp,
}

impl Hazard {
    /// Errors make the command's result meaningless; the rest are warnings.
    pub(crate) fn is_error(self) -> bool {
        matches!(
            self,
            Self::MaskedExit | Self::HomeFromExpansion | Self::BareMktempDir
        )
    }

    pub(crate) fn message(self) -> String {
        self.message_in(&DocsRoot::default())
    }

    /// The message with the docs root a plan-path hazard names.
    pub(crate) fn message_in(self, root: &DocsRoot) -> String {
        match (self, self.fixed_text()) {
            (_, Some(text)) => text.to_string(),
            (Self::Network(tool), None) => {
                format!(
                    "runs `{tool}`, which needs network access the stage sandbox does not grant"
                )
            }
            (_, None) => format!(
                "reads a path under {}/, which the plan lifecycle renames; check the \
                 code the stage changes instead",
                root.plans().display()
            ),
        }
    }

    /// The report of a hazard that names nothing from the project; `None` for the two that do.
    fn fixed_text(self) -> Option<&'static str> {
        let text = match self {
            Self::MaskedExit => {
                "masks its exit status (a final `|| true`, `|| :`, `|| exit 0`, `; true` or \
                 `; :`), so it passes whatever happens"
            }
            Self::NegatedSearch => {
                "negates a search over a command's output (`! <command> | rg ...`), \
                so it passes whenever that command dies without printing a matching line; run the \
                command for its own exit status, and when only some failures count, have the tool \
                expose a mode for that and test the mode's exit status"
            }
            Self::HomeFromExpansion => {
                "assigns HOME from a variable or command substitution, so tools that keep \
                 toolchains, caches or config under HOME start empty"
            }
            Self::BareMktempDir => {
                "runs a bare `mktemp -d`; write `mktemp -d \"${TMPDIR:-/tmp}/<name>.XXXXXX\"` \
                 so the directory lands in the sandbox's writable TMPDIR"
            }
            Self::Network(_) | Self::PlanPath => return None,
            Self::VitestNameFilter => {
                "filters vitest with -t; a name filter that matches no test still exits 0"
            }
            Self::PipeStatus => "reads PIPESTATUS, which only bash sets; criteria run under sh -c",
            Self::RgReplace => {
                "passes -r to rg, where it means --replace rather than recursive; rg already \
                 recurses"
            }
            Self::TestRunnerInWiring => {
                "runs a test runner inside wiring_tests; wiring tests exercise the built entry \
                 point, and test runs belong in acceptance"
            }
            Self::HardcodedTmp => {
                "hardcodes /tmp/; use \"${TMPDIR:-/tmp}/...\" or a TMPDIR= prefix assignment so \
                 it stays in the sandbox's writable directory"
            }
        };
        Some(text)
    }
}

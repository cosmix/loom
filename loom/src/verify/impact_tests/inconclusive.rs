use std::fmt;

/// Why a run proved nothing.
pub(super) struct Inconclusive {
    why: String,
    environment: bool,
    /// The command the sandbox refused, when one ran: [`Self::note`] names it,
    /// so two selections refused alike keep a note each.
    command: Option<String>,
}

impl Inconclusive {
    /// The sandbox refused `command`: `denial` is the line it printed
    /// (`environment::sandbox_denial`).
    pub(super) fn environment(denial: &str, command: &str) -> Self {
        let mut refused =
            Self::unrunnable(format!("environment failure (sandbox denial: {denial})"));
        refused.command = Some(command.to_string());
        refused
    }

    /// Why, naming the command the sandbox refused when there was one.
    pub(super) fn note(&self) -> String {
        match &self.command {
            Some(command) => format!("{} running `{command}`", self.why),
            None => self.why.clone(),
        }
    }

    /// The checkout lacks an installed environment the runner needs: `why`
    /// says which.
    pub(super) fn missing_dependency(why: String) -> Self {
        Self::unrunnable(why)
    }

    /// A run the checkout's environment cannot do, not a verdict on the code:
    /// a refused sandbox or a missing dependency. [`Self::is_environment`] is
    /// true for it, so a caller can tell it from a run that proved nothing for
    /// another reason.
    fn unrunnable(why: String) -> Self {
        Self {
            why,
            environment: true,
            command: None,
        }
    }

    /// Whether the run could not happen for want of its environment: a refused
    /// sandbox or a missing dependency.
    pub(super) fn is_environment(&self) -> bool {
        self.environment
    }
}

impl From<String> for Inconclusive {
    fn from(why: String) -> Self {
        Self {
            why,
            environment: false,
            command: None,
        }
    }
}

impl fmt::Display for Inconclusive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.why)
    }
}

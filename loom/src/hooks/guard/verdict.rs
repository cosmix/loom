//! What a guard answers.

use super::context::Context;

/// A refusal: the entry prints `[<guard>/<rule>]` followed by `message`
/// verbatim, records a block-ledger row and exits 2. A message that continues
/// the tag line starts with a space; one that starts a new line starts with
/// `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    /// Replaces the invoked guard name in the tag and the ledger row.
    pub guard: Option<&'static str>,
    pub rule: &'static str,
    pub message: String,
    /// The ledger row's subject; the command when `None`.
    pub subject: Option<String>,
    /// The ledger row's tool; `Bash` when `None`.
    pub tool: Option<String>,
}

impl Block {
    pub(crate) fn new(rule: &'static str, message: impl Into<String>) -> Self {
        Block {
            guard: None,
            rule,
            message: message.into(),
            subject: None,
            tool: None,
        }
    }

    /// A block reported under another guard's name.
    pub(crate) fn under(
        guard: &'static str,
        rule: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Block {
            guard: Some(guard),
            ..Block::new(rule, message)
        }
    }

    pub(crate) fn with_subject(self, subject: impl Into<String>) -> Self {
        Block {
            subject: Some(subject.into()),
            ..self
        }
    }

    pub(crate) fn with_tool(self, tool: impl Into<String>) -> Self {
        Block {
            tool: Some(tool.into()),
            ..self
        }
    }
}

/// An allow that replaces the command with `command`; the payload's
/// `timeout` and `description` carry over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pinned {
    pub command: String,
    pub reason: String,
    pub context: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    Allow,
    /// Allow, adding `LOOM_HOOK_WARN: <text>` to the model's context.
    Warn(String),
    Block(Block),
    Pinned(Pinned),
}

/// The command could not be parsed; the entry blocks with rule `unparsed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unparsed;

/// A guard's check.
pub(crate) type GuardFn = fn(&Context) -> Result<Verdict, Unparsed>;

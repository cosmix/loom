//! The provider's protocol reducer behind one interface: the supervisor loop
//! feeds inputs and applies actions without knowing which provider runs.

use crate::native_worker::acp::AcpMachine;
use crate::native_worker::machine::{Action, Input, Machine};
use crate::native_worker::model::Provider;

/// The reducer of one worker's provider protocol.
pub(super) enum Driver {
    /// codex app-server (JSON-RPC threads and turns).
    Codex(Machine),
    /// agy acp (Agent Client Protocol sessions and prompts).
    Agy(AcpMachine),
}

impl Driver {
    pub(super) fn step(&mut self, input: Input) -> Vec<Action> {
        match self {
            Self::Codex(machine) => machine.step(input),
            Self::Agy(machine) => machine.step(input),
        }
    }

    pub(super) fn is_finished(&self) -> bool {
        match self {
            Self::Codex(machine) => machine.is_finished(),
            Self::Agy(machine) => machine.is_finished(),
        }
    }
}

/// "codex app-server" | "agy acp": names the provider process in log and error texts.
pub(super) fn process_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Codex => "codex app-server",
        Provider::Agy => "agy acp",
    }
}

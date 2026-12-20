//! Outbound request-id allocation and response matching.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Initialize,
    ThreadStart,
    TurnStart,
    TurnSteer { message_id: String },
    TurnInterrupt,
}

/// Request ids and what each outstanding request was for; `P` is the
/// provider's own pending kind (Codex uses `Pending`).
#[derive(Debug)]
pub struct Correlator<P = Pending> {
    issued: u64,
    pending: HashMap<u64, P>,
}

impl<P> Default for Correlator<P> {
    fn default() -> Self {
        Self {
            issued: 0,
            pending: HashMap::new(),
        }
    }
}

impl<P> Correlator<P> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, pending: P) -> u64 {
        self.issued += 1;
        self.pending.insert(self.issued, pending);
        self.issued
    }

    pub fn resolve(&mut self, id: u64) -> Option<P> {
        self.pending.remove(&id)
    }

    pub fn outstanding(&self) -> usize {
        self.pending.len()
    }
}

#[cfg(test)]
#[path = "correlate_tests.rs"]
mod tests;

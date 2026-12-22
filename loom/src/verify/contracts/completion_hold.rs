//! What lets a recorded pass stand for a contract of the contract loop
//! (`completion::run_holding`): the identity a contract is recorded under, and
//! the decision, per contract, to run it or to report the recorded pass.

use std::collections::BTreeMap;

use anyhow::{Context, Result};

use super::super::run_dir::ContractRun;
use super::super::store::FreezeRecord;
use super::ContractCheck;
use crate::plan::schema::ContractSpec;
use crate::utils::sha256_hex;
use crate::verify::criteria::ProbeRunner;

/// Sets a contract's definition digest apart from any other digest.
const DEFINITION_TAG: &str = "contract-test";

/// What a contract's result is recorded under. A result holds only while both
/// digests are unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContractIdentity {
    /// The contract as the plan and the freeze define it and the command it
    /// runs; `None` when the runner cannot say, and then nothing holds.
    pub(crate) definition: Option<String>,
    /// The execution identity of the command; `None` where none can be bound.
    pub(crate) execution: Option<String>,
}

/// Decides, per contract, whether a recorded pass stands for it, from its id,
/// its resolved command and its identity: `Some(summary)` holds.
pub(crate) type HoldRule<'a> = &'a dyn Fn(&str, &str, &ContractIdentity) -> Option<String>;

/// The contract check of a run that may hold contracts.
pub(crate) struct HoldingCheck {
    /// The drift, and one verdict per contract that was not held.
    pub(crate) check: ContractCheck,
    /// The summary of each held contract, by id. Nothing ran for these.
    pub(crate) held: BTreeMap<String, String>,
    /// The identity of every contract whose command resolved, held or not.
    pub(crate) identities: BTreeMap<String, ContractIdentity>,
}

impl HoldingCheck {
    /// A check that held nothing and noted no contract's identity.
    pub(crate) fn executed(check: ContractCheck) -> Self {
        Self {
            check,
            held: BTreeMap::new(),
            identities: BTreeMap::new(),
        }
    }
}

/// The holds of one pass over a stage's contracts.
pub(super) struct Holds<'a> {
    /// The digest of the freeze record: another freeze ends every hold.
    freeze: String,
    rule: HoldRule<'a>,
    held: BTreeMap<String, String>,
    identities: BTreeMap<String, ContractIdentity>,
}

impl<'a> Holds<'a> {
    pub(super) fn new(record: &FreezeRecord, rule: HoldRule<'a>) -> Result<Self> {
        let record = serde_json::to_vec(record).context("cannot encode the freeze record")?;
        Ok(Self {
            freeze: sha256_hex(&record),
            rule,
            held: BTreeMap::new(),
            identities: BTreeMap::new(),
        })
    }

    /// Note the identity of `contract`, which `run` would execute, and say
    /// whether a recorded pass stands for it. A contract whose collection has
    /// problems (`collectable` is false) never holds: it fails whatever its
    /// command does.
    pub(super) fn hold(
        &mut self,
        contract: &ContractSpec,
        run: &ContractRun,
        runner: &dyn ProbeRunner,
        collectable: bool,
    ) -> Result<bool> {
        let identity = self.identity(contract, run, runner)?;
        let summary = collectable
            .then(|| (self.rule)(&contract.id, &run.command, &identity))
            .flatten();
        self.identities.insert(contract.id.clone(), identity);
        let holds = summary.is_some();
        if let Some(summary) = summary {
            self.held.insert(contract.id.clone(), summary);
        }
        Ok(holds)
    }

    fn identity(
        &self,
        contract: &ContractSpec,
        run: &ContractRun,
        runner: &dyn ProbeRunner,
    ) -> Result<ContractIdentity> {
        let (probe, execution) = runner
            .identity(&run.command, &run.dir)
            .unwrap_or((None, None));
        let definition = probe
            .map(|probe| self.definition(contract, &probe))
            .transpose()?;
        Ok(ContractIdentity {
            definition,
            execution,
        })
    }

    /// The digest of `contract`, the effective spec, whose command the runner
    /// gives the contract digest `probe`.
    fn definition(&self, contract: &ContractSpec, probe: &str) -> Result<String> {
        let spec = serde_json::to_vec(contract)
            .with_context(|| format!("cannot encode contract '{}'", contract.id))?;
        let parts: [&[u8]; 5] = [
            DEFINITION_TAG.as_bytes(),
            contract.id.as_bytes(),
            probe.as_bytes(),
            &spec,
            self.freeze.as_bytes(),
        ];
        Ok(sha256_hex(&parts.join(&0u8)))
    }

    pub(super) fn into_check(self, check: ContractCheck) -> HoldingCheck {
        HoldingCheck {
            check,
            held: self.held,
            identities: self.identities,
        }
    }
}

#[cfg(test)]
#[path = "completion_hold_tests.rs"]
mod tests;

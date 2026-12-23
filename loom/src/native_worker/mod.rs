//! Native workers: records, protocol and the pure state reducers.

pub mod acp;
pub mod admission;
pub mod boundary;
pub mod bridge;
pub(crate) mod gate;
pub mod ids;
pub mod index;
pub mod machine;
pub mod model;
pub mod prompt;
pub mod protocol;
pub mod proxy;
pub mod runner;
pub mod store;
mod store_io;
pub mod subagent_gate;
pub mod subagent_probe;
pub mod supervisor;

#[cfg(test)]
mod chain_contract_tests;
#[cfg(test)]
mod core_contract_tests;
#[cfg(test)]
mod handoff_contract_tests;
#[cfg(test)]
mod ingress_contract_tests;
#[cfg(test)]
mod journal_contract_tests;
#[cfg(test)]
mod provider_contract_tests;
#[cfg(test)]
mod runner_recover_contract_tests;
#[cfg(test)]
mod runtime_contract_tests;
#[cfg(test)]
mod store_contract_tests;

#[cfg(test)]
mod index_children_contract_tests;
#[cfg(test)]
mod subagent_gate_contract_tests;
#[cfg(test)]
mod subagent_probe_contract_tests;
#[cfg(test)]
mod unit_admission_contract_tests;

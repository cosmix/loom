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
mod provider_contract_tests;
#[cfg(test)]
mod runner_recover_contract_tests;
#[cfg(test)]
mod runtime_contract_tests;
#[cfg(test)]
mod store_contract_tests;

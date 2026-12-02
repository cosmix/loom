//! Confinement pieces shared by the criteria runner and the native worker
//! boundary: read roots, bubblewrap arguments, Seatbelt profile text, the
//! per-command scratch and the fixed tool environment.
#[cfg(target_os = "linux")]
pub(crate) mod bwrap;
pub(crate) mod env;
pub(crate) mod roots;
pub(crate) mod seatbelt;

#[cfg(test)]
mod contract_tests;

#[cfg(target_os = "linux")]
pub(crate) mod pid_namespace;
pub(crate) mod scratch;

#[cfg(target_os = "macos")]
pub(crate) mod developer_tools;

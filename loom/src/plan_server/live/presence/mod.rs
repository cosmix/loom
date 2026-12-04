mod access;
mod claude;
pub mod colours;
#[cfg(test)]
mod contract_tests;
mod entry;
mod follow;
mod install;
mod pointer;
mod registry;
#[cfg(test)]
mod server_contract_tests;
mod service;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_pointer;

pub use crate::plan_server::wire::live_presence::Location;
pub use colours::Colour;
pub use entry::PresenceEntry;
#[cfg(test)]
pub use follow::{FollowNotice, FollowTarget};
pub(super) use install::install_presence;
pub use registry::PresenceRegistry;
pub(in crate::plan_server) use service::dispatch_presence;
pub(super) use service::on_binary;

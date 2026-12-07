mod access;
mod claude;
pub mod colours;
#[cfg(test)]
mod contract_tests;
mod deliver;
mod entry;
mod follow;
mod install;
mod moves;
mod pointer;
mod recolour;
mod registry;
mod replay;
#[cfg(test)]
mod review_contract_tests;
#[cfg(test)]
mod server_contract_tests;
mod service;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_follow;
#[cfg(test)]
mod tests_follow_delivery;
#[cfg(test)]
mod tests_follow_names;
#[cfg(test)]
mod tests_moves;
#[cfg(test)]
mod tests_open_names;
#[cfg(test)]
mod tests_pointer;
#[cfg(test)]
mod tests_replay;
#[cfg(test)]
mod tests_service;

pub use crate::plan_server::wire::live_presence::Location;
pub use colours::Colour;
pub use entry::PresenceEntry;
#[cfg(test)]
pub use follow::{FollowNotice, FollowTarget};
pub(super) use install::install_presence;
pub use registry::PresenceRegistry;
pub(super) use service::on_binary;
pub(in crate::plan_server) use service::{dispatch_presence, profile_changed};

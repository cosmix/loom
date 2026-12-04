//! The planning server's duplex WebSocket: the hub that routes messages to
//! open connections and the loop that serves each one. The upgrade gate
//! (Origin, cookies) runs before this module sees a stream.

pub mod conn;
pub mod dispatch;
pub mod hub;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

pub use hub::PlanHub;

/// Maximum inbound text size in bytes. Solo sockets apply it to binary messages too.
pub const MAX_INBOUND_BYTES: usize = 256 * 1024;

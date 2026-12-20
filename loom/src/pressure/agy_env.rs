//! Where `loom pressure` and `loom ask` read the host: the agy lane, the agy spawn function and
//! the Codex lookup. Tests replace all three for the current thread through
//! [`test_support::install`].

use crate::agy::AgyLane;

use super::agy_review::{spawn_print_run, AgySpawn};
use super::CodexAvailability;

#[cfg(test)]
pub(crate) mod test_support;

/// Whether agy can review on this host ([`crate::agy::agy_lane`]); starts no agy process.
pub(crate) fn agy_lane() -> AgyLane {
    #[cfg(test)]
    if let Some(seam) = test_support::current() {
        return (seam.lane)();
    }
    crate::agy::agy_lane()
}

/// The function that starts one agy print run ([`spawn_print_run`]).
pub(crate) fn agy_spawn() -> AgySpawn {
    #[cfg(test)]
    if let Some(seam) = test_support::current() {
        return seam.spawn;
    }
    |request, stop| spawn_print_run(request, stop)
}

/// The Codex binary and pressure skill of this host ([`CodexAvailability::detect`]).
pub(crate) fn codex_availability() -> CodexAvailability {
    #[cfg(test)]
    if let Some(seam) = test_support::current() {
        return (seam.codex)();
    }
    CodexAvailability::detect()
}

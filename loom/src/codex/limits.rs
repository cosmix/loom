use crate::native_worker::ids::NATIVE_DEADLINE_SECS;

/// Native worker deadline in milliseconds for the stage signal.
pub const UNIT_DEADLINE_MS: u64 = NATIVE_DEADLINE_SECS * 1_000;

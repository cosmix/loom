use crate::native_worker::ids::NATIVE_DEADLINE_SECS;

const WRAPPER_GRACE_MS: u64 = 60_000;

/// The unit deadline that `codex-forward.sh` enforces with `--timeout-ms`.
pub const UNIT_DEADLINE_MS: u64 = NATIVE_DEADLINE_SECS * 1_000;

/// The Bash timeout the forwarder agent passes for its one foreground call,
/// allowing 60 seconds of grace beyond the unit deadline.
pub const WRAPPER_WAIT_MS: u64 = UNIT_DEADLINE_MS + WRAPPER_GRACE_MS;

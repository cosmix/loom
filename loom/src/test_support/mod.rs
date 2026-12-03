//! Shared helpers for crate unit tests.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[cfg(test)]
mod contract_tests;

/// Write `body` to `path` and mark it executable (mode 0755); panics on I/O failure.
pub(crate) fn write_executable(path: &Path, body: &str) {
    // Close the write descriptor before chmod. A concurrent fork could
    // otherwise inherit the descriptor and make a later exec fail with ETXTBSY.
    std::fs::write(path, body).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|err| panic!("chmod {}: {err}", path.display()));
}

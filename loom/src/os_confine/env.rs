//! Environment every confined tool runs with, whichever launcher starts it.
use std::ffi::OsString;
use std::path::Path;

/// No per-user Git configuration, and every temp-directory variable at `tmp`.
pub(crate) fn fixed_tool_env(tmp: &Path) -> [(&'static str, OsString); 4] {
    [
        ("GIT_CONFIG_GLOBAL", OsString::from("/dev/null")),
        ("TMPDIR", tmp.as_os_str().to_os_string()),
        ("TMP", tmp.as_os_str().to_os_string()),
        ("TEMP", tmp.as_os_str().to_os_string()),
    ]
}

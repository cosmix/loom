//! State files that tools other than cargo and rustup keep at a fixed place
//! below `HOME` and fail without, observed with the home read-only. Each is
//! created only for a host that has the tool.
//!
//! - `dart` writes its telemetry settings, a random client id and an event log
//!   to `~/.dart-tool` before any command. Nothing there is run or is a
//!   credential.
//! - `flutter` writes `tool_state` below `~/.config/flutter` before any command:
//!   the revisions last used and which notices were shown. The `settings` file
//!   beside it names the JDK and Android SDK that Flutter runs, so the
//!   directory itself is never granted.

use anyhow::{Context, Result};
use std::io::{ErrorKind, Write};
use std::path::Path;

use super::create_dir;

pub(super) const DART_TELEMETRY: &str = "~/.dart-tool";
pub(super) const FLUTTER_STATE: &str = "~/.config/flutter/tool_state";

/// Flutter reads its state as JSON.
const EMPTY_STATE: &str = "{}\n";

/// Create the state each `installed` tool needs below `home`. Returns what
/// could not be created.
pub(super) fn ensure(home: &Path, installed: impl Fn(&str) -> bool) -> Vec<anyhow::Error> {
    let below_home = |path: &str| home.join(path.trim_start_matches("~/"));
    let mut outcomes = Vec::new();
    // Flutter's own commands report to the same telemetry directory.
    if installed("dart") || installed("flutter") {
        outcomes.push(create_dir(&below_home(DART_TELEMETRY)));
    }
    if installed("flutter") {
        outcomes.push(create_file(&below_home(FLUTTER_STATE), EMPTY_STATE));
    }
    outcomes.into_iter().filter_map(Result::err).collect()
}

/// Create `path` holding `content`, leaving anything already there alone.
fn create_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        create_dir(parent)?;
    }
    let created = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(content.as_bytes()));
    match created {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {
            Err(error).with_context(|| format!("cannot create {}", path.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::PACKAGE_MANAGER_CACHE_WRITE_PATHS;
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn ensure_for(home: &Path, tools: &[&str]) {
        let errors = ensure(home, |program| tools.contains(&program));
        assert!(errors.is_empty(), "{errors:?}");
    }

    #[test]
    fn dart_gets_its_telemetry_directory_and_nothing_else() {
        let home = TempDir::new().unwrap();
        ensure_for(home.path(), &["dart"]);
        assert!(home.path().join(".dart-tool").is_dir());
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
    }

    #[test]
    fn flutter_gets_an_empty_state_file_and_an_existing_one_is_kept() {
        let home = TempDir::new().unwrap();
        ensure_for(home.path(), &["flutter"]);
        let state = home.path().join(".config/flutter/tool_state");
        assert_eq!(fs::read_to_string(&state).unwrap(), "{}\n");
        assert!(home.path().join(".dart-tool").is_dir());

        fs::write(&state, "{\"is-bot\": false}").unwrap();
        ensure_for(home.path(), &["flutter"]);
        assert_eq!(fs::read_to_string(&state).unwrap(), "{\"is-bot\": false}");
    }

    /// Flutter runs the JDK and SDK its `settings` name.
    #[test]
    fn a_session_may_write_flutters_state_and_not_its_settings() {
        for path in [DART_TELEMETRY, FLUTTER_STATE] {
            assert!(PACKAGE_MANAGER_CACHE_WRITE_PATHS.contains(&path));
        }
        assert!(!PACKAGE_MANAGER_CACHE_WRITE_PATHS
            .iter()
            .any(|path| "~/.config/flutter/settings".starts_with(path)));
    }

    #[test]
    fn a_host_without_the_tools_gets_nothing() {
        let home = TempDir::new().unwrap();
        ensure_for(home.path(), &["cargo", "dotnet"]);
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
    }
}

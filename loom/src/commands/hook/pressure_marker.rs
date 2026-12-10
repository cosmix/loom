//! `loom hook pressure-marker <marker>`: the PreToolUse hook `loom pressure`
//! registers on its Claude sessions, so the completion command cannot be
//! refused by the permission mode and leave the driver waiting.

use std::io::{Read, Write};
use std::path::Path;

use anyhow::Result;
use serde_json::Value;

use crate::pressure::instruction::is_marker_command;

/// Far above any marker command's event; a truncated event does not parse.
const MAX_EVENT_BYTES: u64 = 1024 * 1024;

/// Read the event on stdin and allow it when it is exactly the marker command.
/// Anything else prints nothing, which leaves the decision to the session's
/// permission mode. Always succeeds.
pub fn pressure_marker(marker: &Path) -> Result<()> {
    let mut event = String::new();
    let read = std::io::stdin()
        .lock()
        .take(MAX_EVENT_BYTES)
        .read_to_string(&mut event);
    if read.is_ok() {
        if let Some(output) = allow_output(&event, marker) {
            let _ = writeln!(std::io::stdout().lock(), "{output}");
        }
    }
    Ok(())
}

/// The allow answer for a Bash event whose command creates `marker`.
fn allow_output(event: &str, marker: &Path) -> Option<String> {
    let event: Value = serde_json::from_str(event).ok()?;
    if event.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let command = event.get("tool_input")?.get("command")?.as_str()?;
    is_marker_command(command, marker).then(|| {
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "permissionDecisionReason": "This command creates the pressure run's completion marker.",
            }
        })
        .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pressure::instruction::marker_command;

    const MARKER: &str = "/w with space/claude-1.done";

    fn event(tool: &str, command: &str) -> String {
        serde_json::json!({"tool_name": tool, "tool_input": {"command": command}}).to_string()
    }

    #[test]
    fn allows_the_exact_marker_command() {
        let marker = Path::new(MARKER);
        let output = allow_output(&event("Bash", &marker_command(marker)), marker).unwrap();
        let value: Value = serde_json::from_str(&output).unwrap();
        let answer = &value["hookSpecificOutput"];
        assert_eq!(answer["hookEventName"], "PreToolUse");
        assert_eq!(answer["permissionDecision"], "allow");
    }

    #[test]
    fn says_nothing_about_anything_else() {
        let marker = Path::new(MARKER);
        let exact = marker_command(marker);
        for event in [
            event("Bash", &format!("{exact}; id")),
            event("Bash", "ls"),
            event("Write", &exact),
            "not json".to_string(),
            "{}".to_string(),
        ] {
            assert_eq!(allow_output(&event, marker), None, "{event}");
        }
    }
}

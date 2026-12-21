//! Contract for the `retrieval` section of `loom usage --json`: each tool call
//! of a transcript is classified by the program a Bash segment runs, never by
//! a substring of the command text.

#[path = "integration/helpers.rs"]
// only loom_cmd() is used; the shared module serves the integration target
#[allow(dead_code)]
mod helpers;

use std::fs;
use std::path::Path;

use chrono::{Duration, SecondsFormat, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

const SESSION: &str = "retrieval-session";

/// One assistant row whose content is a single `tool_use` block.
fn tool_row(n: usize, name: &str, input: Value) -> String {
    let ts = (Utc::now() - Duration::minutes(30) + Duration::seconds(n as i64))
        .to_rfc3339_opts(SecondsFormat::Secs, true);
    json!({
        "type": "assistant",
        "timestamp": ts,
        "sessionId": SESSION,
        "requestId": format!("req_{n}"),
        "message": {
            "id": format!("msg_{n}"),
            "model": "claude-sonnet-5-6",
            "content": [{
                "type": "tool_use",
                "id": format!("toolu_{n}"),
                "name": name,
                "input": input,
            }],
            "usage": {
                "input_tokens": 10,
                "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 0,
                "output_tokens": 5
            }
        }
    })
    .to_string()
}

/// `<claude>/-repo/<session>.jsonl`: four Bash calls, one Grep, one Read.
fn write_main_transcript(claude: &Path) {
    let bash = |command: &str| json!({ "command": command });
    let rows = [
        tool_row(0, "Bash", bash("loom map --find-all Stage")),
        tool_row(
            1,
            "Bash",
            bash("loom knowledge context --query x --budget-tokens 800"),
        ),
        tool_row(2, "Bash", bash("rg -n 'loom map' src/")),
        tool_row(3, "Bash", bash("loom memory note y")),
        tool_row(4, "Grep", json!({ "pattern": "Stage", "path": "src" })),
        tool_row(5, "Read", json!({ "file_path": "/repo/src/lib.rs" })),
    ];
    let dir = claude.join("-repo");
    fs::create_dir_all(&dir).expect("create project slug directory");
    let body: String = rows.iter().map(|row| format!("{row}\n")).collect();
    fs::write(dir.join(format!("{SESSION}.jsonl")), body).expect("write transcript");
}

fn usage_json(scratch: &TempDir, claude: &Path) -> Value {
    let claude_arg = claude.to_str().expect("utf-8 claude root");
    let output = helpers::loom_cmd()
        .args(["usage", "--json", "--claude-root", claude_arg, "--all"])
        .env("HOME", scratch.path())
        .current_dir(scratch.path())
        .output()
        .expect("run loom usage");
    assert!(
        output.status.success(),
        "loom usage failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "usage stdout must be JSON ({error}): {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

#[test]
fn retrieval_section_classifies_bash_calls_by_program_not_substring() {
    let scratch = TempDir::new().expect("scratch dir");
    let claude = scratch.path().join("claude-projects");
    write_main_transcript(&claude);

    let report = usage_json(&scratch, &claude);

    let total = &report["retrieval"]["total"];
    assert!(total.is_object(), "retrieval.total missing: {report:#}");
    assert_eq!(total["loom_map"], json!(1), "{total:#}");
    assert_eq!(total["knowledge_context"], json!(1), "{total:#}");
    assert_eq!(total["raw_search"], json!(2), "{total:#}");
    assert_eq!(total["file_read"], json!(1), "{total:#}");
    let per_100 = total["lookups_per_100"]
        .as_f64()
        .unwrap_or_else(|| panic!("lookups_per_100 must be a number: {total:#}"));
    assert!((per_100 - 40.0).abs() < 1e-9, "{total:#}");
    assert!(
        report["retrieval"]["groups"].is_array(),
        "retrieval.groups missing: {report:#}"
    );
}

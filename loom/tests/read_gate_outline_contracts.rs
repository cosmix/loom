//! Contract: when an agent reads whole a file of more than 200 lines that a
//! sibling agent of the same session already requested whole, unchanged since,
//! and `loom map --outline` covers it, the read guard's warning hands the agent
//! the outline rows instead of telling it to run the outline itself.

#[path = "integration/helpers.rs"]
// only clear_relay_env(), run_hook_process() and write_executable() are used
#[allow(dead_code)]
mod helpers;

use helpers::{clear_relay_env, run_hook_process, test_support::write_executable};
use loom::fs::permissions::constants as hooks;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

const ROWS: [&str; 2] = [
    "  L1-L40  function  alpha_entry",
    "  L41-L250  struct  BetaState",
];

/// Installs read-guard.sh beside every file it sources, as the installer does.
fn install_guard(dir: &Path) -> PathBuf {
    for (name, content) in [
        ("_bounded.sh", hooks::HOOK_BOUNDED),
        ("_common.sh", hooks::HOOK_COMMON),
        ("_parser.sh", hooks::HOOK_PARSER),
        ("_parser_expand.sh", hooks::HOOK_PARSER_EXPAND),
        ("_parser_scan.sh", hooks::HOOK_PARSER_SCAN),
        ("_identity.sh", hooks::HOOK_IDENTITY),
        ("_stage_lookup.sh", hooks::HOOK_STAGE_LOOKUP),
        ("_containment.sh", hooks::HOOK_CONTAINMENT),
        ("_heartbeat.sh", hooks::HOOK_HEARTBEAT),
        ("_spawn_policy.sh", hooks::HOOK_SPAWN_POLICY),
        ("_read_discipline.sh", hooks::HOOK_READ_DISCIPLINE),
        ("_read_ledger.sh", hooks::HOOK_READ_LEDGER),
        ("read-guard.sh", hooks::HOOK_READ_GUARD),
    ] {
        write_executable(&dir.join(name), content);
    }
    dir.join("read-guard.sh")
}

/// A stand-in loom binary that answers `map --outline <path>` with a header,
/// the two outline rows and a coverage line, and prints nothing otherwise.
fn install_stub_loom(dir: &Path) -> PathBuf {
    let path = dir.join("loom");
    let script = format!(
        "#!/usr/bin/env bash\nif [[ \"$1\" == map && \"$2\" == --outline ]]; then\n\
         printf '%s\\n' '-> Outline: stub' '{}' '{}' 'coverage: full'\nfi\nexit 0\n",
        ROWS[0], ROWS[1]
    );
    write_executable(&path, &script);
    path
}

struct Env {
    hook: PathBuf,
    loom: PathBuf,
    work: PathBuf,
}

/// Runs read-guard.sh for a whole-file Read of `file` by `agent` of stage
/// session `sess-1`, with no live main agent, and returns its stdout.
fn read_whole(env: &Env, agent: &str, file: &Path) -> String {
    let payload = json!({
        "tool_name": "Read",
        "tool_input": {"file_path": file.to_string_lossy()},
        "agent_id": agent,
        "session_id": "payload-sess",
        "cwd": env.work,
    })
    .to_string();
    let mut cmd = Command::new("bash");
    clear_relay_env(&mut cmd)
        .arg(&env.hook)
        .env_remove("LOOM_HOOK_DEBUG")
        .env_remove("COMMIT_FILTER_DEBUG")
        .env_remove("LOOM_MAIN_AGENT_PID")
        .env("LOOM_BIN", &env.loom)
        .env("LOOM_WORK_DIR", &env.work)
        .env("LOOM_SESSION_ID", "sess-1")
        .env("LOOM_STAGE_ID", "stage-1")
        .env("LOOM_HOME", env.work.join("loom-home"))
        .env("TMPDIR", &env.work);
    let output = run_hook_process(&mut cmd, payload.as_bytes());
    assert_eq!(
        output.status.code(),
        Some(0),
        "{agent}: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn warning(stdout: &str) -> String {
    let v: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("no warning JSON in {stdout:?}: {e}"));
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_else(|| panic!("no additionalContext: {v}"))
        .to_string()
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn sibling_read_warning_inlines_outline() {
    let (hooks_dir, stubs, files, work) = (tmp(), tmp(), tmp(), tmp());
    let env = Env {
        hook: install_guard(hooks_dir.path()),
        loom: install_stub_loom(stubs.path()),
        work: work.path().to_path_buf(),
    };
    let file = files.path().join("big.rs");
    fs::write(&file, "line\n".repeat(250)).expect("write file");

    read_whole(&env, "agent-a", &file);
    let warn = collapse(&warning(&read_whole(&env, "agent-b", &file)));

    let outline_at = warn
        .find("Outline:")
        .unwrap_or_else(|| panic!("the sibling warning carries no `Outline:`: {warn}"));
    for row in ROWS {
        assert!(
            warn[outline_at..].contains(&collapse(row)),
            "the sibling warning lacks the outline row {row:?} after `Outline:`: {warn}"
        );
    }
    assert!(
        !warn.contains("loom map --outline"),
        "the warning still tells the agent to run the outline itself: {warn}"
    );
}

fn tmp() -> TempDir {
    TempDir::new().expect("create temp dir")
}

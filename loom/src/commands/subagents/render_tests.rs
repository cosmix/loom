use super::*;
use classify::DEFAULT_DONE_DEBOUNCE_SECS;
use serial_test::serial;
use std::env;

/// Restores cwd on drop, even on panic. Needed because `list`/`harvest`
/// resolve their work dir by walking up from the process cwd, which
/// would otherwise adopt this checkout's own live `.loom/work`.
struct CwdGuard {
    original_dir: PathBuf,
}

impl CwdGuard {
    fn new() -> Self {
        Self {
            original_dir: env::current_dir().unwrap(),
        }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        env::set_current_dir(&self.original_dir).unwrap();
    }
}

/// Isolate the process cwd inside a fresh tempdir for the test's
/// duration, restoring the original cwd on drop. Returned as
/// `(CwdGuard, TempDir)`: declaration order drops the `TempDir` first,
/// which is safe since restoring cwd only needs the ORIGINAL directory
/// to still exist, not the one being left.
fn isolate_cwd() -> (CwdGuard, tempfile::TempDir) {
    let guard = CwdGuard::new();
    let isolated = tempfile::tempdir().unwrap();
    env::set_current_dir(isolated.path()).unwrap();
    (guard, isolated)
}

#[test]
#[serial]
fn list_on_unresolvable_dir_still_succeeds() {
    let (_cwd_guard, _isolated) = isolate_cwd();

    let result = list(
        None,
        Some(PathBuf::from("/nonexistent/subagents/dir")),
        false,
        DEFAULT_DONE_DEBOUNCE_SECS,
    );
    assert!(result.is_ok());
}

#[test]
#[serial]
fn list_accepts_an_explicit_transcript_directory() {
    let (_cwd_guard, _isolated) = isolate_cwd();

    let temp = tempfile::tempdir().unwrap();
    let content = serde_json::json!({
        "type": "assistant",
        "timestamp": (chrono::Utc::now() - chrono::Duration::minutes(4)).to_rfc3339(),
        "message": {"content": [{"type": "text", "text": "finished"}]},
    });
    std::fs::write(
        temp.path().join("agent-ordinary.jsonl"),
        content.to_string(),
    )
    .unwrap();

    let Gathered::Found(summaries) = gather(
        &None,
        &Some(temp.path().to_path_buf()),
        DEFAULT_DONE_DEBOUNCE_SECS,
        None,
        classify::resolve_subagent_ceiling(None),
    ) else {
        panic!("an explicit transcript directory must resolve");
    };
    assert_eq!(summaries[0].state, SubagentState::Done);
    assert!(list(
        None,
        Some(temp.path().to_path_buf()),
        false,
        DEFAULT_DONE_DEBOUNCE_SECS
    )
    .is_ok());
}

#[test]
#[serial]
fn harvest_on_empty_dir_reports_nothing_without_erroring() {
    let (_cwd_guard, _isolated) = isolate_cwd();

    let result = harvest(
        None,
        None,
        Some(PathBuf::from("/nonexistent/subagents/dir")),
        DEFAULT_DONE_DEBOUNCE_SECS,
    );
    assert!(result.is_ok());
}

#[test]
#[serial]
fn harvest_emits_nothing_for_undebounced_text_only_entry() {
    let (_cwd_guard, _isolated) = isolate_cwd();

    let temp = tempfile::tempdir().unwrap();
    let content = format!(
        "{}\n",
        serde_json::json!({
            "type": "assistant",
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "message": {
                "role": "assistant",
                "content": [{"type": "text", "text": "still narrating"}],
            },
        })
    );
    std::fs::write(temp.path().join("agent-x.jsonl"), content).unwrap();

    let Gathered::Found(summaries) = gather(
        &None,
        &Some(temp.path().to_path_buf()),
        DEFAULT_DONE_DEBOUNCE_SECS,
        None,
        classify::resolve_subagent_ceiling(None),
    ) else {
        panic!("an explicit --dir must always resolve");
    };
    assert_eq!(summaries.len(), 1);
    assert!(summaries[0].final_report.is_none());

    let result = harvest(
        None,
        None,
        Some(temp.path().to_path_buf()),
        DEFAULT_DONE_DEBOUNCE_SECS,
    );
    assert!(result.is_ok());
}

#[test]
fn tool_wait_idle_30_minutes_never_harvests_or_settles() {
    let temp = tempfile::tempdir().unwrap();
    let timestamp = (chrono::Utc::now() - chrono::Duration::minutes(30)).to_rfc3339();
    let content = format!(
        "{}\n",
        serde_json::json!({
            "type": "assistant",
            "timestamp": timestamp,
            "message": {
                "role": "assistant",
                "content": [{"type": "tool_use", "name": "Bash", "input": {}}],
            },
        })
    );
    std::fs::write(temp.path().join("agent-x.jsonl"), content).unwrap();

    let Gathered::Found(summaries) = gather(
        &None,
        &Some(temp.path().to_path_buf()),
        DEFAULT_DONE_DEBOUNCE_SECS,
        None,
        classify::resolve_subagent_ceiling(None),
    ) else {
        panic!("an explicit --dir must always resolve");
    };
    assert_eq!(summaries[0].state, SubagentState::ToolWait);
    assert!(summaries[0].final_report.is_none());
}

#[test]
fn gathered_summaries_name_the_parent_from_the_sidecar() {
    let temp = tempfile::tempdir().unwrap();
    for agent in ["child", "orphan"] {
        std::fs::write(temp.path().join(format!("agent-{agent}.jsonl")), "{}\n").unwrap();
    }
    let sidecar = serde_json::json!({"parentAgentId": "a0000000000000001"});
    std::fs::write(
        temp.path().join("agent-child.meta.json"),
        sidecar.to_string(),
    )
    .unwrap();

    let Gathered::Found(summaries) = gather(
        &None,
        &Some(temp.path().to_path_buf()),
        DEFAULT_DONE_DEBOUNCE_SECS,
        None,
        classify::resolve_subagent_ceiling(None),
    ) else {
        panic!("an explicit --dir must always resolve");
    };
    let parent = |id: &str| {
        let summary = summaries.iter().find(|summary| summary.agent_id == id);
        summary.expect("agent listed").parent.clone()
    };
    assert_eq!(parent("child").as_deref(), Some("a0000000000000001"));
    assert_eq!(parent("orphan"), None);
}

#[test]
fn harvest_terminal_failure_evidence_keeps_agent_state_and_reason() {
    let mut summary = super::super::summary::empty("agent-x".into(), 0, None);
    summary.state = SubagentState::Cancelled;
    summary.terminal_reason = Some("operator cancelled".into());

    assert_eq!(
        terminal_failure_evidence(&summary).as_deref(),
        Some("terminal failure evidence: agent=agent-x state=cancelled reason=operator cancelled")
    );
}

#[test]
#[serial]
fn work_dir_resolves_through_a_symlinked_state_root() {
    let (_cwd_guard, isolated) = isolate_cwd();
    // A stage worktree's `.loom/work` is a symlink to the main checkout's
    // state; lifecycle replay refuses evidence under any symlinked component.
    let real = isolated.path().join("main-state");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(real.join("config.toml"), "").unwrap();
    let loom_dir = isolated.path().join(".loom");
    std::fs::create_dir_all(&loom_dir).unwrap();
    std::os::unix::fs::symlink(&real, loom_dir.join("work")).unwrap();

    assert_eq!(
        find_work_dir_quietly(),
        Some(real.canonicalize().unwrap()),
        "the symlinked state root must resolve to its canonical target"
    );
}

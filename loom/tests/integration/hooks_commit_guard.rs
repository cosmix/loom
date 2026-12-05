//! Integration tests for the commit-guard Stop hook's completion checklist.

use loom::fs::permissions::constants::LOOM_HOOKS;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

/// Every hook file in `<temp>/hooks`, and a stage worktree `<temp>/repo/.worktrees/<stage>`
/// whose stage file says Executing.
fn stage_worktree(stage: &str) -> (TempDir, PathBuf, PathBuf) {
    let temp = TempDir::new().expect("create temp dir");
    let hooks = temp.path().join("hooks");
    fs::create_dir_all(&hooks).expect("hooks dir");
    for (name, content) in LOOM_HOOKS {
        fs::write(hooks.join(name), content).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
    let repo = temp.path().join("repo");
    let stages = repo.join(".loom/work/stages");
    fs::create_dir_all(&stages).expect("stages dir");
    fs::write(
        stages.join(format!("{stage}.md")),
        format!("---\nid: {stage}\nstatus: executing\n---\n"),
    )
    .expect("stage file");
    let worktree = repo.join(".worktrees").join(stage);
    fs::create_dir_all(&worktree).expect("worktree dir");
    (temp, hooks.join("commit-guard.sh"), worktree)
}

fn stop_message(hook: &Path, worktree: &Path) -> String {
    let mut command = Command::new("bash");
    super::helpers::clear_relay_env(&mut command);
    command.arg(hook).current_dir(worktree);
    let out = super::helpers::run_hook_process(&mut command, b"{}");
    assert_eq!(out.status.code(), Some(0), "the Stop hook is advisory");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn the_stop_checklist_asks_for_the_verdict_wait_with_a_long_shell_timeout() {
    let (_temp, hook, worktree) = stage_worktree("s1");

    let message = stop_message(&hook, &worktree);

    assert!(message.contains("COMPLETION CHECKLIST"), "{message}");
    for needle in [
        "loom stage verdict s1 --wait 540",
        "shell timeout above 540 s",
    ] {
        assert!(
            message.contains(needle),
            "missing {needle:?} in:\n{message}"
        );
    }
}

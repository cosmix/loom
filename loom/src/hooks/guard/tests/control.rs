use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::json;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::control::{
    caller_is_main, carries_result, check_ids, control_error, default_candidates,
    resolve_trusted_loom, trusted_loom_candidate, worktree_root,
};

fn root_of(path: &str) -> Option<PathBuf> {
    worktree_root(&Context::for_test(
        &[("LOOM_WORKTREE_PATH", path)],
        json!({}),
    ))
}

/// A directory outside the shared temporary directories, which are never trusted.
fn private_dir() -> tempfile::TempDir {
    let base = std::env::current_dir().expect("cwd").join("target");
    std::fs::create_dir_all(&base).expect("target dir");
    tempfile::tempdir_in(base).expect("temp dir")
}

fn binary(dir: &Path, mode: u32) -> PathBuf {
    let path = dir.join("loom");
    std::fs::write(&path, "#!/bin/sh\n").expect("write");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).expect("chmod");
    path
}

#[test]
fn worktree_root_is_anchored_at_the_end() {
    assert_eq!(
        root_of("/r/.worktrees/s1"),
        Some(PathBuf::from("/r/.worktrees/s1"))
    );
    assert_eq!(
        root_of("/r/.worktrees/s1/"),
        Some(PathBuf::from("/r/.worktrees/s1/"))
    );
    assert_eq!(root_of("/r/.worktrees/s1/sub"), None);
    assert_eq!(root_of("/r/.worktrees/"), None);
    assert_eq!(root_of("/r/worktrees/s1"), None);
    assert_eq!(root_of("/r/.worktrees/s1//"), None);
}

#[test]
fn ids_must_be_plain() {
    assert!(check_ids("stage-1", "sess_2").is_ok());
    assert_eq!(
        check_ids("a/b", "s"),
        Err(control_error("invalid wrapper stage identity"))
    );
    assert_eq!(
        check_ids("a", ""),
        Err(control_error("invalid wrapper session identity"))
    );
    let block = control_error("why");
    assert_eq!(
        (block.rule, block.message.as_str()),
        ("control-error", " LOOM_CONTROL_ERROR: why")
    );
}

#[test]
fn a_trusted_binary_is_a_real_executable_outside_tmp_and_the_checkout() {
    let dir = private_dir();
    let loom = binary(dir.path(), 0o755);
    let resolved = std::fs::canonicalize(&loom).expect("canonical");
    assert_eq!(trusted_loom_candidate(&loom, None), Some(resolved.clone()));
    assert_eq!(
        trusted_loom_candidate(&loom, Some(dir.path())),
        None,
        "inside the checkout"
    );
    assert_eq!(
        trusted_loom_candidate(Path::new("loom"), None),
        None,
        "relative"
    );
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&loom, &link).expect("symlink");
    assert_eq!(trusted_loom_candidate(&link, None), None, "symlink");
    std::fs::set_permissions(&loom, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    assert_eq!(trusted_loom_candidate(&loom, None), None, "not executable");
    let tmp = tempfile::tempdir().expect("tmp dir");
    let shared = std::fs::canonicalize(tmp.path()).expect("canonical");
    if ["/tmp", "/private/tmp", "/var/tmp"]
        .iter()
        .any(|dir| shared.starts_with(dir))
    {
        assert_eq!(
            trusted_loom_candidate(&binary(tmp.path(), 0o755), None),
            None,
            "in a shared tmp"
        );
    }
}

#[test]
fn the_first_accepted_candidate_wins() {
    let dir = private_dir();
    let loom = binary(dir.path(), 0o755);
    let candidates = [PathBuf::from("/nonexistent/loom"), loom.clone()];
    assert_eq!(
        resolve_trusted_loom(&candidates, None),
        std::fs::canonicalize(&loom).ok()
    );
    assert_eq!(resolve_trusted_loom(&candidates[..1], None), None);
}

#[test]
fn default_candidates_skip_unset_variables() {
    let ctx = Context::for_test(&[("LOOM_BIN", "/opt/loom"), ("HOME", "/h")], json!({}));
    let expected = [
        "/opt/loom",
        "/h/.local/bin/loom",
        "/h/.cargo/bin/loom",
        "/usr/local/bin/loom",
        "/opt/homebrew/bin/loom",
    ];
    assert_eq!(default_candidates(&ctx), expected.map(PathBuf::from));
    let bare = Context::for_test(&[], json!({}));
    assert_eq!(
        default_candidates(&bare),
        ["/usr/local/bin/loom", "/opt/homebrew/bin/loom"].map(PathBuf::from)
    );
}

#[test]
fn main_is_never_granted_by_elimination() {
    let main = Context::for_test(
        &[],
        json!({"transcript_path": "/p/s.jsonl", "session_id": "s"}),
    );
    assert!(caller_is_main(&main));
    let sub = Context::for_test(&[], json!({"agent_type": "x"})).with_live_session(true);
    assert!(!caller_is_main(&sub));
    let odd = Context::for_test(
        &[],
        json!({"transcript_path": "/p/other.jsonl", "session_id": "s"}),
    );
    assert!(!caller_is_main(&odd));
    let bare = Context::for_test(&[], json!({})).with_subagent(false);
    assert!(caller_is_main(&bare));
    let walked = Context::for_test(&[], json!({})).with_subagent(true);
    assert!(!caller_is_main(&walked));
}

#[test]
fn a_tool_result_marks_a_post_tool_payload() {
    assert!(carries_result(&Context::for_test(
        &[],
        json!({"tool_response": {}})
    )));
    assert!(carries_result(&Context::for_test(
        &[],
        json!({"tool_result": null})
    )));
    assert!(!carries_result(&Context::for_test(
        &[],
        json!({"tool_name": "Bash"})
    )));
}

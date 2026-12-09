//! A direct resolver launch gives its attempt back only when it provably left
//! no running resolver: otherwise the next resolver would read a stale count
//! and launch below the escalated model.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::save_stage;
use crate::orchestrator::core::merge_resolver_attempts;
use crate::orchestrator::signals::merge_test_backend;
use crate::orchestrator::terminal::tmux::socket::tests::TmuxTmpDirGuard;
use crate::orchestrator::terminal::tmux::{socket_name, socket_path_for};
use crate::test_git::{git, TestRepo};

/// A repo whose `loom/alpha` branch conflicts with `main`, a stage in
/// `MergeConflict`, and the stage worktree directory the resolver launches in.
fn conflicted_repo() -> (TempDir, PathBuf, Stage) {
    let temp = TestRepo::builder()
        .identity("t", "t@t.com")
        .seed("seed.txt", "seed", "seed")
        .create()
        .into_temp_dir();
    let root = temp.path().to_path_buf();
    let work = root.join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    crate::git::worktree::capture_main_identity(&root, &work).unwrap();
    git(&root, &["checkout", "-q", "-b", "loom/alpha"]);
    std::fs::write(root.join("seed.txt"), "stage side").unwrap();
    git(&root, &["commit", "-q", "-am", "stage side"]);
    git(&root, &["checkout", "-q", "main"]);
    std::fs::write(root.join("seed.txt"), "main side").unwrap();
    git(&root, &["commit", "-q", "-am", "main side"]);
    std::fs::create_dir_all(root.join(".worktrees").join("alpha")).unwrap();

    let mut stage = Stage::new("alpha".into(), None);
    stage.id = "alpha".into();
    stage.status = StageStatus::MergeConflict;
    save_stage(&stage, &work).unwrap();
    (temp, work, stage)
}

fn launch(root: &Path, work: &Path, stage: &Stage) -> Result<MergeResolverResult> {
    spawn_merge_resolver(stage, &[], "main", root, work)
}

/// The spawn succeeds, but the session record no longer names the stage, so
/// the identity check of `publish_merge_session` refuses it.
#[test]
fn a_failed_publication_after_a_successful_spawn_keeps_the_attempt() {
    let (temp, work, stage) = conflicted_repo();
    let hook_work = work.clone();
    merge_test_backend::install(
        &work,
        Arc::new(move |session| {
            let mut stored = load_session_exact(&hook_work, &session.id)
                .unwrap()
                .unwrap();
            stored.stage_id = Some("other".into());
            save_session(&stored, &hook_work).unwrap();
            Ok(session)
        }),
    );

    let error = launch(temp.path(), &work, &stage)
        .err()
        .expect("a publication failure fails the launch");
    merge_test_backend::remove(&work);

    assert!(
        format!("{error:#}").contains("identity changed"),
        "{error:#}"
    );
    assert_eq!(merge_resolver_attempts(&work, "alpha"), 1);
}

/// The spawn fails and the teardown cannot prove the process gone: a stale
/// socket the server kill cannot verify stays on disk.
#[test]
#[serial]
fn a_spawn_failure_not_proven_gone_keeps_the_attempt() {
    let (temp, work, stage) = conflicted_repo();
    let sockets = TempDir::new().unwrap();
    let _tmux_tmpdir = TmuxTmpDirGuard::set(sockets.path());
    merge_test_backend::install(
        &work,
        Arc::new(|session| {
            let socket = socket_path_for(&socket_name(&session));
            std::fs::create_dir_all(socket.parent().unwrap()).unwrap();
            std::fs::write(&socket, "").unwrap();
            anyhow::bail!("injected spawn failure")
        }),
    );

    let error = launch(temp.path(), &work, &stage)
        .err()
        .expect("a failed spawn fails the launch");
    merge_test_backend::remove(&work);

    assert!(
        format!("{error:#}").contains("it may still be running"),
        "{error:#}"
    );
    assert_eq!(merge_resolver_attempts(&work, "alpha"), 1);
}

/// The contrast: a spawn failure the teardown proves gone gives the attempt back.
#[test]
#[serial]
fn a_spawn_failure_proven_gone_refunds_the_attempt() {
    let (temp, work, stage) = conflicted_repo();
    let sockets = TempDir::new().unwrap();
    let _tmux_tmpdir = TmuxTmpDirGuard::set(sockets.path());
    merge_test_backend::install(&work, Arc::new(|_| anyhow::bail!("injected spawn failure")));

    let error = launch(temp.path(), &work, &stage)
        .err()
        .expect("a failed spawn fails the launch");
    merge_test_backend::remove(&work);

    assert!(
        !format!("{error:#}").contains("may still be running"),
        "{error:#}"
    );
    assert_eq!(merge_resolver_attempts(&work, "alpha"), 0);
}

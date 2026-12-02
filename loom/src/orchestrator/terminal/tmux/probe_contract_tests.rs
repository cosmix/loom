//! Contract: a `TmuxBackend` whose probe finds no tmux refuses a spawn with
//! exactly `TMUX_MISSING_MESSAGE`, before any launch file is written.

use super::TmuxBackend;
use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::terminal::backend::TMUX_MISSING_MESSAGE;
use tempfile::TempDir;

#[test]
fn missing_tmux_refuses_before_launch_files() {
    let work = TempDir::new().unwrap();
    let repo = TempDir::new().unwrap();
    let worktree = Worktree::new(
        "alpha".to_string(),
        repo.path().join(".worktrees").join("alpha"),
        "loom/alpha".to_string(),
    );
    let backend = TmuxBackend::new(work.path().to_path_buf()).with_tmux_probe(|| false);

    let err = backend
        .spawn_session(
            SessionType::Stage,
            &Stage::default(),
            &worktree,
            Session::new(),
            &repo.path().join("signal.md"),
        )
        .expect_err("a spawn without tmux must fail");

    assert_eq!(err.to_string(), TMUX_MISSING_MESSAGE);
    assert_eq!(format!("{err:#}"), TMUX_MISSING_MESSAGE);
    let left: Vec<_> = std::fs::read_dir(work.path()).unwrap().collect();
    assert!(
        left.is_empty(),
        "no launch file may be written without tmux, found {left:?}"
    );
}

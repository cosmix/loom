use std::fs;

use super::tests::Fixture;

#[test]
fn cross_worktree_checks_assignments_redirects_and_nested_commands() {
    let fx = Fixture::new();
    let scratch = fx.root.join("outer/.worktrees/hold/scratch");
    fs::create_dir_all(&scratch).unwrap();
    let env = [("LOOM_SCRATCH_DIR", scratch.to_str().unwrap())];
    let block = fx.block(
        "cross-worktree",
        "",
        "cat .worktrees/other-stage/src/main.rs",
        &[],
    );
    assert!(block
        .message
        .contains("Stay in YOUR worktree: .worktrees/stage/"));
    let sibling = format!("cat {}/.worktrees/other-stage/f", fx.repo.display());
    fx.block("cross-worktree", "", &sibling, &[]);
    for cmd in [
        sibling,
        format!("cat {}/outer/.worktrees/hold/f", fx.root.display()),
        "cat \".worktrees/other-stage/my notes.md\"".into(),
        "X=.worktrees/other-stage/f cat \"$X\"".into(),
        "bash -c 'cat .worktrees/other-stage/f'".into(),
        "cat <<.worktrees/other-stage/f\nbody\n.worktrees/other-stage/f".into(),
        "echo data > .worktrees/other-stage/f".into(),
    ] {
        fx.block("cross-worktree", "", &cmd, &env);
    }
    fx.allow("", &format!("cat {}/x", scratch.display()), &env);
}

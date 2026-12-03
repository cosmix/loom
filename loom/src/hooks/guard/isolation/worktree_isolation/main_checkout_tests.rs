use super::tests::Fixture;
use super::{check, Verdict};

#[test]
fn absolute_paths_into_the_main_checkout_block_with_the_resolved_target() {
    let fx = Fixture::new();
    let repo = fx.repo.display();
    for cmd in [
        format!("cd {repo}/src && cat main.rs"),
        format!("cat {repo}/src/main.rs"),
        format!("rg -n foo {repo}/src"),
        format!("cargo test --manifest-path={repo}/Cargo.toml"),
        format!("X={repo}/src/main.rs cat \"$X\""),
        format!("cat \"{repo}/src/main.rs\""),
        format!("cat \"{repo}/src/main notes.rs\""),
        format!("cat {}/src-link/main.rs", fx.root.display()),
        format!("ls {repo}"),
        format!("make -C{repo}/src test"),
        format!("tar -C{repo} -xf x.tar"),
        format!("echo data >{repo}/src/file"),
        format!("cat <<{repo}/delimiter\nbody\n{repo}/delimiter"),
        format!("echo \"$(cat {repo}/src/main.rs)\""),
    ] {
        fx.block("main-checkout", "", &cmd, &[]);
        fx.allow("", &cmd, &[("HOME", fx.repo.to_str().unwrap())]);
    }
    let home = [("HOME", fx.root.to_str().unwrap())];
    fx.block("main-checkout", "", "cat ~/repo/src/main.rs", &home);
    fx.block("main-checkout", "", "tar -C~/repo/src -xf x.tar", &home);
    let command = format!("cat {}/src-link/main.rs", fx.root.display());
    let block = fx.block("main-checkout", "", &command, &[]);
    assert!(block.message.contains(&format!(
        "You tried to reach {repo}/src/main.rs in the main checkout."
    )));
}

#[test]
fn main_checkout_exempts_state_worktree_and_paths_outside_the_repository() {
    let fx = Fixture::new();
    let repo = fx.repo.display();
    let wt = fx.wt.display();
    let scratch = fx.root.join("scratch");
    for cmd in [
        format!("cat {repo}/.loom/work/signals/s.md"),
        format!("cat {wt}/src/x.rs"),
        format!("ls {}/home/.cargo/bin", fx.root.display()),
        format!("echo \"the brief mentions {repo}/src here\""),
        format!("make -C{wt}/src test"),
        format!("cat {repo}-neighbor/src/x"),
        "cat /etc/hostname".to_string(),
        "git status".to_string(),
        "cc -I/usr/include -c x.c".to_string(),
        format!("cat {}/x", scratch.display()),
        format!("make -C{} test", scratch.display()),
    ] {
        fx.allow("", &cmd, &[("LOOM_SCRATCH_DIR", scratch.to_str().unwrap())]);
    }
    let ctx = fx
        .context("Bash", &fx.repo, &format!("cat {repo}/src/main.rs"), &[])
        .with_process_dir(&fx.repo);
    assert_eq!(check(&ctx), Ok(Verdict::Allow));

    fx.block(
        "path-traversal",
        "",
        &format!("cat {repo}/src/../src/main.rs"),
        &[],
    );
    fx.block(
        "cross-worktree",
        "",
        &format!("cat {repo}/.worktrees/other-stage/src/x {repo}/src/main.rs"),
        &[],
    );
}

use std::fs;
use std::path::{Path, PathBuf};

use super::tests::Fixture;

#[test]
fn git_global_options_use_the_command_directory_and_the_final_chdir() {
    let fx = Fixture::new();
    for (dir, cmd) in [
        ("", "git -C . status"),
        ("", "git rev-parse --git-dir"),
        ("", "git log -C"),
        ("", "git grep -C 3 x"),
        ("", "git log --work-tree"),
        ("a/b", "git -C ../.. status"),
        ("", "cd loom &&\ngit -C .. status"),
        ("", "git -c x=y --no-pager -C loom --git-dir=.git log"),
        ("", "git --git-dir=.git -C loom --work-tree . log"),
        ("", "git -C=ignored log"),
        ("", "git --git-dir=shared/work -C loom log"),
        ("", "git -C a -C shared/work status"),
        ("", "git -C a -C b --work-tree=. log"),
        ("", "cd \"$X\" && git status"),
    ] {
        fx.allow(dir, cmd, &[]);
    }
    fx.allow("", &format!("git -C {}/loom log", fx.wt.display()), &[]);
}

#[test]
fn unsafe_git_overrides_fail_closed() {
    let fx = Fixture::new();
    let repo = fx.repo.display();
    for cmd in [
        "git -C",
        "git --work-tree",
        "git --git-dir",
        "git -C ../other status",
        "git -C shared/work/../.. status",
        "GIT_DIR=x git log",
        "GIT_WORK_TREE=/x git status",
        "eval \"git log\"",
        "cd \"$X\" && git -C . log",
        "git -C \"$HOME\" status",
        "git -C \"$(echo /)\" status",
        "git --work-tree=../parent status",
        "git --work-tree=/somewhere status",
        "git --git-dir=/somewhere/.git log",
        "git -C /somewhere status",
    ] {
        fx.block("git-override", "", cmd, &[]);
    }
    for cmd in [
        format!("git -C {repo} status"),
        format!("git --git-dir={repo}/.git log"),
        format!("git -C {}/shared/work log", fx.wt.display()),
        format!("git -c x=y -C {repo} status"),
        format!("git --no-pager -C {repo} log"),
        format!("git --namespace ns -C {repo} log"),
        format!("git --super-prefix x -C {repo} log"),
        format!("git --attr-source tree -C {repo} log"),
        format!("git --config-env core.editor=EDITOR -C {repo} log"),
        format!("(cd {}/a && :); git -C . log", fx.wt.display()),
        format!("git -C . --work-tree={repo} status"),
    ] {
        fx.block("git-override", "", &cmd, &[]);
    }
    fx.block(
        "git-override",
        "a/b",
        "git -C ../.. -C ../.. rev-parse --show-toplevel",
        &[],
    );
}

fn scratch_roots(root: &Path) -> [PathBuf; 2] {
    [
        root.join("scratch"),
        root.join("outer/.worktrees/hold/scratch"),
    ]
}

fn scratch_escapes() -> [&'static str; 5] {
    [
        r#"git -C '$LOOM_SCRATCH_DIR/clone' status"#,
        r"git -C \$LOOM_SCRATCH_DIR/clone status",
        r#"LOOM_SCRATCH_DIR=/abs/repo git -C "$LOOM_SCRATCH_DIR" status"#,
        r#". ./x && git -C "$LOOM_SCRATCH_DIR/clone" status"#,
        r#"git --git-dir="$LOOM_SCRATCH_DIR/cl*/.git" log"#,
    ]
}

fn scratch_glob_tails() -> [&'static str; 6] {
    [
        "cl*",
        "clon?",
        "[c]lone",
        "{clone,x}",
        r"'clone\x'",
        r"$'\x2e\x2e'/repo",
    ]
}

#[test]
fn git_scratch_targets_require_a_valid_unmodified_scratch_root() {
    let fx = Fixture::new();
    for scratch in scratch_roots(&fx.root) {
        fs::create_dir_all(scratch.join("clone")).unwrap();
        let env = [("LOOM_SCRATCH_DIR", scratch.to_str().unwrap())];
        let literal = format!("git -C {}/clone status", scratch.display());
        fx.allow("", &literal, &env);
        fx.block("git-override", "", &literal, &[]);
        fx.allow("", "git -C \"$LOOM_SCRATCH_DIR/clone\" status", &env);
        fx.allow(
            "",
            "git -C \"$LOOM_SCRATCH_DIR/clone\" grep -n foo -- .",
            &env,
        );
        for cmd in scratch_escapes() {
            fx.block("git-override", "", cmd, &env);
        }
        for tail in scratch_glob_tails() {
            fx.block(
                "git-override",
                "",
                &format!("git -C {}/{tail} status", scratch.display()),
                &env,
            );
        }
        let reassign = format!(
            "export LOOM_SCRATCH_DIR={}; git -C \"$LOOM_SCRATCH_DIR\" status",
            fx.repo.display()
        );
        fx.block("git-override", "", &reassign, &env);
    }
    let scratch = fx.root.join("scratch");
    fx.block(
        "git-override",
        "",
        "git -C \"$LOOM_SCRATCH_DIR/link\" status",
        &[("LOOM_SCRATCH_DIR", scratch.to_str().unwrap())],
    );
    fx.block(
        "git-override",
        "",
        "git -C \"$LOOM_SCRATCH_DIR/clone\" status",
        &[],
    );
}

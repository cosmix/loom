use std::fs;
use std::os::unix::fs::symlink;

use super::tests::Fixture;
use super::Verdict;

fn allowed_traversals() -> [(&'static str, &'static str); 9] {
    [
        ("web/src", "sed -n 1p ../../doc/x.md"),
        (
            "web/src",
            "git status --short -- . ../components ../../scripts",
        ),
        ("", "cd web/src && cat ../../doc/x.md"),
        ("", "cat \"$X/../y\""),
        ("scripts", "rg --file=../web/x pat"),
        ("", "cat \"..\\..\\file.txt\""),
        ("", "echo \"see ../../../src/y for details\""),
        ("", "cat src/../*.md"),
        ("", "cd web/src && echo data > ../../doc/x.md"),
    ]
}

fn escaping_commands() -> [&'static str; 24] {
    [
        "cat ../../secret",
        "cd web && cat ../../../other/x",
        "cat ../stage-x/x",
        "cp x ../../../../etc/y",
        "cat shared/work/../../x",
        "cat ../../../x=y",
        "rg --file=../stage-x/f pat",
        "cat $HOME/../../x",
        "cat \"../../doc/my notes.md\"",
        "cd ..",
        "cat ../../foo",
        "ls ../../../",
        "cat ../file.txt",
        "cd ../../other && ls",
        "cat \"../../foo\"",
        "cat <<'EOF'\nprose\nEOF\ncat ../../bad",
        "cat .loom/w*/../../CLAUDE.md",
        "cat .loom/w?rk/../../x",
        "cat .loom/{work,x}/../../x",
        "cat .loom/w[o]rk/../../x",
        "cat .loom/w*/sub/../../../x",
        r"cat shared/w\ork/../../x",
        "echo data >../../outside",
        "cat <<../../delimiter\nbody\n../../delimiter",
    ]
}

#[test]
fn traversal_resolves_against_each_command_directory() {
    let fx = Fixture::new();
    for (dir, cmd) in allowed_traversals() {
        fx.allow(dir, cmd, &[]);
    }
    fx.allow(
        "",
        &format!("cd {}/web/src && cat ../../doc/x.md", fx.wt.display()),
        &[],
    );
    for cmd in escaping_commands() {
        fx.block("path-traversal", "", cmd, &[]);
    }
    fx.block("path-traversal", "out", "cat ../../x", &[]);
    fx.block(
        "path-traversal",
        "web/src",
        "sed -n 1p ../../../../doc/x.md",
        &[],
    );
}

#[test]
fn unresolved_relative_pairs_warn_unless_another_path_blocks() {
    let fx = Fixture::new();
    for pair in ["../../../x", "../../x"] {
        let wt = fx.wt.display();
        let expected = format!("worktree-isolation cannot tell which directory runs {pair} (a subshell, pipe, sh -c or a cd that may fail comes first), so its traversal was not checked. Use an absolute path inside your worktree instead.");
        for cmd in [
            format!("cd \"$X\" && cat {pair}"),
            format!("(cd {wt}/a/b && :) ; cat {pair}"),
            format!("true;$(cd {wt}/a/b && :);cat {pair}"),
            format!("bash -c \"cd {wt}/a/b\"; cat {pair}"),
            format!("cd {wt}/missing && :; cat {pair}"),
        ] {
            assert_eq!(
                fx.verdict("", &cmd, &[]),
                Verdict::Warn(expected.clone()),
                "{cmd}"
            );
        }
    }
    fx.allow("", "cd \"$X\" && cat ../x", &[]);
    fx.block(
        "path-traversal",
        "",
        &format!(
            "cat {}/../stage-x/f; cd \"$X\" && cat ../../x",
            fx.wt.display()
        ),
        &[],
    );
    fx.block(
        "cross-worktree",
        "",
        "cd \"$X\" && cat ../../x .worktrees/other-stage/file",
        &[],
    );
    fx.block(
        "main-checkout",
        "",
        &format!("cd \"$X\" && cat ../../x {}/src/x", fx.repo.display()),
        &[],
    );
}

#[test]
fn scratch_traversal_handles_both_expanded_paths_and_globs() {
    let fx = Fixture::new();
    let scratch = fx.root.join("scratch");
    fs::create_dir_all(scratch.join("a/b")).unwrap();
    symlink(fx.root.join("elsewhere/a/b"), scratch.join("a/b/work")).unwrap();
    let env = [("LOOM_SCRATCH_DIR", scratch.to_str().unwrap())];
    for cmd in [
        r"cat ${LOOM_SCRATCH_DIR}/a/b/../../c",
        r#"cat "${LOOM_SCRATCH_DIR}/a/b/../../c""#,
    ] {
        fx.allow("", cmd, &env);
    }
    for cmd in [
        r"cat ${LOOM_SCRATCH_DIR}/w*/../../x",
        r"cat ${LOOM_SCRATCH_DIR}/a/b/w*/../../../c",
        r"cat ${LOOM_SCRATCH_DIR}/a/b/w\ork/../../../c",
    ] {
        fx.block("path-traversal", "", cmd, &env);
    }
}

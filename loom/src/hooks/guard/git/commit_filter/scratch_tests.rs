use std::fs;

use crate::hooks::guard::verdict::Verdict;
use crate::test_git::TestRepo;

use super::check;
use super::tests::{block, context, SESSION};

#[test]
fn scratch_and_worktree_git_repositories() {
    let checkout = TestRepo::new();
    checkout.git(&["worktree", "add", "-qb", "stage", ".worktrees/s1"]);
    let worktree = checkout.path().join(".worktrees/s1");
    let temp = tempfile::tempdir().unwrap();
    let scratch = temp.path().canonicalize().unwrap();
    let repo = scratch.join("fx");
    let linked = scratch.join("gf");
    fs::create_dir(&linked).unwrap();
    fs::create_dir(&repo).unwrap();
    TestRepo::builder().init_in(&repo);
    fs::write(
        linked.join(".git"),
        format!(
            "gitdir: {}\n",
            checkout.path().join(".git/worktrees/s1").display()
        ),
    )
    .unwrap();
    let path = std::env::var("PATH").unwrap();
    let env = [
        SESSION[0],
        SESSION[1],
        ("LOOM_SCRATCH_DIR", scratch.to_str().unwrap()),
        ("LOOM_HOOK_PATH", path.as_str()),
    ];
    let ctx =
        |command: &str, subagent| context(command, subagent, &env).with_process_dir(&worktree);

    for subagent in [false, true] {
        let rule = if subagent {
            "subagent-git"
        } else {
            "no-git-commit"
        };
        for (command, rule) in cases(rule) {
            let ctx = ctx(command, subagent);
            match rule {
                Some(rule) => {
                    block(&ctx, rule);
                }
                None => assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}"),
            }
        }
    }

    for (command, rule) in SUBAGENT_CASES {
        block(&ctx(command, true), rule);
    }
}

fn cases(git_rule: &str) -> [(&str, Option<&str>); 6] {
    [
        (
            r#"cd "$LOOM_SCRATCH_DIR/fx" && git add -A && git commit -qm x"#,
            None,
        ),
        (
            r#"cd "$LOOM_SCRATCH_DIR" && git init -q new && git -C new add doc && git -C new commit -qm x"#,
            None,
        ),
        (
            r#"cd "$LOOM_SCRATCH_DIR/fx" && git commit -qm x -m 'Co-Authored-By: Claude <noreply@anthropic.com>'"#,
            Some("ai-attribution"),
        ),
        ("git commit -qm x", Some(git_rule)),
        (
            r#"(cd "$LOOM_SCRATCH_DIR/fx" && :); git commit -qm x"#,
            Some(git_rule),
        ),
        (
            r#"cd "$LOOM_SCRATCH_DIR/gf" && git commit -qm x"#,
            Some(git_rule),
        ),
    ]
}

const SUBAGENT_CASES: [(&str, &str); 4] = [
    (
        r#"cd "$LOOM_SCRATCH_DIR/fx" && c=commit; git $c -qm x"#,
        "subagent-git",
    ),
    (
        r#"cd "$LOOM_SCRATCH_DIR/fx" && loom stage commit st -m x"#,
        "subagent-git",
    ),
    (
        r#"git -C "$LOOM_SCRATCH_DIR/fx" status; loom stage commit st -m x"#,
        "subagent-git",
    ),
    (
        r#"cd "$LOOM_SCRATCH_DIR/fx" && loom stage complete st"#,
        "subagent-complete",
    ),
];

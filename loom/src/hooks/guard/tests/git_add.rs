use serde_json::json;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::git::git_add::check;
use crate::hooks::guard::verdict::{Unparsed, Verdict};

fn verdict(command: &str) -> Result<Verdict, Unparsed> {
    let ctx = Context::for_test(
        &[],
        json!({"tool_name": "Bash", "tool_input": {"command": command}}),
    );
    check(&ctx)
}

fn blocks(command: &str) -> bool {
    match verdict(command) {
        Ok(Verdict::Block(block)) => block.rule == "dangerous-add",
        Ok(_) => false,
        Err(Unparsed) => panic!("{command:?} must parse"),
    }
}

#[test]
fn dangerous_adds_block() {
    for command in [
        "git add -A",
        "git add --all",
        "git add -fA",
        "git add .",
        "git add .loom/work",
        "git add .loom/work/",
        "git add .loom/work/foo",
        "git add foo .loom/work bar",
        "git add .loom/work other",
        "git add -- .",
        "git add '-A'",
        "git add \".loom/work\"",
        "cargo build && git add -A",
        "echo $(git add -A)",
        "sudo git add -A",
        "env FOO=1 git add .",
        "git -C /repo -c core.x=y add -A",
        "true; git add -A",
        "ls | git add .",
        "bash -c 'git add -A'",
        "git \\\nadd -A",
        "git add -A\u{0}",
        "git a\u{0}dd -A",
    ] {
        assert!(blocks(command), "must block {command:?}");
    }
}

#[test]
fn safe_adds_and_prose_allow() {
    for command in [
        "echo 'Never run git add -A or git add . because it stages .loom/work'",
        "echo \"Never run git add -A or git add . because it stages .loom/work\"",
        "git add loom-hooks/commit-filter.sh\ngit commit -q -m \"fix(hooks): tighten the guard\n\nExplain that a Co-Authored-By trailer must never be added.\"",
        "git add src/main.rs src/lib.rs",
        "git add .work",
        "git add .work/foo",
        "git add .workspace",
        "git add .working",
        "git add .workdir",
        "git add ./file",
        "git add doc/foo.md",
        "git add network.md",
        "cargo add serde",
        "git add .loom/cache",
        "git add .loom/workspace",
        "git add -- -A",
        "git commit -m 'git add -A'",
        "git status add -A",
        "cat <<EOF\ngit add -A\nEOF",
    ] {
        assert!(!blocks(command), "must allow {command:?}");
    }
}

#[test]
fn an_unterminated_quote_is_unparsed() {
    for command in [
        "git add -A \"oops",
        "git add .work \"oops",
        "git add .loom/work 'x",
        &format!("{}true{}; git add -A", "( ".repeat(65), " )".repeat(65)),
    ] {
        assert_eq!(verdict(command), Err(Unparsed), "{command:?}");
    }
}

#[test]
fn the_message_starts_a_new_line_after_the_tag() {
    let Ok(Verdict::Block(block)) = verdict("git add -A") else {
        panic!("git add -A must block");
    };
    assert!(block.message.starts_with("\n====="));
    assert!(block
        .message
        .contains("LOOM: BLOCKED - Dangerous git add pattern detected"));
    assert!(block.message.ends_with("=\n\n"));
}

use serde_json::json;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};

use super::check;

pub(super) const SESSION: &[(&str, &str)] = &[("LOOM_STAGE_ID", "s1"), ("LOOM_SESSION_ID", "sess")];

pub(super) fn context(command: &str, subagent: bool, env: &[(&str, &str)]) -> Context<'static> {
    Context::for_test(
        env,
        json!({"tool_name": "Bash", "tool_input": {"command": command}}),
    )
    .with_subagent(subagent)
}

#[track_caller]
fn allowed(command: &str, subagent: bool, env: &[(&str, &str)]) {
    assert_eq!(
        check(&context(command, subagent, env)),
        Ok(Verdict::Allow),
        "{command:?}"
    );
}

#[track_caller]
pub(super) fn block(ctx: &Context<'_>, rule: &str) -> Block {
    let verdict = check(ctx);
    let Ok(Verdict::Block(block)) = verdict else {
        panic!("expected {rule} for {:?}, got {verdict:?}", ctx.command());
    };
    assert_eq!(block.rule, rule, "{:?}", ctx.command());
    assert!(block.message.starts_with(' '));
    block
}

#[test]
fn non_bash_and_empty_commands_are_ignored_before_parsing() {
    for payload in [
        json!({"tool_name": "Write", "tool_input": {"command": "git commit -m 'Co-Authored-By: Claude'"}}),
        json!({"tool_name": "Write", "tool_input": {"command": "'unterminated"}}),
        json!({"tool_name": "Bash", "tool_input": {}}),
    ] {
        assert_eq!(
            check(&Context::for_test(SESSION, payload)),
            Ok(Verdict::Allow)
        );
    }
    allowed("", true, SESSION);
}

#[test]
fn unterminated_command_is_unparsed() {
    let ctx = context(r#"git commit -m "wip"#, true, &[]);
    assert_eq!(check(&ctx), Err(Unparsed));
}

#[test]
fn isolation_bypass_blocks_unsetting_the_gate() {
    for command in [
        "unset LOOM_MAIN_AGENT_PID",
        "env -u LOOM_MAIN_AGENT_PID git commit -m wip",
        r#"eval "git commit"; unset LOOM_MAIN_AGENT_PID"#,
    ] {
        let block = block(&context(command, false, &[]), "isolation-bypass");
        assert!(block
            .message
            .contains("\nReason: unsetting LOOM_MAIN_AGENT_PID (the subagent-detection gate)\n"));
    }
}

#[test]
fn isolation_bypass_blocks_eval_of_git_or_stage_completion() {
    for command in [
        r#"eval "git commit -m wip""#,
        r#"eval "LOOM STAGE complete s1""#,
    ] {
        let block = block(&context(command, false, &[]), "isolation-bypass");
        assert!(block.message.contains(
            "\nReason: wrapping git/loom in eval (hides the command from isolation checks)\n"
        ));
    }
}

#[test]
fn eval_ignores_message_arguments_and_heredoc_bodies() {
    for command in [
        r#"eval "loom status""#,
        r#"eval "loom status"; echo -m "git commit""#,
        r#"eval "loom status"; echo --message "loom stage complete""#,
        r#"eval "loom status"; echo --message="git commit""#,
        "eval 'loom status'; cat <<'EOF'\ngit commit\nEOF\n",
    ] {
        allowed(command, true, SESSION);
    }
}

#[test]
fn gate_variable_mentions_are_allowed() {
    for command in [
        "rg -n LOOM_MAIN_AGENT_PID loom-hooks/_common.sh",
        "cat <<'EOF'\nsome test data mentioning env -u LOOM_MAIN_AGENT_PID here\nEOF\n",
    ] {
        allowed(command, false, &[]);
    }
}

#[test]
fn prose_and_unrelated_loom_commands_are_allowed_for_subagents() {
    for command in [
        "~/.claude/hooks/loom/codex-forward.sh task 'Fix the bug.\nHARD CONSTRAINTS:\n- Do NOT run git at all (no git add, no git commit).\n' --write",
        "echo 'do not run git commit'",
        "loom memory note 'never run git commit'",
        "loom stage list && loom log complete",
        "echo 'remember: only the main agent runs loom stage complete'",
    ] {
        allowed(command, true, SESSION);
    }
}

#[test]
fn subagent_git_blocks_commits_bulk_adds_and_indirection() {
    for command in [
        "git commit -m wip",
        "git -C . commit -m x",
        "git add -A",
        "git add --all",
        "git add .",
        "loom stage commit s1 -m 'feat(x): y'",
        "c=commit; git $c -qm x",
        "g='git'; $g commit",
        "git add -A; loom stage complete s1",
    ] {
        let block = block(&context(command, true, SESSION), "subagent-git");
        assert!(block.message.contains("Subagent attempting git operation."));
        assert!(block.message.contains("loom stage commit"));
    }
}

#[test]
fn subagent_complete_blocks_stage_completion() {
    let command = "loom stage complete s1";
    let block = block(&context(command, true, SESSION), "subagent-complete");
    assert!(block
        .message
        .contains("Subagent attempting to complete stage."));
    allowed(command, false, SESSION);
}

#[test]
fn no_git_commit_blocks_session_commits() {
    for command in ["git commit -m x", "git -C . commit -m x"] {
        let block = block(&context(command, false, SESSION), "no-git-commit");
        assert!(block.message.contains("loom stage commit"));
        assert!(block.message.contains("--wait 90"));
    }
}

#[test]
fn git_global_options_preserve_commit_recognition() {
    for prefix in [
        "--attr-source HEAD",
        "--config-env core.editor=EDITOR",
        "--git-dir .git",
        "--work-tree .",
        "--namespace ns",
        "-c x=y --attr-source HEAD",
        "--attr-source=HEAD",
    ] {
        let command = format!("git {prefix} commit -m x");
        block(&context(&command, false, SESSION), "no-git-commit");
        block(&context(&command, true, &[]), "subagent-git");
    }
}

#[test]
fn git_read_operations_are_allowed_in_a_stage_session() {
    for command in [
        "git cat-file commit HEAD",
        "git log --grep commit",
        "git --attr-source commit status",
    ] {
        allowed(command, false, SESSION);
        allowed(command, true, SESSION);
    }
}

#[test]
fn clean_commits_are_allowed_outside_the_session_gate() {
    let command = "git commit -m x";
    allowed(command, false, &[]);
    allowed(command, false, &[("LOOM_STAGE_ID", "s1")]);
    allowed(command, false, &[("LOOM_SESSION_ID", "sess")]);

    let internal = [SESSION[0], SESSION[1], ("LOOM_HOOK_CONTEXT", "1")];
    allowed(command, false, &internal);
    block(&context(command, true, &internal), "subagent-git");

    allowed(r#"loom stage commit s1 -m "feat(x): y""#, false, SESSION);
    allowed(r#"loom memory note "never run git commit""#, false, SESSION);
}

#[test]
fn attribution_blocks_coauthors_in_raw_messages() {
    for command in [
        "git commit -m 'Fix bug\n\nCo-Authored-By: Claude <noreply@anthropic.com>'",
        "git commit -m 'Add feature\n\nCo-Authored-By: Claude Opus 4.5 <noreply@anthropic.com>'",
        "git commit -m 'Feature\n\nCo-Authored-By: claude <noreply@anthropic.com>'",
        "git commit -m 'Fix\n\nCO-AUTHORED-BY: CLAUDE <NOREPLY@ANTHROPIC.COM>'",
        "git commit -m \"$(cat <<'EOF'\nFix parser\n\nCo-Authored-By: Claude <noreply@anthropic.com>\nEOF\n)\"",
        "git commit -m 'feat: change' -m 'Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>'",
        "git commit -m 'feat: change' -m '' -m 'Co-Authored-By: Claude Opus 4.6 (1M context) <noreply@anthropic.com>'",
        "git --attr-source HEAD commit -m x -m 'Co-Authored-By: Claude <noreply@anthropic.com>'",
        "loom stage commit s1 -m 'feat(x): y' -m 'Co-Authored-By: Claude <noreply@anthropic.com>'",
    ] {
        let block = block(&context(command, false, &[]), "ai-attribution");
        assert!(block.message.contains("BLOCKED"));
        assert!(block
            .message
            .contains("\nReason: Co-Authored-By trailer in commit message\n"));
        assert!(block.message.contains("CLAUDE.md rule 9"));
        assert!(block.message.contains("NOTHING RAN"));
        assert!(block.message.contains("does not apply in"));
        assert!(block.message.contains("the trailer and commit again"));
    }
}

#[test]
fn attribution_prefers_generic_trailer_checks() {
    for (command, reason) in [
        (
            r#"git commit --trailer "Co-Authored-By: Claude <noreply@anthropic.com>" -m "Fix bug""#,
            "Co-Authored-By trailer in commit message",
        ),
        (
            r#"git commit --trailer="Co-Authored-By: Claude Opus 4.5 <noreply@anthropic.com>""#,
            "Co-Authored-By trailer in commit message",
        ),
        (
            r#"git commit --trailer "Signed-off-by: Claude <noreply@anthropic.com>""#,
            "Signed-off-by trailer with AI attribution",
        ),
        (
            "git commit -m 'Fix bug\n\nSigned-off-by: Claude <noreply@anthropic.com>'",
            "Signed-off-by trailer with AI attribution",
        ),
        (
            "git commit -m 'Signed-off-by: Claude\nCo-Authored-By: Claude'",
            "Co-Authored-By trailer in commit message",
        ),
    ] {
        attribution_reason(command, reason);
    }
}

#[test]
fn attribution_detects_author_overrides_and_generated_text() {
    for (command, reason) in [
        (
            r#"git commit --author="Claude <noreply@anthropic.com>""#,
            "--author flag with Anthropic email",
        ),
        (
            r#"git commit --author "Bot <bot@anthropic.com>""#,
            "--author flag with Anthropic email",
        ),
        (
            r#"GIT_AUTHOR_NAME="Claude" GIT_AUTHOR_EMAIL="noreply@anthropic.com" git commit"#,
            "GIT_AUTHOR_EMAIL with Anthropic domain",
        ),
        (
            r#"GIT_AUTHOR_EMAIL="noreply@anthropic.com" git commit"#,
            "GIT_AUTHOR_EMAIL with Anthropic domain",
        ),
        (
            r#"GIT_COMMITTER_EMAIL="noreply@anthropic.com" git commit"#,
            "GIT_COMMITTER_EMAIL with Anthropic domain",
        ),
        (
            r#"git -c trailer.co-authored-by.value="Claude <noreply@anthropic.com>" commit"#,
            "git -c trailer config with AI attribution",
        ),
        (
            "git commit -m 'Fix bug\n\nGenerated with [Claude Code](https://claude.com/claude-code)'",
            "'Generated with Claude Code' attribution text",
        ),
        (
            "git commit -m 'Fix bug\n\nGenerated with Claude Code (claude.ai/code)'",
            "'Generated with Claude Code' attribution text",
        ),
    ] {
        attribution_reason(command, reason);
    }
}

#[track_caller]
fn attribution_reason(command: &str, reason: &str) {
    let block = block(&context(command, false, &[]), "ai-attribution");
    assert!(block.message.contains("BLOCKED"), "{command:?}");
    assert!(
        block.message.contains(&format!("\nReason: {reason}\n")),
        "{command:?}: {}",
        block.message
    );
}

#[test]
fn attribution_allows_human_authors_and_unrelated_text() {
    for command in [
        "git commit -m 'Fix bug in parser'",
        "git commit -m 'Feature\n\nCo-Authored-By: Human <human@example.com>'",
        "git commit -m 'Rename Claude class to Assistant'",
        "git log --author='Claude'",
        "git log --author='bot@anthropic.com'",
        "git commit --author='Claude Example <human@example.com>' -m 'Fix bug'",
        "git commit --trailer 'Co-Authored-By: Human <human@example.com>' -m 'Fix bug'",
        "git commit -m 'Fix generated code output formatting'",
        "GIT_AUTHOR_NAME='Claude' git commit -m 'Fix bug'",
        "git commit -m 'Co-Authored-By: ClaudeExample <human@example.com>'",
        "git commit -m 'Co-Authored-By:\nClaude'",
        "git commit --author='Human\nanthropic'",
        "echo 'Co-Authored-By: Claude'",
    ] {
        allowed(command, false, &[]);
    }
}

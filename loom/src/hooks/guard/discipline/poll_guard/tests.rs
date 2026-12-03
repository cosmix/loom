use std::fs;

use serde_json::json;
use tempfile::TempDir;

use super::*;

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn deny(&self) {
        fs::write(
            self.0.path().join("config.toml"),
            "[hooks]\ndeny_enabled = true",
        )
        .unwrap();
    }

    fn context(
        &self,
        command: &str,
        agent: &str,
        stage: &str,
        ancestry: Ancestry,
    ) -> Context<'static> {
        let work = self.0.path().to_str().unwrap();
        Context::for_test(
            &[
                ("LOOM_WORK_DIR", work),
                ("LOOM_STAGE_ID", stage),
                ("LOOM_SESSION_ID", "session"),
                ("TMPDIR", work),
                ("LOOM_MAIN_AGENT_PID", "123"),
            ],
            json!({"tool_name": "Bash", "tool_input": {"command": command},
                   "session_id": "session", "agent_id": agent}),
        )
        .with_process_dir(work)
        .with_ancestry(ancestry)
    }

    fn run(&self, command: &str, agent: &str) -> Verdict {
        check(&self.context(command, agent, "stage", Ancestry::Yes)).unwrap()
    }

    fn third(&self, command: &str, agent: &str) -> String {
        assert_eq!(self.run(command, agent), Verdict::Allow);
        assert_eq!(self.run(command, agent), Verdict::Allow);
        warning(self.run(command, agent))
    }
}

#[track_caller]
fn warning(verdict: Verdict) -> String {
    let Verdict::Warn(message) = verdict else {
        panic!("expected warning, got {verdict:?}")
    };
    message
}

#[track_caller]
fn blocked(verdict: Verdict, rule: &str) -> String {
    let Verdict::Block(block) = verdict else {
        panic!("expected block, got {verdict:?}")
    };
    assert_eq!(block.rule, rule);
    block.message
}

#[test]
fn list_harvest_and_status_escalate_at_five_and_a_block_does_not_append() {
    let fixture = Fixture::new();
    fixture.deny();
    for (command, agent) in [
        ("loom subagents list", "list"),
        ("loom subagents harvest", "harvest"),
        ("git status", "status"),
    ] {
        assert!(fixture
            .third(command, agent)
            .contains(&format!("`{command}` has run 3 times")));
        assert!(warning(fixture.run(command, agent)).contains("has run 4 times"));
        for _ in 0..2 {
            assert!(blocked(fixture.run(command, agent), "repeat-poll").contains("has run 5 times"));
        }
        let ctx = fixture.context(command, agent, "stage", Ancestry::Yes);
        let rows = fs::read_to_string(session_ledger::ledger_file(&ctx, "polls")).unwrap();
        assert_eq!(rows.lines().count(), 4);
        for row in rows.lines() {
            let (key, timestamp) = row.split_once('\t').unwrap();
            assert_eq!(key, command);
            chrono::DateTime::parse_from_rfc3339(timestamp).unwrap();
        }
    }
}

#[test]
fn only_a_live_main_agent_with_deny_enabled_blocks_the_fifth_poll() {
    let fixture = Fixture::new();
    for (agent, ancestry, opt_in) in [
        ("off", Ancestry::Yes, false),
        ("unknown", Ancestry::Unknown, true),
        ("dead", Ancestry::No, true),
    ] {
        if opt_in {
            fixture.deny();
        }
        let ctx = fixture.context("git status", agent, "stage", ancestry);
        for _ in 0..4 {
            check(&ctx).unwrap();
        }
        assert!(warning(check(&ctx).unwrap()).contains("has run 5 times"));
    }
}

#[test]
fn list_wrappers_share_a_key_and_display_pipelines_count() {
    let fixture = Fixture::new();
    fixture.deny();
    let commands = [
        "loom subagents list",
        "/opt/bin/loom subagents list",
        "env FOO=1 loom subagents list",
        "command loom subagents list",
        "timeout 5 loom subagents list",
    ];
    for (index, command) in commands.into_iter().enumerate() {
        let verdict = fixture.run(command, "normalized");
        match index {
            0 | 1 => assert_eq!(verdict, Verdict::Allow),
            2 | 3 => {
                assert!(warning(verdict)
                    .contains(&format!("`loom subagents list` has run {}", index + 1)))
            }
            _ => {
                assert!(blocked(verdict, "repeat-poll").contains("`loom subagents list` has run 5"))
            }
        }
    }
    for (command, agent) in [
        ("loom subagents list --json", "plain"),
        ("loom subagents list | head -n 3", "head"),
        ("loom subagents list | tail -n 3", "tail"),
        ("loom subagents list | rg running", "rg"),
    ] {
        let warning = fixture.third(command, agent);
        assert!(warning.contains("has run 3 times"));
        assert!(warning.contains("repeated list polling will not resolve it"));
        assert!(warning.contains("loom subagents watch --worker <kind>:<id> ... --timeout 3600"));
    }
}

#[test]
fn owned_watch_worker_sets_determine_which_wait_is_repeated() {
    let fixture = Fixture::new();
    let first = "loom subagents watch --worker claude:a1 --worker codex:u1 --timeout 3600";
    let reordered = "loom subagents watch --timeout 90 --worker codex:u1 --json --session alternate --worker=claude:a1 --worker claude:a1";
    assert_eq!(fixture.run(first, "warn"), Verdict::Allow);
    assert!(warning(fixture.run(reordered, "warn")).contains("AlreadyWaiting (exit 4)"));
    fixture.deny();
    assert_eq!(fixture.run(first, "deny"), Verdict::Allow);
    assert!(
        blocked(fixture.run(reordered, "deny"), "repeat-watch").contains("AlreadyWaiting (exit 4)")
    );
    assert_eq!(
        fixture.run(
            "loom subagents watch --worker claude:a1 --worker codex:u2 --timeout 90",
            "deny"
        ),
        Verdict::Allow,
    );
}

#[test]
fn unmatched_forms_never_create_a_poll_ledger() {
    let fixture = Fixture::new();
    fixture.deny();
    for command in [
        "loom subagents wait --receipt x --timeout 1",
        "loom subagents watch --timeout 3600",
        "loom subagents list > list.txt",
        "codex-forward.sh task 'loom subagents list' --write",
        "echo \"loom subagents list\"",
        "cat <<'EOF'\nloom subagents list\nEOF",
        "loomx subagents list",
        "loom subagents list && cargo build",
        "echo ok",
        "cargo test",
        "pytest",
        "go test",
        "bun run check",
        "make check",
    ] {
        let ctx = fixture.context(command, "unmatched", "stage", Ancestry::Yes);
        for _ in 0..5 {
            assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command}");
        }
        assert!(
            !session_ledger::ledger_file(&ctx, "polls").exists(),
            "{command}"
        );
    }
    let ctx = Context::for_test(
        &[],
        json!({"tool_name": "Read", "tool_input": {"command": "sleep 30"}}),
    );
    assert_eq!(check(&ctx), Ok(Verdict::Allow));
    assert_eq!(
        check(&fixture.context("pwd '", "bad", "stage", Ancestry::Yes)),
        Err(Unparsed)
    );
}

fn receipt(id: &str, session: &str, state: &str) -> String {
    json!({"receipt_id": id, "loom_session_id": session, "state": state}).to_string()
}

/// Ledger bodies by agent, each with the receipt the advice should name.
fn receipt_cases() -> Vec<(&'static str, String, Option<String>)> {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let running = receipt(&a, "session", "running");
    let queued = receipt(&b, "session", "queued");
    vec![
        ("one", running.clone(), Some(a.clone())),
        ("two", format!("{running}\n{queued}"), None),
        (
            "foreign",
            format!("{}\n{queued}", receipt(&a, "other", "running")),
            Some(b.clone()),
        ),
        (
            "finished",
            format!("{running}\n{}", receipt(&a, "session", "succeeded")),
            None,
        ),
        (
            "timed-out",
            format!("{running}\n{}", receipt(&a, "session", "timed_out")),
            None,
        ),
        (
            "beside-live",
            format!(
                "{running}\n{queued}\n{}",
                receipt(&a, "session", "timed_out")
            ),
            Some(b.clone()),
        ),
        ("malformed", format!("{{not-json}}\n{running}"), None),
        ("bad-id", receipt("abc", "session", "running"), None),
        (
            "bounded",
            format!("{}\n{queued}", "x".repeat(262_144)),
            Some(b.clone()),
        ),
    ]
}

#[test]
fn list_receipt_advice_tracks_active_receipts_in_this_session() {
    let fixture = Fixture::new();
    let path = fixture
        .0
        .path()
        .join("subagents/stage/forward-receipts.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for (agent, rows, expected) in receipt_cases() {
        fs::write(&path, rows).unwrap();
        let advice = fixture.third("loom subagents list", agent);
        match expected {
            Some(id) => assert!(advice.contains(&format!(
                "loom subagents wait --receipt {id} --timeout 3600"
            ))),
            None => {
                assert!(advice.contains("forward state is unresolved"));
                assert!(!advice.contains("wait --receipt"));
            }
        }
    }
}

#[test]
fn outside_stage_uses_notification_guidance() {
    let fixture = Fixture::new();
    let ctx = fixture.context("loom subagents list", "outside", "", Ancestry::No);
    for _ in 0..2 {
        assert_eq!(check(&ctx), Ok(Verdict::Allow));
    }
    let advice = warning(check(&ctx).unwrap());
    assert!(advice.contains("runs only inside a loom stage"));
    assert!(!advice.contains("--worker"));
    let ctx = fixture.context("sleep 30", "outside", "", Ancestry::No);
    assert!(warning(check(&ctx).unwrap()).contains("Agent tool's completion notification"));
}

#[test]
fn sleep_and_git_warnings_are_ordered_and_git_warns_once() {
    let fixture = Fixture::new();
    for arg in ["30", "30s", "0.5m", "1h", "1d"] {
        assert!(warning(fixture.run(&format!("sleep {arg}"), arg)).contains("never re-armed"));
    }
    for arg in ["1", "29.99s", "0.49m", "1e2", ".5m"] {
        assert_eq!(fixture.run(&format!("sleep {arg}"), arg), Verdict::Allow);
    }
    assert_eq!(
        fixture.run("sleep 1; sleep 60", "first-sleep"),
        Verdict::Allow
    );
    let advice = warning(fixture.run("sleep 30; git diff; git show abc123", "joined"));
    assert!(advice.contains("never re-armed. | `git diff` ran with no path"));
    assert_eq!(advice.matches("--stat first").count(), 1);
}

#[test]
fn git_show_and_diff_warn_only_when_pathless() {
    let fixture = Fixture::new();
    fs::write(fixture.0.path().join("README.md"), "").unwrap();
    for command in [
        "git show abc123",
        "git diff",
        "git diff HEAD~1..HEAD",
        "git diff a/b..c/d",
    ] {
        assert!(warning(fixture.run(command, "git")).contains("--stat first"));
    }
    for command in [
        "git show -s abc123",
        "git diff --no-patch",
        "git show --stat abc123",
        "git diff --name-only",
        "git diff --name-status",
        "git show abc123 -- src/main.rs",
        "git diff --",
        "git diff src/main.rs",
        "git diff HEAD src/main.rs",
        "git diff --cached loom/src/lib.rs",
        "git show HEAD:README.md",
        "git diff README.md",
    ] {
        assert_eq!(fixture.run(command, "git"), Verdict::Allow, "{command}");
    }
}

#[test]
fn a_whole_read_is_skipped_only_when_its_output_leaves_the_call() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("big.txt");
    fs::write(&file, "line\n".repeat(500)).unwrap();
    let file = file.display();
    for command in [
        format!("cat {file} | wc -l"),
        format!("(cat {file}) | wc -l"),
        format!("(echo; cat {file}) | wc -l"),
        format!("(cat {file}) > out"),
    ] {
        assert_eq!(
            Fixture::new().run(&command, "agent"),
            Verdict::Allow,
            "{command}"
        );
    }
    // A `;` or `&&` after the read ends the capture walk, inside a group too.
    for command in [
        format!("cat {file}"),
        format!("(cat {file}; echo) | wc -l"),
        format!("(cat {file} && echo) | wc -l"),
        format!("{{ cat {file}; echo; }} | wc -l"),
        format!("(cat {file}); echo | wc -l"),
    ] {
        assert!(
            warning(Fixture::new().run(&command, "agent")).contains("is 500 lines"),
            "{command}"
        );
    }
}

#[test]
fn registry_exposes_poll_guard_with_advisory_bad_payload_handling() {
    use crate::hooks::guard::entry;
    use crate::hooks::guard::registry::{self, OnBadPayload};
    use std::io::Cursor;

    let guard = registry::find("poll-guard").unwrap();
    assert_eq!(guard.on_bad_payload, OnBadPayload::Allow);
    assert!(guard.requires_env.is_empty());

    let fixture = Fixture::new();
    let ctx = fixture.context("git diff", "agent", "stage", Ancestry::Yes);
    assert!(warning((guard.check)(&ctx).unwrap()).contains("--stat first"));

    let env = |key: &str| ctx.var(key);
    for (payload, expected_warning) in [
        (b"{".to_vec(), false),
        (ctx.payload().to_string().into_bytes(), true),
    ] {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = entry::run("poll-guard", Cursor::new(payload), &env, &mut out, &mut err);
        assert_eq!(code, 0);
        assert!(err.is_empty());
        if expected_warning {
            let response: serde_json::Value = serde_json::from_slice(&out).unwrap();
            let context = response["hookSpecificOutput"]["additionalContext"]
                .as_str()
                .unwrap();
            assert!(context.starts_with("LOOM_HOOK_WARN: `git diff` ran with no path"));
        } else {
            assert!(out.is_empty());
        }
    }
}

#[test]
fn an_unparsable_command_is_refused_as_unparsed() {
    use crate::hooks::guard::entry;
    use std::io::Cursor;

    let fixture = Fixture::new();
    let ctx = fixture.context("pwd '", "agent", "stage", Ancestry::Yes);
    let env = |key: &str| ctx.var(key);
    let payload = Cursor::new(ctx.payload().to_string().into_bytes());
    let mut err = Vec::new();
    let code = entry::run("poll-guard", payload, &env, &mut Vec::new(), &mut err);
    assert_eq!(code, 2);
    assert!(err.starts_with(b"[poll-guard/unparsed] "));
}

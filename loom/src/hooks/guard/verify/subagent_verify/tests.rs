use super::{check, Block, Context, Unparsed, Verdict, SUBAGENT_VERIFY_MESSAGE};
use crate::hooks::guard::registry::{self, OnBadPayload};
use serde_json::{json, Value};
use std::fs;
use tempfile::TempDir;

const STAGE_ID: &str = "verify-stage";

fn bash(command: &str) -> Value {
    json!({ "tool_name": "Bash", "tool_input": { "command": command } })
}

fn stages() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("stages")).unwrap();
    dir
}

fn write_stage(work: &TempDir, name: &str, stage_type: &str) {
    fs::write(
        work.path().join("stages").join(name),
        format!("---\nid: {STAGE_ID}\nstage_type: {stage_type}\n---\n"),
    )
    .unwrap();
}

fn stage_context(work: &TempDir, payload: Value, live: bool) -> Context<'static> {
    Context::for_test(
        &[
            ("LOOM_STAGE_ID", STAGE_ID),
            ("LOOM_WORK_DIR", work.path().to_str().unwrap()),
        ],
        payload,
    )
    .with_live_session(live)
}

fn main_payload(command: &str) -> Value {
    let mut payload = bash(command);
    payload["session_id"] = json!("main-sess");
    payload["transcript_path"] = json!("/proj/main-sess.jsonl");
    payload
}

fn subagent_payload(command: &str, agent_type: &str) -> Value {
    let mut payload = bash(command);
    payload["agent_type"] = json!(agent_type);
    payload
}

fn subagent_block() -> Verdict {
    Verdict::Block(Block::new("subagent-verify", SUBAGENT_VERIFY_MESSAGE))
}

#[test]
fn registered_with_fail_open_payload_policy() {
    let guard = registry::find("subagent-verify-guard").unwrap();
    assert!(matches!(guard.on_bad_payload, OnBadPayload::Allow));
    assert!(guard.requires_env.is_empty());
    let ctx = Context::for_test(&[], bash("cargo test")).with_subagent(true);
    assert_eq!((guard.check)(&ctx), Ok(subagent_block()));
}

#[test]
fn subagent_message_includes_the_shared_doctrine() {
    assert!(SUBAGENT_VERIFY_MESSAGE
        .starts_with(" ⛔ BLOCKED: Subagent attempting project-wide verification.\n\n"));
    assert!(
        SUBAGENT_VERIFY_MESSAGE.contains("\nVERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS:\n")
    );
    assert!(SUBAGENT_VERIFY_MESSAGE
        .ends_with("\n  The stage's gate compiles, tests, and lints; the MAIN AGENT fixes.\n"));
}

#[test]
fn live_standard_main_blocks_full_runs() {
    let work = stages();
    write_stage(&work, "02-verify-stage.md", "standard");
    let expected = Verdict::Block(Block::new(
        "gate-once",
        " ⛔ BLOCKED: the full suite runs only through loom check verify-stage; re-check one criterion with loom check verify-stage --criterion <n>; run your own work with a filtered test",
    ));
    for command in [
        "cargo test",
        "cargo nextest run",
        "cargo nextest r",
        "bunx vitest run",
        "bun test",
        "npx jest",
        "jest",
        "pytest",
        "uv run pytest",
        "go test",
        "go test ./...",
        "sbt test",
        "rake test",
        "bundle exec rake test",
        "python -m unittest",
        "php vendor/bin/pest",
    ] {
        let ctx = stage_context(&work, main_payload(command), true);
        assert_eq!(check(&ctx), Ok(expected.clone()), "{command:?}");
    }
}

#[test]
fn live_standard_main_may_filter_compile_lint_and_format() {
    let work = stages();
    write_stage(&work, "verify-stage.md", "standard");
    for command in [
        "cargo test --lib a::",
        "cargo test --lib --no-run",
        "cargo nextest run -E 'test(a)'",
        "cargo build",
        "cargo clippy --all-targets",
        "cargo fmt --check",
        "bun build",
        "bun run lint",
        "bun run typecheck",
        "bunx vitest run src/a.test.ts",
        "bun test src/a.test.ts",
        "jest -t login",
        "tsc -p .",
        "eslint .",
        "go test ./pkg",
        "go test -run TestA ./...",
        "go build ./...",
        "go vet ./...",
        "make test",
        "make build",
        "make check",
        "make lint",
        "rake test TEST=test/a_test.rb",
        "sbt testOnly a.B",
        "python -m unittest tests.test_a",
    ] {
        let ctx = stage_context(&work, main_payload(command), true);
        assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}");
    }
}

#[test]
fn leaked_stage_id_and_payload_identity_do_not_activate_the_guard() {
    let work = stages();
    write_stage(&work, "02-verify-stage.md", "standard");
    for command in ["cargo test", "bunx vitest run", "cargo build", "echo '"] {
        for payload in [
            main_payload(command),
            subagent_payload(command, "loom-software-engineer"),
        ] {
            let ctx = stage_context(&work, payload, false);
            assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}");
        }
    }
}

#[test]
fn only_bash_with_a_nonempty_string_command_is_checked() {
    for payload in [
        json!({ "tool_name": "Read", "tool_input": { "command": "echo '" } }),
        json!({ "tool_name": "Bash", "tool_input": { "command": 1 } }),
        json!({ "tool_name": "Bash" }),
        bash(""),
        bash("  "),
    ] {
        let ctx = Context::for_test(&[], payload).with_subagent(true);
        assert_eq!(check(&ctx), Ok(Verdict::Allow));
    }
}

#[test]
fn integration_verify_allows_both_roles_before_parsing() {
    let work = stages();
    write_stage(&work, "02-verify-stage.md", "integration-verify");
    for command in ["cargo test", "cargo clippy", "echo '"] {
        for payload in [
            main_payload(command),
            subagent_payload(command, "loom-software-engineer"),
        ] {
            let ctx = stage_context(&work, payload, true);
            assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}");
        }
    }
}

#[test]
fn planted_integration_verify_stage_does_not_grant_an_exemption() {
    let work = stages();
    write_stage(&work, "02-verify-stage.md", "standard");
    write_stage(&work, "00-verify-stage.md", "integration-verify");
    let payload = subagent_payload("cargo test", "loom-software-engineer");
    assert_eq!(
        check(&stage_context(&work, payload, true)),
        Ok(subagent_block())
    );
    let payload = main_payload("cargo test");
    assert_eq!(
        check(&stage_context(&work, payload, true)),
        Ok(Verdict::Allow)
    );
}

#[test]
fn stage_type_must_match_exactly_in_frontmatter() {
    let work = stages();
    let path = work.path().join("stages/02-verify-stage.md");
    for stage in [
        "---\nstage_type: integration-verify-extra\n---\n",
        "---\nstage_type: standard\n---\nstage_type: integration-verify\n",
        "---\nstage_type: integration-verify\nstage_type: standard\n---\n",
        "---\nid: verify-stage\n---\nstage_type: integration-verify\n",
    ] {
        fs::write(&path, stage).unwrap();
        let payload = subagent_payload("cargo test", "loom-software-engineer");
        assert_eq!(
            check(&stage_context(&work, payload, true)),
            Ok(subagent_block())
        );
    }
}

#[cfg(unix)]
#[test]
fn symlink_cannot_grant_an_exemption() {
    let work = stages();
    write_stage(&work, "source.md", "integration-verify");
    std::os::unix::fs::symlink("source.md", work.path().join("stages/02-verify-stage.md")).unwrap();
    let payload = subagent_payload("cargo test", "loom-software-engineer");
    assert_eq!(
        check(&stage_context(&work, payload, true)),
        Ok(subagent_block())
    );
}

#[test]
fn missing_stage_blocks_subagents_and_allows_main() {
    let work = stages();
    let payload = subagent_payload("cargo test", "loom-software-engineer");
    assert_eq!(
        check(&stage_context(&work, payload, true)),
        Ok(subagent_block())
    );
    for command in [
        "cargo test",
        "cargo build",
        "cargo clippy",
        "cargo fmt",
        "echo '",
    ] {
        let ctx = stage_context(&work, main_payload(command), true);
        assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}");
    }
}

#[test]
fn caller_types_and_subagent_transcripts_use_the_same_rule() {
    for agent_type in [
        "loom-software-engineer",
        "loom-senior-software-engineer",
        "loom-lead-engineer",
        "loom-verifier",
        "loom-verifier-extra",
        "not-loom-verifier",
    ] {
        let ctx = Context::for_test(&[], subagent_payload("cargo test", agent_type))
            .with_live_session(true);
        assert_eq!(check(&ctx), Ok(subagent_block()), "{agent_type}");
    }
    let mut payload = bash("cargo test");
    payload["transcript_path"] = json!("/proj/subagents/agent-abc.jsonl");
    let ctx = Context::for_test(&[], payload).with_live_session(true);
    assert_eq!(check(&ctx), Ok(subagent_block()));
}

#[test]
fn active_guard_returns_the_parser_error() {
    let ctx = Context::for_test(&[], bash("echo '")).with_subagent(true);
    assert_eq!(check(&ctx), Err(Unparsed));
}

#[test]
fn commands_are_checked_at_shell_boundaries() {
    for command in [
        "cargo test 2>&1 | tail -50",
        "cargo test > out.log",
        "cd loom\ncargo test",
        "echo \"x\"\ncargo clippy",
        "(cd loom && cargo test)",
        "(cargo test)",
        "echo hi; cargo test",
        "cargo test;",
        "cargo test; echo done",
        "echo hi ;cargo test",
        "echo hi&&cargo test",
        "cd loom&&cargo clippy",
        "true||cargo clippy",
        "echo hi|cargo test",
        "{ cargo test; }",
        "if true; then cargo test; fi",
        "while true; do cargo test; done",
        "for f in a; do cargo clippy; done",
        "cd x && cargo test",
        "env RUST_LOG=debug cargo test",
        "env -u RUST_LOG cargo test",
        "cd loom && cargo clippy --all-targets",
        "bash -c 'cargo test'",
    ] {
        let ctx = Context::for_test(&[], bash(command)).with_subagent(true);
        assert_eq!(check(&ctx), Ok(subagent_block()), "{command:?}");
    }
}

#[test]
fn embedded_text_and_scoped_commands_are_allowed() {
    for command in [
        r#"rg "cargo test" doc/"#,
        r#"rg "x && cargo clippy -v" src/"#,
        r#"rg "a;b" src/"#,
        r#"rg "cargo|npm" src/"#,
        r#"jq -r ".a|.b" file.json"#,
        r#"echo "a;cargo test""#,
        "echo cargo test",
        "echo make test",
        r#"git commit -m "add cargo test for X""#,
        r#"git commit -m "x && cargo clippy -v""#,
        "cat <<'EOF'\ncargo test\nEOF",
        "ls -la",
        "make docs\ncargo test --test parser",
        "cargo test knowledge:: 2>&1 | tail -50",
    ] {
        let ctx = Context::for_test(&[], bash(command)).with_subagent(true);
        assert_eq!(check(&ctx), Ok(Verdict::Allow), "{command:?}");
    }
}

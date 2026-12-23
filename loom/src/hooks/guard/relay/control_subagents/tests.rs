use std::fs;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;

use serde_json::{json, Value};

use super::*;
use crate::hooks::guard::entry;

const TRUSTED: &str = "/opt/loom/bin/loom";
const WORKTREE: &str = "/repo/.worktrees/s";
const START: &str = "loom subagents start --unit-id parser-1 --brief /w/doc/brief.md";
const MESSAGE: &str = "loom subagents message --worker codex:parser-1 --invocation inv-0123456789abcdef0123456789abcdef --delivery steer --message-id m-1";
const CANCEL: &str = "loom subagents cancel --worker codex:parser-1 --invocation inv-0123456789abcdef0123456789abcdef";
const AGY_MESSAGE: &str = "loom subagents message --worker agy:parser-1 --invocation inv-0123456789abcdef0123456789abcdef --delivery steer --message-id m-1";
const AGY_CANCEL: &str =
    "loom subagents cancel --worker agy:parser-1 --invocation inv-0123456789abcdef0123456789abcdef";

fn payload(command: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": command}})
}

fn context(input: Value) -> Context<'static> {
    Context::for_test(
        &[
            ("LOOM_STAGE_ID", "s"),
            ("LOOM_SESSION_ID", "x"),
            ("LOOM_WORKTREE_PATH", WORKTREE),
        ],
        input,
    )
    .with_subagent(false)
}

fn evaluate(command: &str) -> Result<Verdict, Unparsed> {
    check_with_resolver(&context(payload(command)), |_| Some(TRUSTED.into()))
}

#[track_caller]
fn blocked(command: &str, reason: &str) {
    let verdict = evaluate(command).unwrap();
    let Verdict::Block(block) = verdict else {
        panic!("{command}: expected a block, got {verdict:?}");
    };
    assert_eq!(block.rule, "not-pinned", "{command}");
    assert!(
        block.message.contains(reason),
        "{}: {}",
        command,
        block.message
    );
}

#[test]
fn pins_the_exact_spelling_and_preserves_flags() {
    for command in [
        START.into(),
        START.replacen("loom", TRUSTED, 1),
        format!("{START} 2>&1"),
        format!("{MESSAGE} --text 'keep going; use $HOME | x'"),
        format!("{MESSAGE} --text \"add the tests, then stop\""),
        format!("{MESSAGE} --file /w/doc/note.md"),
        format!("{CANCEL} --reason 'wrong brief'"),
        format!("{CANCEL} --reason '$(id)'"),
        "loom subagents start --check 'cargo test x' --brief '/w/doc/my brief.md' --unit-id u2 --mechanical".into(),
        format!("{AGY_MESSAGE} --text 'keep going; use $HOME | x'"),
        format!("{AGY_CANCEL} --reason 'wrong brief'"),
    ] {
        let expected = command.strip_prefix("loom").map_or_else(
            || command.clone(),
            |rest| format!("{TRUSTED}{rest}"),
        );
        let verdict = evaluate(&command).unwrap();
        let Verdict::Pinned(pinned) = verdict else {
            panic!("{command}: expected pinned, got {verdict:?}");
        };
        assert_eq!(pinned.command, expected);
        assert_eq!(
            pinned.reason,
            "loom: native worker command pinned to the trusted loom binary"
        );
        assert_eq!(pinned.context, "LOOM: ran the native worker command through the trusted loom binary. Wait for its request in your NEXT Bash call with the loom request status line it printed.");
    }
}

#[test]
fn refuses_non_exact_shell_structure() {
    for tail in [
        " | cat",
        " && true",
        "; true",
        " > out.txt",
        " &",
        "\ntrue",
        " 2>&1 x",
        " 2> &1",
        " 2>&1 2>&1",
        "2>&1",
        " 1>&1",
        "\n",
        " <<EOF\nbody\nEOF",
    ] {
        blocked(&format!("{START}{tail}"), "one exact spelling");
    }
    for reason in [
        "$(id)",
        "\x60id\x60",
        "$HOME",
        "\"$(id)\"",
        "\"$HOME\"",
        "\"back\\slash\"",
        "\"!\"",
    ] {
        blocked(&format!("{CANCEL} --reason {reason}"), "one exact spelling");
    }
    for byte in ['\r', '\0'] {
        blocked(
            &format!("{CANCEL} --reason 'x{byte}y'"),
            "newline, carriage return and NUL bytes are not allowed",
        );
    }
    blocked(
        &START.replacen("subagents", "sub\0agents", 1),
        "newline, carriage return and NUL bytes are not allowed",
    );
    blocked(
        &format!("{MESSAGE} --text '{}'", "a".repeat(9000)),
        "exceeds 8192 bytes",
    );
    blocked(
        &format!("{MESSAGE} --text '{}'", "é".repeat(4100)),
        "exceeds 8192 bytes",
    );
}

const WRAPPERS: &[&str] = &[
    "time",
    "command",
    "exec",
    "nohup",
    "timeout 5",
    "timeout -s KILL 5",
    "nice",
    "nice -n 5",
    "setsid",
    "stdbuf -o L",
    "sudo",
    "sudo -E",
    "xargs",
    "/usr/bin/time",
    "!",
    "FOO=1 time",
];

const VERB_SPELLINGS: &[&str] = &[
    "'start'",
    "st\"ar\"t",
    "st'ar't",
    "st\\art",
    "st\"\"art",
    "st\\\nart",
    "START",
    "restart",
];

fn wrapper_reason_cases() -> Vec<(String, &'static str)> {
    vec![
        (format!("time {START}"), "wrapper or shell keyword (time)"),
        (format!("{{ {START}; }}"), "wrapper or shell keyword ({)"),
        (
            format!("if {START}; then true; fi"),
            "wrapper or shell keyword (if)",
        ),
        (format!("FOO=1 {START}"), "NAME=value prefix"),
        (format!("env {START}"), "an env wrapper"),
        (format!("env -u LOOM_SESSION_ID {START}"), "an env wrapper"),
        (format!("bash -c '{START}'"), "a shell -c wrapper"),
        (format!("sh -lc '{START}'"), "a shell -c wrapper"),
        (
            format!("true | xargs {START}"),
            "wrapper or shell keyword (xargs)",
        ),
        (format!("./{START}"), "a relative loom path"),
        (format!("/other/bin/{START}"), "a symlink or other binary"),
        (
            START.replacen("loom", "$LOOM_BIN", 1),
            "a variable binary path",
        ),
        (
            START.replacen("subagents", "\"subagents\"", 1),
            "must begin with loom subagents",
        ),
    ]
}

#[test]
fn detects_tokenized_wrappers_and_obfuscated_worker_verbs() {
    for wrapper in WRAPPERS {
        blocked(&format!("{wrapper} {START}"), "one exact spelling");
    }
    for (command, reason) in wrapper_reason_cases() {
        blocked(&command, reason);
    }
    for verb in VERB_SPELLINGS {
        blocked(&START.replacen("start", verb, 1), "one exact spelling");
    }
    assert_eq!(evaluate(&format!("{START} \"")), Err(Unparsed));
}

fn start_flag_cases() -> Vec<(String, &'static str)> {
    vec![
        (START.replace("--unit-id", "--unit"), "unknown flag --unit"),
        (
            format!("{START} --brief /w/x.md"),
            "flag --brief given twice",
        ),
        (format!("{START} --force yes"), "unknown flag --force"),
        (
            format!("{START} --provider codex"),
            "unknown flag --provider",
        ),
        (format!("{START} --model m"), "unknown flag --model"),
        (format!("{START} --effort high"), "unknown flag --effort"),
        (format!("{START} --after codex:a"), "unknown flag --after"),
        (
            format!("{START} --mechanical yes"),
            "only --flag value pairs",
        ),
        (
            format!("{START} --mechanical=yes"),
            "only --flag value pairs",
        ),
        (
            format!("{START} --mechanical --mechanical"),
            "flag --mechanical given twice",
        ),
    ]
}

fn start_value_cases() -> Vec<(String, &'static str)> {
    vec![
        (START.replace("parser-1", "-bad"), "only --flag value pairs"),
        (
            START.replace("parser-1", "Parser-1"),
            "--unit-id must be a unit id (lower-case letters, digits and -, at most 64)",
        ),
        (
            START.replace("parser-1", "'parser-1'"),
            "--unit-id must be a unit id",
        ),
        (
            START.replace("parser-1", "parser.1"),
            "--unit-id must be a unit id",
        ),
        (
            START.replace("/w/doc/brief.md", "doc/brief.md"),
            "--brief must be an absolute path",
        ),
        (
            START.replace("/w/doc/brief.md", "/w/../etc/brief.md"),
            "without a .. component",
        ),
        (
            START.replace(" --brief /w/doc/brief.md", ""),
            "missing --brief",
        ),
        (
            "loom subagents start\t--unit-id parser-1".into(),
            "one exact spelling",
        ),
    ]
}

fn message_and_cancel_flag_cases() -> Vec<(String, &'static str)> {
    let text = format!("{MESSAGE} --text hi");
    let cancel = format!("{CANCEL} --reason x");
    vec![
        (
            "loom subagents cancel --stage build-api --worker codex:parser-1 --reason x".into(),
            "--stage is the operator form",
        ),
        (
            format!("{MESSAGE} --text hi --file /w/n.md"),
            "--text and --file cannot be given together",
        ),
        (MESSAGE.into(), "one of --text or --file is required"),
        (
            format!("{MESSAGE} --file /w/.."),
            "--file must be an absolute path",
        ),
        (
            cancel.replace("inv-0123456789abcdef0123456789abcdef", "inv-XYZ"),
            "--invocation must be inv- and 32 lowercase hex digits",
        ),
        (
            cancel.replace("codex:", "other:"),
            "--worker must be codex:<unit-id> or agy:<unit-id>",
        ),
        (
            cancel.replace("codex:", "gemini:"),
            "--worker must be codex:<unit-id> or agy:<unit-id>",
        ),
        (
            text.replace("steer", "later"),
            "--delivery must be steer or next-turn",
        ),
        (
            text.replace("m-1", "m.1"),
            "--message-id must be a message id",
        ),
        (CANCEL.into(), "missing --reason"),
    ]
}

#[test]
fn validates_each_verbs_flag_set_and_values() {
    for (command, reason) in start_flag_cases()
        .into_iter()
        .chain(start_value_cases())
        .chain(message_and_cancel_flag_cases())
    {
        blocked(&command, reason);
    }
}

#[test]
fn allows_prose_unrelated_verbs_and_inactive_contexts() {
    for command in [
        "echo \"loom subagents start --provider codex\"",
        "git commit -m \"loom subagents cancel x\"",
        "loom subagents status --worker codex:u1",
        "loom subagents list --worker codex:u1",
        "loom subagents result --worker codex:u1",
        "loom subagents release --worker codex:u1",
        "loom subagents harvest --worker codex:u1",
        "loom subagents watch --worker codex:u1",
        "loom subagents supervise --worker codex:u1",
        "time loom status",
        "time loom subagents status --worker codex:u1",
        "loom memory note 'gotcha: never run loom stage complete early'",
        "loom memory note 'mistake: stage complete ran before the subagents returned'",
        "rg -n pre_tool_hooks loom-hooks/loom-control-complete.sh",
        "cat loom-hooks/loom-control-complete.sh",
        "git commit -m 'fix: complete the loom stage guard'",
        "loom stage list",
        "echo done",
        "echo 'run loom stage complete later'",
        "cat docs/loom-stage-complete.md",
        "rg 'stage complete' loom/",
        "cargo test --lib",
        "echo \"",
    ] {
        assert_eq!(evaluate(command), Ok(Verdict::Allow), "{command}");
    }
    let mut read = payload(START);
    read["tool_name"] = json!("Read");
    assert_eq!(check(&context(read)), Ok(Verdict::Allow));
    assert_eq!(
        check(&Context::for_test(&[], payload(START))),
        Ok(Verdict::Allow)
    );
    assert_eq!(
        entry::run(
            "loom-control-subagents",
            &b"invalid"[..],
            &|_| None,
            &mut Vec::new(),
            &mut Vec::new()
        ),
        0
    );
}

#[test]
fn identity_failures_block_and_post_tool_payloads_allow() {
    let mut agent = payload(START);
    agent["agent_type"] = json!("general-purpose");
    let Verdict::Block(block) = check(&context(agent)).unwrap() else {
        panic!("expected subagent caller to block");
    };
    assert_eq!(block.rule, "not-pinned");
    assert_eq!(block.message, " LOOM_CONTROL_ERROR: only the stage's main agent may start, message or cancel a native worker");

    for key in ["tool_result", "tool_response"] {
        let mut input = payload(START);
        input[key] = Value::Null;
        assert_eq!(
            check_with_resolver(&context(input), |_| Some(TRUSTED.into())),
            Ok(Verdict::Allow)
        );
    }
    let invalid = Context::for_test(&[("LOOM_WORKTREE_PATH", WORKTREE)], payload("echo done"));
    assert_eq!(
        check(&invalid),
        Ok(Verdict::Block(control::control_error(
            "invalid wrapper stage identity"
        )))
    );
}

#[test]
fn refuses_missing_or_shell_unsafe_trusted_paths() {
    let scratch = tempfile::tempdir().unwrap();
    let staged = scratch.path().join("loom");
    fs::write(&staged, "").unwrap();
    fs::set_permissions(&staged, fs::Permissions::from_mode(0o700)).unwrap();
    let ctx = context(payload(START));
    let absent = check_with_resolver(&ctx, |_| {
        control::resolve_trusted_loom(&[staged], Some(scratch.path()))
    });
    assert_eq!(
        absent,
        Ok(Verdict::Block(control::control_error(
            "no trusted loom binary was found (LOOM_BIN or a fixed install location)"
        )))
    );
    let unsafe_path = check_with_resolver(&ctx, |_| Some("/opt/loom bin/loom".into()));
    assert_eq!(
        unsafe_path,
        Ok(Verdict::Block(control::control_error(
            "the trusted loom binary path /opt/loom bin/loom holds characters that would need shell quoting"
        )))
    );
}

#[test]
fn records_the_subagent_block_in_the_ledger() {
    let work = tempfile::tempdir().unwrap();
    let env = |key: &str| match key {
        "LOOM_STAGE_ID" => Some("s".into()),
        "LOOM_SESSION_ID" => Some("x".into()),
        "LOOM_WORKTREE_PATH" => Some(WORKTREE.into()),
        "LOOM_WORK_DIR" => Some(work.path().display().to_string()),
        _ => None,
    };
    let mut input = payload(START);
    input["agent_type"] = json!("general-purpose");
    let mut err = Vec::new();
    let input = Cursor::new(input.to_string().into_bytes());
    assert_eq!(
        entry::run(
            "loom-control-subagents",
            input,
            &env,
            &mut Vec::new(),
            &mut err
        ),
        2
    );
    assert!(String::from_utf8(err)
        .unwrap()
        .starts_with("[loom-control-subagents/not-pinned]"));
    let ledger = fs::read_to_string(work.path().join("heartbeat/s.blocks.jsonl")).unwrap();
    assert_eq!(ledger.lines().count(), 1);
    let row: Value = serde_json::from_str(&ledger).unwrap();
    for (key, value) in [
        ("guard", "loom-control-subagents"),
        ("rule", "not-pinned"),
        ("tool", "Bash"),
        ("subject", START),
        ("stage", "s"),
        ("session", "x"),
        ("role", "subagent"),
    ] {
        assert_eq!(row[key], value, "{key}");
    }
}

#[test]
fn entry_pins_main_agent_and_limits_updated_input() {
    let candidates = [std::env::current_exe().unwrap(), PathBuf::from("/bin/bash")];
    let binary = control::resolve_trusted_loom(&candidates, Some(Path::new(WORKTREE)))
        .expect("an executable outside the fixture worktree and shared temporary directories");
    let env = |key: &str| match key {
        "LOOM_STAGE_ID" => Some("s".into()),
        "LOOM_SESSION_ID" => Some("x".into()),
        "LOOM_WORKTREE_PATH" => Some(WORKTREE.into()),
        "LOOM_BIN" => Some(binary.display().to_string()),
        _ => None,
    };
    let input = Cursor::new(
        json!({
            "tool_name": "Bash",
            "session_id": "x",
            "transcript_path": "/sessions/x.jsonl",
            "tool_input": {
                "command": START,
                "timeout": 5000,
                "description": "Start worker",
                "run_in_background": true,
                "dangerouslyDisableSandbox": true,
            },
        })
        .to_string()
        .into_bytes(),
    );
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        entry::run("loom-control-subagents", input, &env, &mut out, &mut err),
        0
    );
    assert!(err.is_empty());
    let output: Value = serde_json::from_slice(&out).unwrap();
    let hook = &output["hookSpecificOutput"];
    assert_eq!(hook["hookEventName"], "PreToolUse");
    assert_eq!(hook["permissionDecision"], "allow");
    assert_eq!(
        hook["updatedInput"],
        json!({
            "command": format!("{}{}", binary.display(), START.strip_prefix("loom").unwrap()),
            "timeout": 5000,
            "description": "Start worker",
        })
    );
}

#[test]
fn guard_allows_mechanical_and_repeated_checks() {
    let eight: String = (0..8)
        .map(|n| format!(" --check 'cargo test case_{n}'"))
        .collect();
    for tail in [
        " --mechanical",
        " --mechanical 2>&1",
        " --check make",
        " --check \"npm test\" --mechanical --check make",
        eight.as_str(),
    ] {
        let command = format!("{START}{tail}");
        let verdict = evaluate(&command).unwrap();
        let Verdict::Pinned(pinned) = verdict else {
            panic!("{command}: expected pinned, got {verdict:?}");
        };
        assert_eq!(pinned.command, command.replacen("loom", TRUSTED, 1));
    }
}

#[test]
fn guard_refuses_bad_checks() {
    let nine = " --check make".repeat(9);
    let long = format!(" --check '{}'", "a".repeat(1025));
    let shape = "--check must be one line of 1 to 1024 bytes";
    for (tail, reason) in [
        (" --check ''", shape),
        (" --check '  '", shape),
        (long.as_str(), shape),
        (nine.as_str(), "at most 8 --check commands may be given"),
        (" --check \"$(id)\"", "one exact spelling"),
        (" --check", "only --flag value pairs"),
    ] {
        blocked(&format!("{START}{tail}"), reason);
    }
    for command in [
        format!("{MESSAGE} --text hi --check make"),
        format!("{CANCEL} --reason x --check make"),
    ] {
        blocked(&command, "unknown flag --check");
    }
    for command in [
        format!("{MESSAGE} --text hi --mechanical"),
        format!("{CANCEL} --reason x --mechanical"),
    ] {
        blocked(&command, "only --flag value pairs");
    }
}

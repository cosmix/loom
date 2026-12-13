use std::collections::HashMap;
use std::io::{Cursor, Read};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::hooks::guard::context::Context;
use crate::hooks::guard::entry::{run, run_guard};
use crate::hooks::guard::registry::{Guard, OnBadPayload};
use crate::hooks::guard::verdict::{Block, Pinned, Unparsed, Verdict};

struct Outcome {
    code: i32,
    out: String,
    err: String,
}

fn invoke(guard: &Guard, stdin: impl Read + Send + 'static, env: &[(&str, &str)]) -> Outcome {
    let vars: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let lookup = move |key: &str| vars.get(key).cloned();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_guard(guard, stdin, &lookup, &mut out, &mut err);
    Outcome {
        code,
        out: String::from_utf8(out).expect("utf-8 stdout"),
        err: String::from_utf8(err).expect("utf-8 stderr"),
    }
}

fn bash(command: &str) -> Cursor<Vec<u8>> {
    payload(json!({"tool_name": "Bash", "tool_input": {"command": command, "timeout": 5000}}))
}

fn payload(value: Value) -> Cursor<Vec<u8>> {
    Cursor::new(value.to_string().into_bytes())
}

fn guard(check: fn(&Context) -> Result<Verdict, Unparsed>, on_bad_payload: OnBadPayload) -> Guard {
    named_guard("test-guard", check, on_bad_payload)
}

/// A guard under `name`; the registry decides by name whether an unparsable
/// command is refused.
fn named_guard(
    name: &'static str,
    check: fn(&Context) -> Result<Verdict, Unparsed>,
    on_bad_payload: OnBadPayload,
) -> Guard {
    Guard {
        name,
        check,
        on_bad_payload,
        requires_env: &[],
    }
}

fn allow(_: &Context) -> Result<Verdict, Unparsed> {
    Ok(Verdict::Allow)
}

fn refuse(_: &Context) -> Result<Verdict, Unparsed> {
    Ok(Verdict::Block(Block::new(
        "some-rule",
        " LOOM: BLOCKED - no.",
    )))
}

fn refuse_under(_: &Context) -> Result<Verdict, Unparsed> {
    Ok(Verdict::Block(
        Block::under("other-guard", "r", "\nsecond line\n")
            .with_subject("s")
            .with_tool("Write"),
    ))
}

fn panics(_: &Context) -> Result<Verdict, Unparsed> {
    panic!("guard bug")
}

fn parses(ctx: &Context) -> Result<Verdict, Unparsed> {
    ctx.parse()?;
    Ok(Verdict::Allow)
}

fn warns(_: &Context) -> Result<Verdict, Unparsed> {
    Ok(Verdict::Warn("careful".into()))
}

fn pins(_: &Context) -> Result<Verdict, Unparsed> {
    Ok(Verdict::Pinned(Pinned {
        command: "/bin/loom stage complete s".into(),
        reason: "pinned".into(),
        context: "ran it".into(),
    }))
}

/// A stdin held open: no EOF for longer than the read deadline.
struct Stall;

impl Read for Stall {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        std::thread::sleep(Duration::from_secs(3));
        Ok(0)
    }
}

#[test]
fn an_unknown_name_allows_and_says_so() {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run("no-such-guard", Stall, &|_| None, &mut out, &mut err);
    assert_eq!(code, 0);
    assert!(String::from_utf8_lossy(&err).contains("unknown hook"));
}

#[test]
fn an_unmet_requirement_allows_without_reading() {
    let mut needy = guard(refuse, OnBadPayload::Block);
    needy.requires_env = &["LOOM_SESSION_ID"];
    let outcome = invoke(&needy, Cursor::new(Vec::new()), &[("LOOM_SESSION_ID", "")]);
    assert_eq!(
        (outcome.code, outcome.err.as_str(), outcome.out.as_str()),
        (0, "", "")
    );
    assert_eq!(
        invoke(&needy, bash("x"), &[("LOOM_SESSION_ID", "s")]).code,
        2
    );
}

#[test]
fn bad_payloads_block_a_blocking_guard_with_one_line() {
    let blocking = guard(allow, OnBadPayload::Block);
    let shapes: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"{\"tool_name\":\"Ba".to_vec(),
        b"{}".to_vec(),
        b"[1]".to_vec(),
        b"{\"tool_name\":\"\"}".to_vec(),
        b"{\"tool_name\":3}".to_vec(),
        vec![b' '; 1024 * 1024 + 1],
    ];
    for raw in shapes {
        let outcome = invoke(&blocking, Cursor::new(raw), &[]);
        assert_eq!(outcome.code, 2);
        assert_eq!(
            outcome.err,
            "[test-guard/bad-payload] LOOM: BLOCKED - tool call metadata could not be parsed (the hook input was empty or not a JSON object with a tool_name). Retry the call.\n"
        );
    }
}

#[test]
fn bad_payloads_allow_an_advisory_guard_silently() {
    let advisory = guard(refuse, OnBadPayload::Allow);
    for raw in [&b""[..], b"{}", b"not json"] {
        let outcome = invoke(&advisory, Cursor::new(raw.to_vec()), &[]);
        assert_eq!((outcome.code, outcome.err.as_str()), (0, ""));
    }
}

#[test]
fn a_stdin_held_open_is_a_bad_payload_within_the_deadline() {
    let started = Instant::now();
    let outcome = invoke(&guard(allow, OnBadPayload::Block), Stall, &[]);
    assert_eq!(outcome.code, 2);
    assert!(outcome.err.starts_with("[test-guard/bad-payload] "));
    assert!(started.elapsed() < Duration::from_millis(2500));
}

#[test]
fn another_tool_allows() {
    let outcome = invoke(
        &guard(refuse, OnBadPayload::Block),
        payload(json!({"tool_name": "Read"})),
        &[],
    );
    assert_eq!((outcome.code, outcome.err.as_str()), (0, ""));
}

#[test]
fn a_panic_blocks_with_the_tag_first() {
    let outcome = invoke(&guard(panics, OnBadPayload::Allow), bash("ls"), &[]);
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.err,
        "[test-guard/internal] LOOM: BLOCKED - the guard failed internally; retry the call.\n"
    );
}

/// Run a guard that only parses, registered as `name`, over `command`.
fn parse_under(name: &'static str, command: &str) -> Outcome {
    let parsing = named_guard(name, parses, OnBadPayload::Allow);
    invoke(&parsing, bash(command), &[])
}

#[test]
fn an_unparsable_command_blocks_naming_the_reason() {
    let outcome = parse_under("git-add-guard", "git status 'open");
    assert_eq!(outcome.code, 2);
    assert_eq!(
        outcome.err,
        "[git-add-guard/unparsed] LOOM: BLOCKED - the command could not be parsed (unterminated quote or substitution). Fix the quoting and retry.\n"
    );
}

#[test]
fn an_unparsable_command_without_a_needle_is_allowed() {
    let outcome = parse_under("git-add-guard", "echo 'open");
    assert_eq!(
        (outcome.code, outcome.err.as_str(), outcome.out.as_str()),
        (0, "", "")
    );
}

#[test]
fn a_fail_open_guard_allows_an_unparsable_command() {
    let outcome = parse_under("poll-guard", "git status 'open");
    assert_eq!(
        (outcome.code, outcome.err.as_str(), outcome.out.as_str()),
        (0, "", "")
    );
}

#[test]
fn ansi_c_quoting_in_an_unparsable_command_blocks() {
    let outcome = parse_under("git-add-guard", "echo $'x' 'open");
    assert_eq!(outcome.code, 2);
    assert!(outcome.err.starts_with("[git-add-guard/unparsed] "));
}

#[test]
fn a_block_prints_its_tag_and_message() {
    let outcome = invoke(&guard(refuse, OnBadPayload::Block), bash("ls"), &[]);
    assert_eq!(
        (outcome.code, outcome.err.as_str()),
        (2, "[test-guard/some-rule] LOOM: BLOCKED - no.\n")
    );
    let outcome = invoke(&guard(refuse_under, OnBadPayload::Block), bash("ls"), &[]);
    assert_eq!(outcome.err, "[other-guard/r]\nsecond line\n");
}

#[test]
fn a_warning_and_a_pin_answer_on_stdout() {
    let outcome = invoke(&guard(warns, OnBadPayload::Block), bash("ls"), &[]);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.out,
        "{\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"additionalContext\":\"LOOM_HOOK_WARN: careful\"}}\n"
    );
    let outcome = invoke(
        &guard(pins, OnBadPayload::Block),
        bash("loom stage complete s"),
        &[],
    );
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.out,
        "{\"hookSpecificOutput\":{\"hookEventName\":\"PreToolUse\",\"permissionDecision\":\"allow\",\"permissionDecisionReason\":\"pinned\",\"updatedInput\":{\"command\":\"/bin/loom stage complete s\",\"timeout\":5000},\"additionalContext\":\"ran it\"}}\n"
    );
}

fn ledger_rows(work: &std::path::Path) -> Vec<Value> {
    let text =
        std::fs::read_to_string(work.join("heartbeat/stage-1.blocks.jsonl")).unwrap_or_default();
    text.lines()
        .map(|line| serde_json::from_str(line).expect("json row"))
        .collect()
}

/// The ledger row's fields after the time stamp, joined with `|`.
fn row_fields(row: &Value) -> String {
    [
        "stage", "session", "role", "guard", "rule", "tool", "subject",
    ]
    .map(|key| row[key].as_str().unwrap_or("?"))
    .join("|")
}

#[test]
fn a_block_records_a_ledger_row_with_the_role() {
    let dir = tempfile::tempdir().expect("temp dir");
    let work = dir.path().to_str().expect("utf-8 path");
    let env = [
        ("LOOM_WORK_DIR", work),
        ("LOOM_STAGE_ID", "stage-1"),
        ("LOOM_SESSION_ID", "sess"),
    ];
    invoke(&guard(refuse, OnBadPayload::Block), bash("ls -la"), &env);
    let sub = json!({"tool_name": "Bash", "agent_type": "x", "tool_input": {"command": "x"}});
    invoke(
        &guard(refuse_under, OnBadPayload::Block),
        payload(sub),
        &env,
    );
    invoke(
        &guard(allow, OnBadPayload::Block),
        Cursor::new(Vec::new()),
        &env,
    );
    let rows: Vec<String> = ledger_rows(dir.path()).iter().map(row_fields).collect();
    assert_eq!(
        rows,
        [
            "stage-1|sess|main|test-guard|some-rule|Bash|ls -la",
            "stage-1|sess|subagent|other-guard|r|Write|s",
            "stage-1|sess|main|test-guard|bad-payload|unknown|",
        ]
    );
}

#[test]
fn the_codex_lane_records_no_row() {
    let dir = tempfile::tempdir().expect("temp dir");
    let work = dir.path().to_str().expect("utf-8 path");
    let env = [
        ("LOOM_WORK_DIR", work),
        ("LOOM_STAGE_ID", "stage-1"),
        ("LOOM_SESSION_ID", "sess"),
        ("LOOM_CODEX_FORWARD", "1"),
    ];
    assert_eq!(
        invoke(&guard(refuse, OnBadPayload::Block), bash("ls"), &env).code,
        2
    );
    assert!(ledger_rows(dir.path()).is_empty());
}

use std::fs::{self, File, FileTimes};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use super::*;
use crate::hooks::guard::entry;

fn payload(tool: &str, command: &str) -> Value {
    json!({"tool_name": tool, "tool_input": {"command": command}})
}

fn evaluate(command: &str) -> Verdict {
    check(&Context::for_test(&[], payload("Bash", command))).unwrap()
}

#[track_caller]
fn refused(command: &str, verdict: Verdict, rule: &str) -> Block {
    let Verdict::Block(block) = verdict else {
        panic!("{command}: expected {rule}, got {verdict:?}");
    };
    assert_eq!(block.rule, rule, "{command}");
    block
}

#[test]
fn stdout_refusals() {
    for command in [
        "loom stage dispute-contract s --contract c --reason r 2>&1 | grep -v '^LOOM_RELAY' | tail -15",
        "loom stage commit s -m x | rg -o y",
        "loom stage commit s -m \"$(cat <<'EOF'\nmsg\nEOF\n)\" 2>&1 | rg x",
        "loom stage block s \"x\" > /dev/null",
        "loom stage block s x &",
        "loom stage block s x &>f",
        "loom stage block s x 1>f",
        "loom stage block s x >> f",
        "loom stage block s x | tee f",
        "loom check integration-verify > o",
        "loom stage dispute-contract s --contract a --contract b --reason r | head",
        "loom stage commit s -m x 2>&1 | tail -3 | rg x",
        "loom stage commit s -m x | tail -3 > f",
        "loom stage commit s -m x | tail -n 3 > f",
        "loom stage commit s -m x | tail -0",
        "loom stage commit s -m x | tail -f",
        "loom stage commit s -m x | tail -3 f",
        "loom stage commit s -m x | tail -n3",
        "loom stage commit s -m x | tail --lines=3",
        "loom stage commit s -m x | head -3",
        "x=$(loom stage commit s)",
        "bash -c 'loom stage block s x' | rg y",
        "bash -c 'loom stage block s x'",
        "(loom stage block s x)",
        "echo `loom stage commit s`",
        "/abs/bin/loom stage commit s | rg x",
        "cd d && loom stage block s x | head",
        "env A=1 loom stage dispute-criteria s --criterion-index 0 --reason r | grep x",
        "loom stage dispute-criteria s --field impact-tests --test t --reason r | head",
        "loom stage block s x; loom stage commit s | rg y",
        "loom check s --criterion 2 > log 2>&1",
        "loom stage commit s | (cat); tail -3",
        "loom stage commit s | (grep x); tail -3",
    ] {
        refused(command, evaluate(command), "relay-stdout");
    }
}

#[test]
fn stdout_refusals_in_groups_and_nested_commands() {
    for command in [
        "loom check s --criterion 3 >> log",
        "loom stage dispute-criteria s --reason r --criterion-index 0 > out",
        "out=$(cd loom && loom stage commit s -m x)",
        "x=`true; loom stage block s x`",
        "x=$(\nloom stage commit s\n)",
        "bash -c 'cd d && loom stage block s x'",
        "{ loom stage commit s; } | rg x",
        "{ loom stage commit s; } 2>&1 | grep -v '^LOOM'",
        "for i in 1; do loom stage block s x; done > f",
        "{ loom stage commit s; echo ok; } | rg x",
        "{ loom stage block s x && true; } > f",
        "if loom check s; then echo ok; fi > log",
        "if x; then loom stage commit s; else :; fi | head",
        "for s in a; do loom stage block $s x; echo; done > f",
        "while true; do loom stage block s x; break; done | tee f",
        "if x; then { loom stage commit s; echo; } 2>&1 | rg y; fi",
        "{ loom stage commit s\necho ok\n} | rg x",
        "{ { loom stage commit s -m x; }; } > /dev/null",
        "{ if true; then loom stage commit s -m x; fi; } > /dev/null",
        "( ( loom stage commit s -m x ) ) > /dev/null",
    ] {
        refused(command, evaluate(command), "relay-stdout");
    }
}

#[test]
fn relay_line_filters() {
    for command in [
        "loom memory note a 2>&1 | grep -v LOOM_RELAY",
        "loom memory note a | rg -v RELAY_V1",
        "{ loom memory note a; } 2>&1 | grep -v LOOM_RELAY",
        "{ loom memory note a; echo; } 2>&1 | grep -v LOOM_RELAY",
        "for i in 1; do loom memory note a; { echo; }; done | grep -v LOOM_RELAY",
        "loom knowledge context --query x | sed -n \"/^LOOM/p\"",
        "loom memory note x | (grep -v LOOM_R)",
        "loom memory note x | { grep -v LOOM_R; }",
        "loom memory note x | ((grep -v LOOM_R))",
        "loom memory note x | (grep -v LOOM_R) 2>&1",
        "loom memory note x | ({ grep -v LOOM_R; })",
        "loom memory note \"$(date)\" | (grep -v LOOM_R)",
        "loom memory note x | (cat) | grep LOOM_R",
        "loom memory note x | (cat) 2>&1 | (grep LOOM_R)",
        "loom memory note x | if grep -v LOOM_R; then :; fi",
        "loom memory note x | while grep -v LOOM_R; do :; done",
    ] {
        refused(command, evaluate(command), "relay-filter");
    }
}

#[test]
fn visible_or_unrelated_calls() {
    for command in [
        "loom stage commit s -m x",
        "loom stage commit s -m x 2>&1 | tail -3",
        "loom stage commit s -m x 2>&1 | tail -n 3",
        "loom stage commit s -m x |& tail -3",
        "loom stage commit s -m x 2>/dev/null",
        "loom stage commit s -m x ; echo done | rg x",
        "loom stage commit s -m x && git log | tail -3",
        "rg LOOM_RELAY_V1 loom/src",
        "loom stage complete s 2>&1 | head -5",
        "loom memory note a | rg x",
        "echo LOOM_RELAY",
        "loom stage commit s -m \"feat: a | b LOOM_RELAY\"",
        "loom stage commit s -m \"$(cat <<'EOF'\nfeat: a | b LOOM_RELAY\nEOF\n)\"",
        "loom stage commit s -m \"$(cat <<'EOF'\nfeat: a | b LOOM_RELAY\nEOF\n)\" 2>&1 | tail -3",
        "loom stage commit s -m x\ngit log | head",
        "loom stage block s x && echo done | grep LOOM_RELAY",
        "loom memory note a",
        "loom check s --criterion 2 2>&1 | tail -3",
        "loom check s --criterion 2 2>/dev/null",
        "loom stage commit s -m x 2>>f",
        "{ loom stage commit s; } 2>&1 | tail -3",
        "for i in 1; do loom stage block s x; done",
        "echo $(date); loom stage commit s",
        "if loom check s; then echo ok; fi",
        "{ loom stage commit s; echo ok; }",
        "for s in a; do loom stage block $s x; done",
        "{ echo a; } | rg x; loom stage commit s",
        "if true; then echo; fi > f; loom stage commit s 2>&1 | tail -3",
        "loom stage commit s; { echo; } | rg x",
        "{ loom stage commit s; echo ok; } 2>&1 | tail -3",
        "{ loom memory note a; echo hi | grep LOOM_RELAY; }",
        "{ echo a; } | grep LOOM_RELAY; loom memory note a",
        "loom memory note x | (cat); grep LOOM_R f",
        "loom memory note x | (echo; grep -v LOOM_R)",
        "loom memory note \"$(grep LOOM_R f)\" | cat",
    ] {
        assert_eq!(evaluate(command), Verdict::Allow, "{command}");
    }
}

#[test]
fn background_bool_and_string_use_the_same_refusal() {
    for (command, background) in [
        ("loom check integration-verify", json!(true)),
        ("loom check integration-verify", json!("true")),
        (
            "loom stage dispute-contract s --contract c --reason r",
            json!(true),
        ),
    ] {
        let mut input = payload("Bash", command);
        input["tool_input"]["run_in_background"] = background;
        let verdict = check(&Context::for_test(&[], input)).unwrap();
        let block = refused(command, verdict, "relay-stdout");
        assert!(block.message.contains("(it runs in the background)"));
    }
}

#[test]
fn redirect_checks_distinguish_stdout_from_other_descriptors() {
    for (redirect, captures) in [
        (">|f", true),
        ("&>>f", true),
        (">&f", true),
        ("1>&2", false),
        (">&2", false),
        ("2>&1", false),
    ] {
        let command = format!("loom stage commit s {redirect}");
        if captures {
            refused(&command, evaluate(&command), "relay-stdout");
        } else {
            assert_eq!(evaluate(&command), Verdict::Allow, "{command}");
        }
    }
}

#[test]
fn stdout_refusal_precedes_filter_and_names_the_wire_kind() {
    let command = "loom stage dispute-criteria s --field=impact-tests | grep LOOM_RELAY";
    let block = refused(command, evaluate(command), "relay-stdout");
    assert_eq!(
        block.message,
        " BLOCKED: `loom stage dispute-criteria` relays a file-dispute request through the LOOM_RELAY_V1 line on its stdout, and this call would hide it (its stdout is redirected or piped away). Run it alone, in the foreground, unredirected; `2>&1 | tail -N` is the only filter allowed."
    );
}

#[test]
fn reports_first_relay_invocation_in_a_piped_group() {
    let command = "{ loom memory note a; loom knowledge context; } | cat | grep LOOM_RELAY";
    let block = refused(command, evaluate(command), "relay-filter");
    assert!(block
        .message
        .contains("`loom memory note` relays a memory request"));
}

#[test]
fn follows_relay_output_past_a_group_in_the_pipeline() {
    let command = "loom memory note a | { cat; } | grep LOOM_RELAY";
    refused(command, evaluate(command), "relay-filter");
    let command = "loom memory note a | { echo ok | grep LOOM_RELAY; }";
    assert_eq!(evaluate(command), Verdict::Allow);
}

#[test]
fn maps_remaining_stdout_guarded_verbs() {
    for (command, kind) in [
        ("loom stage dispute-criteria s", "dispute"),
        ("loom stage dispute-findings s", "file-dispute"),
        ("loom stage dispute-integrity s", "file-dispute"),
        ("loom stage merge s --resolved", "merge-resolved"),
        ("loom stage adjudicate s", "verdict"),
        ("loom stage contracts freeze s", "freeze-contracts"),
        ("loom handoff", "handoff"),
    ] {
        let command = format!("{command} > out");
        let block = refused(&command, evaluate(&command), "relay-stdout");
        assert!(block.message.contains(&format!("relays a {kind} request")));
    }
    assert_eq!(evaluate("loom stage merge s > out"), Verdict::Allow);
    assert_eq!(
        evaluate("loom stage contracts list s > out"),
        Verdict::Allow
    );
}

#[test]
fn inactive_calls_skip_parsing() {
    let malformed = "loom stage commit \"";
    let input = payload("Read", malformed);
    assert_eq!(check(&Context::for_test(&[], input)), Ok(Verdict::Allow));
    assert_eq!(evaluate("echo \""), Verdict::Allow);
    let input = payload("Bash", malformed);
    let scratch = tempfile::tempdir().unwrap();
    let scratch = scratch.path().to_str().unwrap();
    for (session, scratch, code) in [
        (None, None, 0),
        (Some("s"), None, 0),
        (Some("s"), Some(scratch), 2),
    ] {
        let env = |key: &str| match key {
            "LOOM_SESSION_ID" => session.map(str::to_owned),
            "LOOM_SCRATCH_DIR" => scratch.map(str::to_owned),
            _ => None,
        };
        let mut err = Vec::new();
        assert_eq!(
            entry::run(
                "loom-relay-guard",
                std::io::Cursor::new(input.to_string().into_bytes()),
                &env,
                &mut Vec::new(),
                &mut err
            ),
            code
        );
        if code == 2 {
            assert!(String::from_utf8(err)
                .unwrap()
                .starts_with("[loom-relay-guard/unparsed]"));
        } else {
            assert!(err.is_empty());
        }
    }
}

#[test]
fn records_one_block_ledger_row() {
    let work = tempfile::tempdir().unwrap();
    let env = |key: &str| match key {
        "LOOM_STAGE_ID" | "LOOM_SESSION_ID" => Some("s".into()),
        "LOOM_WORK_DIR" | "LOOM_SCRATCH_DIR" => Some(work.path().display().to_string()),
        _ => None,
    };
    let command =
        "loom stage dispute-contract s --contract c --reason r | grep -v '^LOOM_RELAY' | tail -15";
    let mut err = Vec::new();
    let input = std::io::Cursor::new(payload("Bash", command).to_string().into_bytes());
    assert_eq!(
        entry::run("loom-relay-guard", input, &env, &mut Vec::new(), &mut err),
        2
    );
    assert!(String::from_utf8(err)
        .unwrap()
        .starts_with("[loom-relay-guard/relay-stdout]"));
    let ledger = fs::read_to_string(work.path().join("heartbeat/s.blocks.jsonl")).unwrap();
    assert_eq!(ledger.lines().count(), 1);
    let row: Value = serde_json::from_str(&ledger).unwrap();
    for (key, value) in [
        ("guard", "loom-relay-guard"),
        ("rule", "relay-stdout"),
        ("tool", "Bash"),
        ("subject", command),
        ("stage", "s"),
        ("session", "s"),
        ("role", "main"),
    ] {
        assert_eq!(row[key], value, "{key}");
    }
}

fn marker_call(dir: &Path, command: &str, id: &str) -> Verdict {
    let mut input = payload("Bash", command);
    input["tool_use_id"] = json!(id);
    check(&Context::for_test(
        &[("LOOM_SCRATCH_DIR", dir.to_str().unwrap())],
        input,
    ))
    .unwrap()
}

#[test]
fn control_calls_create_empty_private_markers() {
    let scratch = tempfile::tempdir().unwrap();
    for (id, command) in [
        ("toolu_A", "loom stage block s1 \"why\""),
        ("toolu_C", "loom stage complete s1"),
        ("toolu_W", "loom subagents start"),
    ] {
        assert_eq!(marker_call(scratch.path(), command, id), Verdict::Allow);
        let meta = fs::metadata(scratch.path().join(format!(".pre-{id}"))).unwrap();
        assert_eq!(meta.len(), 0);
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    }
}

#[test]
fn stage_units_amend_relays_as_worker_control() {
    let scratch = tempfile::tempdir().unwrap();
    for (id, command) in [
        ("toolu_U", "loom stage units amend s u --owns src/a.py"),
        ("toolu_R", "loom stage units amend s u --owns src/a.rs"),
    ] {
        assert_eq!(marker_call(scratch.path(), command, id), Verdict::Allow);
        assert!(scratch.path().join(format!(".pre-{id}")).is_file());
    }
}

#[test]
fn stage_units_show_relays_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    for (id, command) in [
        ("toolu_S", "loom stage units show s"),
        ("toolu_H", "loom stage units amend -h"),
    ] {
        assert_eq!(marker_call(scratch.path(), command, id), Verdict::Allow);
    }
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
}

#[test]
fn memory_and_refused_calls_create_no_marker() {
    let scratch = tempfile::tempdir().unwrap();
    assert_eq!(
        marker_call(scratch.path(), "loom memory note x", "toolu_M"),
        Verdict::Allow
    );
    let command = "loom stage block s1 why > out.txt";
    refused(
        command,
        marker_call(scratch.path(), command, "toolu_B"),
        "relay-stdout",
    );
    let command = "loom stage complete s1 | cat LOOM_RELAY";
    refused(
        command,
        marker_call(scratch.path(), command, "toolu_F"),
        "relay-filter",
    );
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
}

#[test]
fn invalid_call_ids_create_no_marker() {
    let scratch = tempfile::tempdir().unwrap();
    for id in ["../evil", "", &"a".repeat(129)] {
        assert_eq!(
            marker_call(scratch.path(), "loom stage block s1 why", id),
            Verdict::Allow
        );
    }
    assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 0);
}

#[test]
fn stale_markers_are_pruned_and_current_marker_is_replaced() {
    let scratch = tempfile::tempdir().unwrap();
    let old = scratch.path().join(".pre-old");
    let recent = scratch.path().join(".pre-recent");
    let replaced = scratch.path().join(".pre-toolu_D");
    let target = scratch.path().join("unrelated");
    let stale_time = SystemTime::now() - Duration::from_secs(7200);
    File::create(&old)
        .unwrap()
        .set_times(FileTimes::new().set_modified(stale_time))
        .unwrap();
    fs::write(&recent, "recent").unwrap();
    fs::write(&target, "untouched").unwrap();
    symlink(&target, &replaced).unwrap();

    assert_eq!(
        marker_call(scratch.path(), "loom stage block s1 why", "toolu_D"),
        Verdict::Allow
    );
    assert!(!old.exists());
    assert_eq!(fs::read_to_string(recent).unwrap(), "recent");
    assert_eq!(fs::read_to_string(target).unwrap(), "untouched");
    assert!(fs::symlink_metadata(&replaced).unwrap().is_file());
    assert_eq!(fs::metadata(replaced).unwrap().len(), 0);
}

#[test]
fn nested_relay_pipelines_are_read_once() {
    // Each level's consumer holds the next level's script: finding where
    // its own consumer starts must not parse that script again.
    let depth = 30;
    let command = format!(
        "{}{}{}",
        "loom stage complete x | cat $(".repeat(depth),
        "a ".repeat(120_000),
        ") | x".repeat(depth)
    );
    let started = std::time::Instant::now();
    assert!(matches!(evaluate(&command), Verdict::Allow));
    let took = started.elapsed();
    assert!(took < Duration::from_secs(10), "{took:?}");
}

#[test]
fn a_nul_byte_in_the_spelling_passes_no_prefilter() {
    let command = "lo\u{0}om stage block x | grep y";
    refused(command, evaluate(command), "relay-stdout");
}

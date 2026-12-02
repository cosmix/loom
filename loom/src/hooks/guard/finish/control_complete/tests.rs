use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};

use serde_json::{json, Value};

use super::*;
use crate::hooks::guard::{entry, registry};

pub(super) const BIN: &str = "/installed/bin/loom";
pub(super) const BARE: &str = "loom stage complete build-api";
pub(super) const PINNED: &str = "/installed/bin/loom stage complete build-api";
const WORKTREE: &str = "/repo/.worktrees/build-api";
const NAME: &str = "loom-control-complete";

fn payload(raw: &str) -> Value {
    json!({"tool_name":"Bash", "tool_input":{"command":raw}})
}

fn context(input: Value, extra: &[(&str, &str)]) -> Context<'static> {
    let mut vars = vec![
        ("LOOM_STAGE_ID", "build-api"),
        ("LOOM_SESSION_ID", "session-123"),
        ("LOOM_WORKTREE_PATH", WORKTREE),
    ];
    vars.extend_from_slice(extra);
    Context::for_test(&vars, input).with_subagent(false)
}

fn fixture_check(ctx: &Context) -> Result<Verdict, Unparsed> {
    check_with_resolver(ctx, |_| Some(BIN.into()))
}

pub(super) fn verdict(raw: &str) -> Result<Verdict, Unparsed> {
    fixture_check(&context(payload(raw), &[]))
}

pub(super) fn refusal(raw: &str) -> Block {
    match verdict(raw) {
        Ok(Verdict::Block(block)) => {
            assert_eq!(block.rule, "not-pinned", "{raw}");
            block
        }
        other => panic!("expected refusal for {raw:?}, got {other:?}"),
    }
}

#[test]
fn main_rewrites_only_the_plain_completion_and_approved_pipeline() {
    for command in [
        BARE.into(),
        format!("{BARE} 2>&1 | tail -30"),
        format!("{BARE} 2 >&1"),
        format!("{BARE} | tail -n 15"),
        format!("{BARE}|head -n 5"),
        format!("{PINNED} 2>&1 | head -5"),
    ] {
        let Ok(Verdict::Pinned(pinned)) = verdict(&command) else {
            panic!("expected rewrite for {command}");
        };
        assert_eq!(pinned.command, PINNED);
        assert_eq!(
            pinned.reason,
            "loom: completion rewritten to the pinned command"
        );
    }
    for suffix in [
        "; rm -rf .",
        " && echo ok",
        " --force-unsafe",
        " | tail -30 | sh",
        " > out.txt",
        " 2>1",
        " | tail -$(id)",
        " 2>&1 2>&1",
        " |& tail -30",
        " | tail -f",
        " | tail -n 15 extra",
        " | cat",
        " | tail -30 &",
        " 2 %%SEP%% 1",
        " | tail -30\ntrue",
    ] {
        refusal(&format!("{BARE}{suffix}"));
    }
    for command in [
        r#"loom stage complete "build-api""#,
        r"loom stage complete build-ap\i",
        "LOOM stage complete build-api",
        "/tmp/fake/loom stage complete build-api",
    ] {
        refusal(command);
    }
}

#[test]
fn entry_returns_pinned_json_and_records_subagent_refusal() {
    let work = tempfile::tempdir().unwrap();
    let env = stage_env(work.path());
    let guard = registry::Guard {
        check: fixture_check,
        ..*registry::find(NAME).unwrap()
    };
    let mut input = payload(PINNED);
    input["tool_input"] = json!({
        "command": PINNED, "timeout": 300000, "description": "Complete",
        "run_in_background": true, "dangerouslyDisableSandbox": true,
    });
    let (rc, output, err) = invoke(&guard, &env, input);
    assert_eq!((rc, err.as_str()), (0, ""));
    assert_eq!(
        output["hookSpecificOutput"],
        json!({
            "hookEventName":"PreToolUse", "permissionDecision":"allow",
            "permissionDecisionReason":"loom: pinned completion command",
            "updatedInput":{"command":PINNED,"timeout":300000,"description":"Complete"},
            "additionalContext": format!("LOOM: ran the pinned completion command {PINNED}; its output is not piped. Read the Host job line."),
        })
    );
    assert!(work.path().join("heartbeat/build-api.json").is_file());
    let mut input = payload(BARE);
    input["agent_type"] = json!("loom-software-engineer");
    let (rc, output, err) = invoke(&guard, &env, input);
    assert_eq!(rc, 2);
    assert_eq!(output, Value::Null);
    assert_eq!(
        err,
        format!(
            "[{NAME}/not-pinned] LOOM_CONTROL_ERROR: retry with the pinned command: {PINNED}\n"
        )
    );
    let ledger = fs::read(work.path().join("heartbeat/build-api.blocks.jsonl")).unwrap();
    let row: Value = serde_json::from_slice(&ledger).unwrap();
    for (field, value) in [
        ("guard", NAME),
        ("rule", "not-pinned"),
        ("role", "subagent"),
        ("tool", "Bash"),
        ("stage", "build-api"),
        ("session", "session-123"),
        ("subject", BARE),
    ] {
        assert_eq!(row[field], value);
    }
}

fn stage_env(work: &Path) -> impl Fn(&str) -> Option<String> + '_ {
    move |key: &str| match key {
        "LOOM_WORK_DIR" => Some(work.to_str().unwrap().into()),
        "LOOM_STAGE_ID" => Some("build-api".into()),
        "LOOM_SESSION_ID" => Some("session-123".into()),
        "LOOM_WORKTREE_PATH" => Some(WORKTREE.into()),
        _ => None,
    }
}

fn invoke(
    guard: &registry::Guard,
    env: &dyn Fn(&str) -> Option<String>,
    input: Value,
) -> (i32, Value, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let rc = entry::run_guard(
        guard,
        std::io::Cursor::new(input.to_string()),
        env,
        &mut out,
        &mut err,
    );
    let output = if out.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&out).unwrap()
    };
    (rc, output, String::from_utf8(err).unwrap())
}

#[test]
fn registry_skips_missing_identity_before_reading_payload() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let rc = entry::run(
        NAME,
        b"invalid JSON".as_slice(),
        &|_| None,
        &mut out,
        &mut err,
    );
    assert_eq!(rc, 0);
    assert!(out.is_empty() && err.is_empty());
    let rc = entry::run(
        NAME,
        b"invalid JSON".as_slice(),
        &|_| Some("id".into()),
        &mut out,
        &mut err,
    );
    assert_eq!(rc, 2);
    assert!(out.is_empty());
}

fn caller_cases() -> Vec<(&'static str, &'static str, Value, bool, bool, &'static str)> {
    caller_main_cases()
        .into_iter()
        .chain(caller_other_cases())
        .collect()
}

fn caller_main_cases() -> [(&'static str, &'static str, Value, bool, bool, &'static str); 5] {
    [
        (
            PINNED,
            "agent_type",
            json!("loom-software-engineer"),
            true,
            false,
            "allow",
        ),
        (
            PINNED,
            "agent_type",
            json!("loom-software-engineer"),
            false,
            true,
            "allow",
        ),
        (
            PINNED,
            "transcript_path",
            json!("/x/odd.txt"),
            false,
            true,
            "allow",
        ),
        (
            BARE,
            "transcript_path",
            json!("/x/odd.txt"),
            false,
            false,
            "block",
        ),
        (
            BARE,
            "transcript_path",
            json!("/x/S.jsonl"),
            false,
            true,
            "pin",
        ),
    ]
}

fn caller_other_cases() -> [(&'static str, &'static str, Value, bool, bool, &'static str); 4] {
    [
        (BARE, "tool_result", Value::Null, false, false, "allow"),
        (PINNED, "tool_response", json!({}), false, false, "allow"),
        (
            "cargo test",
            "session_id",
            json!("S"),
            false,
            false,
            "allow",
        ),
        (
            "loom stage complete build-api; true",
            "session_id",
            json!("S"),
            false,
            false,
            "block",
        ),
    ]
}

#[test]
fn caller_and_result_determine_allow_and_heartbeat() {
    let work = tempfile::tempdir().unwrap();
    let vars = [("LOOM_WORK_DIR", work.path().to_str().unwrap())];
    let heartbeat = work.path().join("heartbeat/build-api.json");
    for (raw, field, value, subagent, expected_mark, expected_verdict) in caller_cases() {
        let _ = fs::remove_file(&heartbeat);
        let mut input = payload(raw);
        input["session_id"] = json!("S");
        input[field] = value;
        let verdict = fixture_check(&context(input, &vars).with_subagent(subagent)).unwrap();
        let kind = match verdict {
            Verdict::Allow => "allow",
            Verdict::Pinned(_) => "pin",
            Verdict::Block(_) => "block",
            Verdict::Warn(_) => "warn",
        };
        assert_eq!(kind, expected_verdict, "{raw} {field}");
        assert_eq!(heartbeat.is_file(), expected_mark, "{raw} {field}");
    }
}

fn inactive_session_contexts() -> [(&'static str, &'static str, &'static str); 4] {
    [
        ("/repo", "merge", "/scratch"),
        ("/repo", "adjudication", "/scratch"),
        ("/repo", "knowledge", ""),
        ("/outer/.worktrees/container/repo", "", ""),
    ]
}

fn knowledge_work_dirs() -> [(&'static str, Option<&'static str>); 5] {
    [
        ("/repo/.loom/work", Some("/repo")),
        ("/repo/.work", None),
        ("relative/.loom/work", None),
        ("/.loom/work", None),
        ("", None),
    ]
}

fn knowledge_block_message(checkout: Option<&str>) -> &'static str {
    if checkout.is_some() {
        "no trusted loom binary was found (LOOM_BIN or a fixed install location)"
    } else {
        "this knowledge session's LOOM_WORK_DIR names no loom state directory, so no loom binary can be trusted"
    }
}

#[test]
fn caller_gates_and_knowledge_checkout() {
    for (worktree, session_type, scratch) in inactive_session_contexts() {
        let ctx = context(
            payload(BARE),
            &[
                ("LOOM_WORKTREE_PATH", worktree),
                ("LOOM_SESSION_TYPE", session_type),
                ("LOOM_SCRATCH_DIR", scratch),
            ],
        );
        assert_eq!(
            check_with_resolver(&ctx, |_| panic!("inactive session")),
            Ok(Verdict::Allow)
        );
    }
    let ctx = context(
        payload(BARE),
        &[(
            "LOOM_WORKTREE_PATH",
            "/outer/.worktrees/container/repo/.worktrees/build-api",
        )],
    );
    assert!(matches!(fixture_check(&ctx), Ok(Verdict::Pinned(_))));
    for (work, checkout) in knowledge_work_dirs() {
        let ctx = context(
            payload(BARE),
            &[
                ("LOOM_WORKTREE_PATH", "/repo"),
                ("LOOM_SESSION_TYPE", "knowledge"),
                ("LOOM_SCRATCH_DIR", "/scratch"),
                ("LOOM_WORK_DIR", work),
            ],
        );
        let verdict = check_with_resolver(&ctx, |root| {
            assert_eq!(Some(root), checkout.map(Path::new));
            None
        });
        let expected = knowledge_block_message(checkout);
        assert_eq!(
            verdict,
            Ok(Verdict::Block(control::control_error(expected)))
        );
    }
}

#[test]
fn unsafe_binary_candidates_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("loom");
    fs::write(&local, "").unwrap();
    fs::set_permissions(&local, fs::Permissions::from_mode(0o700)).unwrap();
    let link = dir.path().join("loom-link");
    symlink(&local, &link).unwrap();
    let ctx = context(payload(BARE), &[]);
    let result = check_with_resolver(&ctx, |_| {
        control::resolve_trusted_loom(&[link, local], Some(dir.path()))
    });
    assert_eq!(
        result,
        Ok(Verdict::Block(control::control_error(
            "no trusted loom binary was found (LOOM_BIN or a fixed install location)"
        )))
    );
}
#[test]
fn inert_heredocs_allow() {
    for (name, raw) in [
        ("replace-section with a quoted delimiter", "loom knowledge replace-section notes.md Heading <<'EOF'\nloom stage complete build-api\nit's pinned\nEOF"),
        ("update with a double-quoted delimiter", "loom knowledge update mistakes <<\"EOF\"\nit's the loom stage complete step\nEOF"),
        ("cat into a file", "cat > notes.txt <<'EOF'\nloom stage complete build-api | tee done; it's fine\nEOF"),
        ("a memory note through a command substitution", "loom memory note \"$(cat <<'EOF'\ngotcha: loom stage complete build-api runs last, it's pinned\nEOF\n)\""),
        ("a commit message on stdin", "git commit -F - <<'EOF'\nfix(hooks): stop reading heredoc prose\n\nloom stage complete build-api is pinned; it's exact.\nEOF"),
        ("two heredocs after a cd", "cd doc && loom knowledge update patterns <<'EOF'\nloom stage complete build-api\nEOF\ncat > b.txt <<'END'\nit's here: loom stage complete build-api\nEND"),
        ("a heredoc passed to python3 without completion words", "python3 - <<'EOF'\nprint(\"hello\")\nEOF"),
    ] {
        assert_eq!(verdict(raw), Ok(Verdict::Allow), "{name}");
    }
}

#[test]
fn heredocs_fed_to_interpreters_are_refused() {
    for (name, raw) in [
        ("a heredoc passed to bash", "bash <<'EOF'\nloom stage complete build-api\nEOF"),
        ("a heredoc passed to sh", "sh <<'EOF'\nloom stage complete build-api\nEOF"),
        ("a heredoc passed to bash, verb built from a variable", "bash <<'EOF'\nx=stage\nloom $x complete build-api\nEOF"),
        ("xargs building the command from a heredoc", "xargs loom stage <<'EOF'\ncomplete build-api\nEOF"),
        ("a heredoc piped into bash", "cat <<'EOF' | bash\nloom stage complete build-api\nEOF"),
        ("a heredoc sourced from stdin", "source /dev/stdin <<'EOF'\nloom stage complete build-api\nEOF"),
        ("a heredoc dotted from stdin", ". /dev/stdin <<'EOF'\nloom stage complete build-api\nEOF"),
        ("eval of a heredoc", "eval \"$(cat <<'EOF'\nloom stage complete build-api\nEOF\n)\""),
        ("a read loop running each body line", "while read -r a b c d; do $a $b $c $d; done <<'EOF'\nloom stage complete build-api\nEOF"),
        ("git running a shell alias on the body", "git -c alias.x='!sh' x <<'EOF'\nloom stage complete build-api\nEOF"),
        ("a heredoc passed to perl", "perl <<'EOF'\nprint `loom stage complete build-api`;\nEOF"),
        ("a heredoc passed to python3", "python3 - <<'EOF'\nimport os\nos.system(\"loom stage complete some-stage\")\nEOF"),
        ("a heredoc passed to a versioned perl", "perl5.36 - <<'EOF'\nsystem(\"loom stage complete some-stage\");\nEOF"),
    ] {
        assert!(matches!(verdict(raw), Ok(Verdict::Block(_))), "{name}");
    }
    assert!(
        refusal("bash <<'EOF'\nx=stage\nloom $x complete build-api\nEOF")
            .message
            .ends_with("(a shell -c wrapper is not allowed)")
    );
}

fn opener_cases() -> Vec<(&'static str, &'static str)> {
    opener_main_cases()
        .into_iter()
        .chain(opener_other_cases())
        .collect()
}

fn opener_main_cases() -> [(&'static str, &'static str); 6] {
    [
        (
            "a completion after the heredoc ends",
            "cat <<'EOF'\nit's data\nEOF\nloom stage complete build-api",
        ),
        (
            "an opener inside double quotes",
            "echo \"<<'EOF' \"\nloom stage complete build-api\nEOF",
        ),
        (
            "an opener hidden by ANSI-C quoting",
            "echo $'\\' <<'EOF' '\\'\nloom stage complete build-api\nEOF",
        ),
        (
            "an opener line that ends inside a quote",
            "cat <<'EOF' \"a\nb\" ; loom stage complete build-api\nEOF",
        ),
        (
            "an opener line continued by a backslash",
            "cat <<'EOF' \\\n; loom stage complete build-api\nx\nEOF",
        ),
        (
            "a body that bash ends at EOF)",
            "x=$(cat <<'EOF'\nbody\nEOF)\nloom stage complete build-api\nEOF",
        ),
    ]
}

fn opener_other_cases() -> [(&'static str, &'static str); 6] {
    [
        (
            "a tab-stripped delimiter",
            "cat <<-'EOF'\n\tbody\n\tEOF\nloom stage complete build-api\nEOF",
        ),
        (
            "a partly quoted delimiter",
            "cat <<'E'OF\nx\nEOF\nloom stage complete build-api\nE",
        ),
        (
            "an arithmetic shift mistaken for an opener",
            ": $((1<<EOF))\nloom stage complete build-api\nEOF",
        ),
        (
            "a here-string mistaken for an opener",
            "cat <<<EOF\nloom stage complete build-api\nEOF",
        ),
        (
            "an opener inside a comment",
            "# <<'EOF'\nloom stage complete build-api\nEOF",
        ),
        (
            "a completion between quotes the -m rewrite would join",
            "cat <<'EOF'\nb\nEOF\necho \"x -m\"; loom stage complete build-api; echo \"y\"",
        ),
    ]
}

#[test]
fn shell_syntax_around_heredoc_openers_is_respected() {
    for (name, raw) in opener_cases() {
        let result = verdict(raw);
        assert!(
            matches!(result, Ok(Verdict::Block(_)) | Err(Unparsed)),
            "{name}: {result:?}"
        );
    }
    refusal(&format!("{PINNED} <<'EOF'\nx\nEOF"));
}

#[test]
fn unquoted_delimiter_reason_distinguishes_heredocs_and_here_strings() {
    assert!(refusal("cat <<EOF\n$(loom stage complete build-api)\nEOF")
        .message
        .contains("quote the delimiter: <<'EOF'"));
    assert!(!refusal("cat <<<EOF\nloom stage complete build-api\nEOF")
        .message
        .contains("quote the delimiter"));
}

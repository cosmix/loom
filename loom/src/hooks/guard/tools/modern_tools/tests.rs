use std::fs;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use serde_json::json;
use tempfile::{tempdir, TempDir};

use super::{check, Context, Unparsed, Verdict};
use crate::hooks::guard::entry;
use crate::hooks::guard::registry::{self, OnBadPayload};

struct Session {
    temp: TempDir,
}

impl Session {
    fn new() -> Self {
        let temp = tempdir().unwrap();
        let bin = temp.path().join("bin");
        fs::create_dir(&bin).unwrap();
        for name in ["rg", "fd"] {
            let path = bin.join(name);
            fs::write(&path, "").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self { temp }
    }

    fn context(&self, tool: &str, command: &str, hook_path: Option<&Path>) -> Context<'static> {
        let tmp = self.temp.path().to_str().unwrap();
        let bin = self.temp.path().join("bin");
        let mut env = vec![("TMPDIR", tmp), ("PATH", bin.to_str().unwrap())];
        if let Some(path) = hook_path {
            env.push(("LOOM_HOOK_PATH", path.to_str().unwrap()));
        }
        Context::for_test(
            &env,
            json!({"tool_name": tool, "tool_input": {"command": command}, "session_id": "test"}),
        )
    }

    fn check(&self, command: &str) -> Result<Verdict, Unparsed> {
        check(&self.context("Bash", command, None))
    }
}

fn assert_allow(commands: &[&str]) {
    for command in commands {
        assert_eq!(
            Session::new().check(command),
            Ok(Verdict::Allow),
            "{command}"
        );
    }
}

fn assert_warn(commands: &[&str], needle: &str) {
    for command in commands {
        let verdict = Session::new().check(command);
        assert!(
            matches!(&verdict, Ok(Verdict::Warn(text)) if text.contains(needle)),
            "{command}: expected warning containing {needle:?}, got {verdict:?}"
        );
    }
}

#[test]
fn registry_exposes_advisory_guard() {
    let guard = registry::find("prefer-modern-tools").unwrap();
    assert_eq!(guard.on_bad_payload, OnBadPayload::Allow);
    assert!(guard.requires_env.is_empty());

    let temp = tempdir().unwrap();
    let env = |key: &str| (key == "TMPDIR").then(|| temp.path().display().to_string());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let payload = br#"{"tool_name":"Bash","tool_input":{"command":"cat notes.txt"}}"#;
    let code = entry::run(
        "prefer-modern-tools",
        Cursor::new(payload),
        &env,
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0);
    assert!(err.is_empty());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&out).unwrap(),
        json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "additionalContext": "LOOM_HOOK_WARN: CLAUDE.md rule 8 prefers the Read tool over 'cat' for reading a single file. Use the Read tool instead."
        }})
    );

    out.clear();
    let code = entry::run(
        "prefer-modern-tools",
        Cursor::new(b"invalid JSON"),
        &env,
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0);
    assert!(out.is_empty());
    assert!(err.is_empty());
}

#[test]
fn only_nonempty_bash_commands_are_checked() {
    let session = Session::new();
    let non_bash = session.context("Read", "grep foo", None);
    assert_eq!(check(&non_bash), Ok(Verdict::Allow));
    assert_eq!(session.check(""), Ok(Verdict::Allow));
    assert_eq!(session.check("  \t\n"), Ok(Verdict::Allow));
}

#[test]
fn skips_raw_knowledge_and_memory_commands_before_parsing() {
    assert_allow(&[
        "loom knowledge update topic 'grep foo; find .'",
        "true && loom\t memory note 'find .",
        "grep foo; loom knowledge check",
        r#"echo "see loom memory note"; grep foo"#,
    ]);
    assert_warn(&["bloom knowledge query; grep foo"], "STOP");
}

#[test]
fn unterminated_quote_returns_unparsed() {
    assert_eq!(Session::new().check(r#"grep -rn "pat src/"#), Err(Unparsed));
}

#[test]
fn grep_warns_for_real_invocations() {
    assert_warn(
        &[
            "grep -r pattern .",
            r#"grep -rn "pat" src/"#,
            "xargs grep foo",
            "/usr/bin/grep -n x",
            "grep foo file.txt",
        ],
        "STOP — do NOT run this 'grep' command",
    );
}

#[test]
fn grep_pipeline_exemption_uses_the_first_invocations_operands() {
    assert_allow(&[
        "cargo test 2>&1 | grep FAIL",
        "ps aux | grep foo",
        "grep x; a | grep y",
        "echo x | /usr/bin/grep pattern",
        "echo x | /bin/grep pattern",
        "echo $(date) | grep pattern",
    ]);
    assert_warn(
        &[
            "echo x | grep pattern file.txt",
            "grep -rn pattern src/",
            "false || grep pattern",
            "echo x |& grep pattern",
            "echo x | xargs grep pattern",
            "echo x | /opt/bin/grep pattern",
            "grep x file.txt; a | grep y",
        ],
        "STOP — do NOT run this 'grep' command",
    );
}

#[test]
fn find_warns_and_replacements_allow() {
    assert_warn(
        &[r#"find . -name "*.txt""#],
        "STOP — do NOT run this 'find' command",
    );
    assert_allow(&["rg pattern .", r#"rg -n "pat" src/"#, "fd -e txt"]);
}

#[test]
fn quoted_payloads_allow() {
    assert_allow(&[
        "fwd task 'Use rg to find the spec, then grep -n is banned' --write",
        "~/.claude/hooks/loom/codex-forward.sh task 'Fix the bug.\nDo NOT run grep at all (no grep, no find).\nconst spec = INDICATOR_PROPERTIES.find((candidate) => candidate.key === key);\n' --model gpt-6.1-terra --effort xhigh --write",
        r#"echo "grep -n foo bar""#,
        r#"echo "use grep""#,
        r#"echo "grep foo""#,
    ]);
    assert_warn(&[r#"echo "a | grep foo"; grep bar"#], "STOP");
}

#[test]
fn missing_replacements_on_hook_path_warn_even_when_on_path() {
    let session = Session::new();
    let empty_path = session.temp.path().join("empty");
    fs::create_dir(&empty_path).unwrap();
    for (command, missing) in [
        ("grep -rn foo src/", "ripgrep is not installed"),
        ("find . -name '*.rs'", "fd is not installed"),
    ] {
        let ctx = session.context("Bash", command, Some(&empty_path));
        let verdict = check(&ctx);
        assert!(
            matches!(&verdict, Ok(Verdict::Warn(text)) if text.contains(missing) && !text.contains("STOP")),
            "{command}: {verdict:?}"
        );
        assert_eq!(session.check(command), Ok(Verdict::Allow));
    }
}

#[test]
fn cat_requires_one_operand_and_no_redirects_in_its_segment() {
    assert_warn(
        &[
            "cat notes.txt",
            "cat notes.txt && make > out.log",
            r#"cat "a>b.txt""#,
        ],
        "prefers the Read tool over 'cat'",
    );
    assert_allow(&[
        "cat a.txt b.txt",
        "cat notes.txt > copy.txt",
        "cat notes.txt<in.txt",
        "cat notes.txt 2>&1",
        "cat a.txt b.txt; cat notes.txt",
    ]);
}

#[test]
fn sed_checks_every_invocation_for_in_place_edits() {
    assert_warn(
        &[
            "sed -i 's/a/b/' file.txt",
            "sed --in-place 's/a/b/' file.txt",
            "sed -i.bak 's/a/b/' file.txt",
            "sed --in-place=.bak 's/a/b/' file.txt",
            "sed -n p f; sed -i s/a/b/ f",
        ],
        "prefers the Edit tool over 'sed -i'",
    );
    assert_allow(&["sed 's/a/b/' file.txt"]);
}

#[test]
fn ls_requires_a_path() {
    assert_warn(&["ls src/"], "prefers 'fd' over 'ls'");
    assert_allow(&["ls -la", "ls -la; ls src/"]);
}

#[test]
fn head_and_tail_require_file_operands() {
    assert_warn(
        &["head -n 20 output.log"],
        "prefers the Read tool over 'head'",
    );
    assert_warn(
        &["tail -f service.log"],
        "prefers the Read tool over 'tail'",
    );
    assert_allow(&[
        "cargo test | tail -50",
        "cargo build 2>&1 | head -30",
        "echo x | tail -n 20 --bytes 30",
        "echo x | head -c 10 --lines 2",
        "head -n 5; head output.log",
        "tail -n 5; tail output.log",
    ]);
}

#[test]
fn warns_once_per_family_in_one_session() {
    let session = Session::new();
    for (first, second) in [
        ("grep -rn pattern src/", "grep -rn other src/"),
        (r#"find . -name "*.txt""#, r#"find . -name "*.rs""#),
        ("cat file.txt", "cat file.txt"),
    ] {
        let verdict = session.check(first);
        assert!(
            matches!(verdict, Ok(Verdict::Warn(_))),
            "{first}: {verdict:?}"
        );
        assert_eq!(session.check(second), Ok(Verdict::Allow));
    }
}

#[test]
fn family_priority_wins_even_when_the_first_match_is_already_warned() {
    let session = Session::new();
    let command = "tail a; head a; ls a; sed -i p a; cat a; find a; grep x a";
    let verdict = session.check(command);
    assert!(matches!(verdict, Ok(Verdict::Warn(text)) if text.contains("bans 'grep'")));
    assert_eq!(session.check(command), Ok(Verdict::Allow));
    let verdict = session.check("find a");
    assert!(matches!(verdict, Ok(Verdict::Warn(text)) if text.contains("bans 'find'")));
}

use super::*;
use crate::parser::shell_lex::parse;

#[test]
fn shared_keys_use_bash_percent_q_escaping() {
    assert_eq!(bash_quote(""), "''");
    assert_eq!(bash_quote("a b#c:~d"), r"a\ b#c:\~d");
    assert_eq!(bash_quote("a\t\u{85}"), r"$'a\t\302\205'");
}

#[test]
fn status_commands_count_only_on_their_own() {
    for raw in [
        "git status",
        "git log -10 --oneline",
        "cat .loom/work/signal",
        "cat /checkout/.loom/work",
        "ls",
        "wc",
        "test -e file",
        "[ -e file ]",
        "stat file",
        "sleep 1",
        "date",
        "pwd",
        "timeout 5 git status",
        "git status\n",
    ] {
        assert!(countable(&parse(raw).unwrap(), raw), "{raw}");
    }
    for raw in [
        "git log HEAD",
        "git log -- src/main.rs",
        "cat output",
        "git status; pwd",
        "git status;",
        "pwd || date",
        "pwd && date",
        "pwd &",
        "pwd | wc",
        "pwd >output",
        "pwd 2>output",
        "pwd\ndate",
        "(pwd)",
        "pwd \"$(date)\"",
        "cargo test",
        "pytest",
        "tsc",
        "eslint",
        "go test",
        "npm test",
        "bun test",
        "pnpm test",
        "yarn test",
        "make test",
        "echo \"git status\"",
    ] {
        assert!(!countable(&parse(raw).unwrap(), raw), "{raw}");
    }
}

#[test]
fn watch_counts_agy_workers_like_codex_workers() {
    for worker in ["agy:u1", "codex:u1"] {
        let raw = format!("loom subagents watch --worker {worker}");
        let (op, key) = subagents_poll(&parse(&raw).unwrap(), &raw).unwrap();
        assert!(op == Subagents::Watch);
        assert_eq!(key, raw);
    }
}

#[test]
fn list_display_pipe_and_flags_preserve_the_observation_key() {
    for raw in [
        "loom subagents list --json --session 'my session' --dir=/data --debounce 2",
        "loom subagents list --json --session 'my session' --dir=/data --debounce 2 | head -n 3",
        "loom subagents list --json --session 'my session' --dir=/data --debounce 2 | tail -n 3",
        "loom subagents list --json --session 'my session' --dir=/data --debounce 2 | rg 'a;b'",
    ] {
        let (op, key) = subagents_poll(&parse(raw).unwrap(), raw).unwrap();
        assert!(op == Subagents::List);
        assert_eq!(
            key,
            r"loom subagents list --json --session my\ session --dir=/data --debounce 2"
        );
    }
    for raw in [
        "loom subagents list | head -3",
        "loom subagents list | rg -n running",
        "loom subagents list | env rg running",
        "loom subagents list |& rg running",
        "loom subagents list | rg running | tail -n 1",
        "loom subagents list |",
        "loom subagents list --unknown",
        "loom subagents list --session",
        "loom subagents harvest --json",
        "loom subagents watch --worker=claude:",
        "loom subagents watch --worker=other:x",
    ] {
        assert!(subagents_poll(&parse(raw).unwrap(), raw).is_none(), "{raw}");
    }
}

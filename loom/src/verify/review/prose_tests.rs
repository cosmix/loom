use super::*;

#[test]
fn only_unprotected_markdown_is_prose() {
    assert!(is_prose("doc/x.md"));
    for path in [
        "skills/y/SKILL.md",
        "agents/z.md",
        "CLAUDE.md.template",
        "AGENTS.md",
        "loom/tests/fixtures/a.md",
        "commands/a.md",
        "loom-hooks/a.md",
        ".claude/a.md",
        ".codex/a.md",
        "loom/src/planning/guidance/text/summary_codex.md",
    ] {
        assert!(!is_prose(path), "{path}");
    }
    assert!(!is_prose("a.rs"));
}

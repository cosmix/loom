//! Both capsule deny layers protect the installed instruction files.

use super::*;

fn denies() -> SessionDenies {
    session_denies(&DenyInputs {
        repo_root: Path::new("/repo"),
        state_root: Path::new("/repo/.loom/work"),
        worktree: None,
        executable_dirs: &[],
        writable_roots: &[],
    })
    .unwrap()
}

fn assert_denied(denies: &SessionDenies, path: &str, rule: &str) {
    assert!(denies.deny_write.contains(&path.to_string()), "{path}");
    assert!(denies.edit.contains(&rule.to_string()), "{rule}");
}

#[test]
fn the_instruction_files_of_the_claude_and_codex_roots_are_denied() {
    let denies = denies();
    assert_denied(&denies, "~/.claude/CLAUDE.md", "Edit(~/.claude/CLAUDE.md)");
    assert_denied(&denies, "~/.codex/AGENTS.md", "Edit(~/.codex/AGENTS.md)");
    assert_denied(&denies, "~/.codex/prompts", "Edit(~/.codex/prompts/**)");
    assert_denied(
        &denies,
        "~/.codex/loom-skill-catalog",
        "Edit(~/.codex/loom-skill-catalog/**)",
    );
    for name in crate::assets::install::codex_skill_dir_names() {
        let path = format!("~/.codex/skills/{name}");
        assert_denied(&denies, &path, &format!("Edit({path}/**)"));
    }
}

#[test]
fn agy_rules_and_skills_are_denied_and_its_runtime_state_is_not() {
    let denies = denies();
    for file in ["GEMINI.md", "AGENTS.md", "antigravity-cli/settings.json"] {
        let path = format!("~/.gemini/{file}");
        assert_denied(&denies, &path, &format!("Edit({path})"));
    }
    for dir in ["config", "antigravity-cli/skills", "loom-skill-catalog"] {
        let path = format!("~/.gemini/{dir}");
        assert_denied(&denies, &path, &format!("Edit({path}/**)"));
    }
    for state in ["", "/antigravity-cli", "/antigravity-cli/log"] {
        let path = format!("~/.gemini{state}");
        assert!(!denies.deny_write.contains(&path), "{path}");
    }
}

#[test]
fn a_rule_reaching_an_agy_surface_is_never_propagated() {
    let home = Path::new("/home/user");
    let surfaces = ControlSurfaces::new(Path::new("/repo/.loom/work"), None, &[], Some(home));
    for rule in [
        "Edit(~/.gemini/GEMINI.md)",
        "Write(~/.gemini/config/skills/planted/SKILL.md)",
        "Edit(~/.gemini/config/hooks.json)",
        "Edit(~/.gemini/config/mcp_config.json)",
        "Edit(~/.gemini/antigravity-cli/settings.json)",
        "Edit(~/.gemini/**)",
    ] {
        assert!(surfaces.names(rule), "{rule}");
    }
    assert!(!surfaces.names("Edit(~/.gemini/antigravity-cli/log/x)"));
}

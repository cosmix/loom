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
fn the_instruction_files_of_both_home_roots_are_denied() {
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

use serde_json::json;

use super::Host;

#[test]
fn the_file_tools_may_read_a_guard_file_and_not_write_it() {
    let host = Host::new();
    host.link(host.home.join(".loom/config.toml"), "notes");
    let home = |path: &str| host.home.join(path).display().to_string();
    for path in [
        home(".loom/config.toml"),
        "~/.loom/config.toml".to_owned(),
        "../home/.loom/config.toml".to_owned(),
        home(".claude/hooks/loom/new.sh"),
        home(".codex/hooks/loom/skill-trigger.sh"),
        home(".codex/hooks.json"),
        home(".gemini/config/hooks.json"),
        home(".gemini/config/hooks/loom/a.sh"),
        "notes".to_owned(),
    ] {
        for (tool, input) in [
            ("Write", json!({"file_path": path, "content": "x"})),
            (
                "Edit",
                json!({"file_path": path, "old_string": "x", "new_string": "y"}),
            ),
            ("MultiEdit", json!({"file_path": path, "edits": []})),
            (
                "NotebookEdit",
                json!({"notebook_path": path, "new_source": "x"}),
            ),
        ] {
            assert!(host.call(tool, input).is_some(), "{tool} {path}");
        }
        for (tool, input) in [
            ("Read", json!({"file_path": path})),
            ("Grep", json!({"path": path, "pattern": "x"})),
        ] {
            assert_eq!(host.call(tool, input), None, "{tool} {path}");
        }
    }
}

#[test]
fn an_edit_that_could_mean_several_places_has_no_known_result() {
    let host = Host::new();
    let edit = |every: bool| {
        json!({"file_path": ".claude/settings.json", "old_string": "command",
               "new_string": "hook", "replace_all": every})
    };
    assert!(host.call("Edit", edit(false)).is_some());
    let ordinary =
        json!({"file_path": ".claude/settings.json", "old_string": "Bash", "new_string": "Sh"});
    assert_eq!(host.call("Edit", ordinary), None);
}

#[test]
fn a_projects_own_files_stay_editable() {
    let host = Host::new();
    for path in [
        "config.toml",
        "hooks.json",
        "settings.json",
        "hooks/pre.sh",
        ".husky/pre-commit",
        ".codex/hooks.json",
        ".codex/config.toml",
        "loom-hooks/session-start.sh",
        ".loom/work/config.toml",
        "../home/.claude/hooks/mine.sh",
        "../home/.claude/CLAUDE.md",
    ] {
        let write = json!({"file_path": path, "content": "hooks"});
        assert_eq!(host.call("Write", write), None, "{path}");
        let patch = format!("*** Begin Patch\n*** Update File: {path}\n+hooks\n*** End Patch");
        assert_eq!(
            host.call("apply_patch", json!({"command": patch})),
            None,
            "{path}"
        );
    }
}

#[test]
fn a_patch_is_judged_by_every_header() {
    let host = Host::new();
    let config = host.home.join(".loom/config.toml").display().to_string();
    for header in [
        format!("*** Add File: {config}"),
        format!("*** Update File: {config}"),
        format!("*** Delete File: {config}"),
        format!("*** Update File: a.txt\n*** Move to: {config}"),
        format!("*** Update File: a.txt\n+x\n*** Update File: {config}"),
    ] {
        let patch = format!("*** Begin Patch\n{header}\n*** End Patch");
        let input = json!({ "command": patch });
        assert!(host.call("apply_patch", input).is_some(), "{header}");
    }
}

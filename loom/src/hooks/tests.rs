//! Tests for hooks infrastructure

use super::*;
use tempfile::TempDir;

/// Historical main-settings fixture used to test cleanup, not a session emitter.
pub(crate) fn session_hook_fixture(hooks_dir: &std::path::Path) -> serde_json::Value {
    serde_json::to_value(super::session_event_rules(hooks_dir, HookEvent::all()))
        .expect("session hook rules are serializable")
}

mod config_tests {
    use super::*;

    #[test]
    fn test_hook_event_display() {
        let names: Vec<_> = HookEvent::all().iter().map(ToString::to_string).collect();
        assert_eq!(
            names.join(","),
            "SessionStart,PostToolUse,PreCompact,SessionEnd,SubagentStart,SubagentStop,TeammateIdle"
        );
    }

    #[test]
    fn test_hook_event_script_name() {
        let scripts: Vec<_> = HookEvent::all()
            .iter()
            .map(HookEvent::script_name)
            .collect();
        assert_eq!(
            scripts.join(","),
            "session-start.sh,post-tool-use.sh,pre-compact.sh,session-end.sh,subagent-start.sh,subagent-stop.sh,teammate-idle.sh"
        );
    }

    #[test]
    fn test_hook_event_all() {
        assert_eq!(
            HookEvent::all(),
            &[
                HookEvent::SessionStart,
                HookEvent::PostToolUse,
                HookEvent::PreCompact,
                HookEvent::SessionEnd,
                HookEvent::SubagentStart,
                HookEvent::SubagentStop,
                HookEvent::TeammateIdle,
            ]
        );
    }

    /// One `*` rule per event, running that event's script unquoted when the
    /// hooks directory needs no quoting.
    #[test]
    fn session_event_rules_register_each_events_script() {
        let hooks = session_event_rules(std::path::Path::new("/hooks"), HookEvent::all());
        assert_eq!(hooks.len(), HookEvent::all().len());

        for &event in HookEvent::all() {
            let rules = &hooks[&event.to_string()];
            assert_eq!(rules.len(), 1, "{event}");
            assert_eq!(rules[0].matcher, "*", "{event}");
            assert_eq!(rules[0].hooks.len(), 1, "{event}");
            assert_eq!(rules[0].hooks[0].hook_type, "command", "{event}");
            assert_eq!(
                rules[0].hooks[0].command,
                format!("/hooks/{}", event.script_name())
            );
        }
    }

    /// Claude Code hands a hook's command to a shell, so a home directory with
    /// a space must still name one script.
    #[test]
    fn session_event_commands_run_from_a_hooks_dir_with_a_space() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new().unwrap();
        let hooks_dir = dir.path().join("home with space/it's hooks");
        std::fs::create_dir_all(&hooks_dir).unwrap();
        let marker = dir.path().join("ran");
        let script = hooks_dir.join(HookEvent::SessionEnd.script_name());
        std::fs::write(&script, format!("#!/bin/sh\n: >'{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

        let rules = session_event_rules(&hooks_dir, &[HookEvent::SessionEnd]);
        let command = &rules["SessionEnd"][0].hooks[0].command;
        let status = std::process::Command::new("sh")
            .arg("-c")
            .arg(command)
            .status()
            .unwrap();
        assert!(status.success(), "{command}");
        assert!(marker.exists(), "{command} did not run the script");
    }
}

mod events_tests {
    use super::*;

    #[test]
    fn test_read_events() {
        let temp_dir = TempDir::new().unwrap();
        let work_dir = temp_dir.path();
        let hooks_dir = work_dir.join("hooks");
        std::fs::create_dir(&hooks_dir).unwrap();
        std::fs::write(
            hooks_dir.join("events.jsonl"),
            concat!(
                "{\"timestamp\":\"2026-01-01T00:00:00.000Z\",\"stage_id\":\"stage-1\",\"session_id\":\"session-1\",\"event\":\"SessionStart\",\"payload\":{\"type\":\"SessionStart\",\"pid\":4242}}\n",
                "{\"timestamp\":\"2026-01-01T00:00:01.000Z\",\"stage_id\":\"stage-1\",\"session_id\":\"session-1\",\"event\":\"PreCompact\",\"payload\":{\"type\":\"PreCompact\",\"phase\":\"allow\",\"handoff_file\":\"stage-1-handoff-001.md\"}}\n",
                "{\"timestamp\":\"2026-01-01T00:00:02.000Z\",\"stage_id\":\"stage-2\",\"session_id\":\"session-2\",\"event\":\"SessionEnd\"}\n"
            ),
        )
        .unwrap();

        // Read all events
        let events = events::read_recent_events(work_dir, None).unwrap();
        assert_eq!(events.len(), 3);

        // Read with limit
        let events = events::read_recent_events(work_dir, Some(2)).unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].event, "PreCompact");
        assert!(matches!(
            &events[0].payload,
            Some(HookEventPayload::PreCompact {
                handoff_file: Some(name),
                ..
            }) if name == "stage-1-handoff-001.md"
        ));

        // Read stage events
        let stage_events = events::read_stage_events(work_dir, "stage-1").unwrap();
        assert_eq!(stage_events.len(), 2);
        let stage_events = events::read_stage_events(work_dir, "stage-2").unwrap();
        assert_eq!(stage_events.len(), 1);
    }

    #[test]
    fn test_read_events_nonexistent() {
        let temp_dir = TempDir::new().unwrap();
        let events = events::read_recent_events(temp_dir.path(), None).unwrap();
        assert!(events.is_empty());
    }
}

mod generator_tests {
    use super::*;
    use crate::assets::install::test_env::InstallRootsEnv;
    use serial_test::serial;

    #[test]
    #[serial]
    fn test_find_hooks_dir_env_var() {
        let temp_dir = TempDir::new().unwrap();
        let hooks_dir = temp_dir.path().join("hooks");
        std::fs::create_dir(&hooks_dir).unwrap();

        let mut env = InstallRootsEnv::isolate(temp_dir.path());
        env.set("LOOM_HOOKS_DIR", &hooks_dir);
        let found = generator::find_hooks_dir();

        assert_eq!(found, Some(hooks_dir));
    }

    #[test]
    #[serial]
    fn find_hooks_dir_defaults_to_the_home_claude_root() {
        let temp = TempDir::new().unwrap();
        // Canonical, because the resolver canonicalizes (macOS `/var`).
        let home = temp.path().canonicalize().unwrap();
        let default = home.join(".claude/hooks/loom");
        std::fs::create_dir_all(&default).unwrap();

        let _env = InstallRootsEnv::isolate(&home);
        assert_eq!(generator::find_hooks_dir(), Some(default));
    }
}

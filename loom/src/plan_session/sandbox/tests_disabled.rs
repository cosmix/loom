//! `plan.sandbox = false`: layer 1 alone is dropped; the permission rules and the guard hook
//! stay, and the self-check accepts only the sandbox state that was configured.

use std::fs;

use serde_json::{json, Value};

use super::tests_kinds::Fixture;
use super::tests_kinds_fixture::kinds;
use super::{assert::assert_planning_settings_for, build_settings, write_session_sandbox};
use crate::plan_session::kind::SessionKind;
use crate::planning::paths::LockedSet;

fn build(f: &Fixture, kind: &SessionKind, sandbox: bool) -> Value {
    let locked = LockedSet::scan(&f.root).unwrap();
    build_settings(&f.inputs(kind, sandbox), &locked, &[]).unwrap()
}

fn assert_for(settings: &Value, kind: &SessionKind, sandbox: bool) -> anyhow::Result<()> {
    assert_planning_settings_for(settings, kind, sandbox)
}

#[test]
fn a_disabled_sandbox_emits_the_enabled_flag_alone() {
    let f = Fixture::new();
    for kind in kinds() {
        let settings = build(&f, &kind, false);
        assert_eq!(settings["sandbox"], json!({ "enabled": false }), "{kind:?}");
    }
}

#[test]
fn a_disabled_sandbox_keeps_every_other_layer_unchanged() {
    let f = Fixture::new();
    for kind in kinds() {
        let on = build(&f, &kind, true);
        let mut off = build(&f, &kind, false);
        assert_eq!(off["permissions"], on["permissions"], "{kind:?}");
        assert_eq!(off["hooks"], on["hooks"], "{kind:?}");
        assert!(off["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .contains(" plan hook PreToolUse "));
        assert_eq!(
            off["permissions"]["disableBypassPermissionsMode"],
            "disable"
        );
        // Everything outside the sandbox object is identical.
        off["sandbox"] = on["sandbox"].clone();
        assert_eq!(off, on, "{kind:?}");
    }
}

#[test]
fn the_check_accepts_only_the_configured_sandbox_state() {
    let f = Fixture::new();
    for kind in kinds() {
        let on = build(&f, &kind, true);
        let off = build(&f, &kind, false);
        assert_for(&on, &kind, true).unwrap();
        assert_for(&off, &kind, false).unwrap();
        let enabled_when_off = assert_for(&on, &kind, false).unwrap_err().to_string();
        assert!(
            enabled_when_off.contains("/sandbox/enabled"),
            "{enabled_when_off}"
        );
        let disabled_when_on = assert_for(&off, &kind, true).unwrap_err().to_string();
        assert!(
            disabled_when_on.contains("/sandbox/enabled"),
            "{disabled_when_on}"
        );
    }
}

#[test]
fn a_disabled_sandbox_still_requires_the_permission_and_guard_checks() {
    let f = Fixture::new();
    let kind = SessionKind::Authoring;
    let good = build(&f, &kind, false);

    let mut bypass = good.clone();
    bypass["permissions"]["disableBypassPermissionsMode"] = json!("enable");
    let error = assert_for(&bypass, &kind, false).unwrap_err().to_string();
    assert!(error.contains("disableBypassPermissionsMode"), "{error}");

    let mut no_deny = good.clone();
    let deny = no_deny["permissions"]["deny"].as_array_mut().unwrap();
    deny.retain(|entry| entry != "AskUserQuestion");
    let error = assert_for(&no_deny, &kind, false).unwrap_err().to_string();
    assert!(error.contains("AskUserQuestion"), "{error}");

    let mut no_guard = good.clone();
    no_guard["hooks"] = json!({});
    let error = assert_for(&no_guard, &kind, false).unwrap_err().to_string();
    assert!(error.contains("planning guard hook"), "{error}");

    let mut wrong_mode = good;
    wrong_mode["permissions"]["defaultMode"] = json!("acceptEdits");
    assert!(assert_for(&wrong_mode, &kind, false).is_err());
}

#[test]
fn the_writer_with_the_sandbox_off_writes_both_files_and_the_runtime_grants() {
    let f = Fixture::new();
    let kind = SessionKind::Authoring;
    fs::remove_dir_all(&f.runtime.drafts).unwrap();

    let files = write_session_sandbox(&f.inputs(&kind, false), &[]).unwrap();

    let settings: Value = serde_json::from_slice(&fs::read(files.settings).unwrap()).unwrap();
    assert_eq!(settings["sandbox"], json!({ "enabled": false }));
    assert!(files.guard.is_file());
    assert!(f.runtime.drafts.is_dir());
    assert!(f.runtime.claims.is_dir());
    assert!(f.runtime.summaries_lock.is_file());
}

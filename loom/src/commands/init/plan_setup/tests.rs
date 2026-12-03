//! Tests for plan path validation and sandbox preflight.

use super::{refuse_unconfined_sandbox, require_utf8_plan_path};
use crate::models::stage::Stage;
use crate::plan::schema::{SandboxConfig, StageSandboxConfig};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

#[test]
fn rejects_non_utf8_plan_path_before_persistence() {
    let path = PathBuf::from(OsString::from_vec(b"doc/plans/PLAN-\xFF.md".to_vec()));
    let error = require_utf8_plan_path(&path).unwrap_err().to_string();
    assert!(error.contains("not valid UTF-8"));
}

fn stage(id: &str) -> Stage {
    Stage {
        id: id.to_string(),
        ..Stage::default()
    }
}

#[test]
fn accepts_a_plan_with_no_unsafe_sandbox_settings() {
    let plan_sandbox = SandboxConfig::default();
    assert!(refuse_unconfined_sandbox(&plan_sandbox, &[stage("stage-1")]).is_ok());
}

#[test]
fn refuses_a_plan_level_disabled_sandbox_without_asking_for_acknowledgement() {
    let plan_sandbox = SandboxConfig {
        enabled: false,
        ..SandboxConfig::default()
    };
    let error = refuse_unconfined_sandbox(&plan_sandbox, &[stage("stage-1")]).unwrap_err();
    let error = format!("{error:#}");
    assert!(error.contains("sandbox.enabled=false is not permitted"));
    assert!(!error.contains("--allow-unsafe-plan"));
}

#[test]
fn refuses_a_stage_level_unsandboxed_escape_without_asking_for_acknowledgement() {
    let mut stage_with_escape = stage("stage-1");
    stage_with_escape.sandbox = StageSandboxConfig {
        allow_unsandboxed_escape: Some(true),
        ..StageSandboxConfig::default()
    };
    let plan_sandbox = SandboxConfig::default();
    let error = refuse_unconfined_sandbox(&plan_sandbox, &[stage_with_escape]).unwrap_err();
    let error = format!("{error:#}");
    assert!(error.contains("allow_unsandboxed_escape=true is not permitted"));
    assert!(error.contains("stage-1"));
    assert!(!error.contains("--allow-unsafe-plan"));
}

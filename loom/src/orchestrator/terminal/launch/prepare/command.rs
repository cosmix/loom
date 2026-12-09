//! The `claude` command line and the session capsule for one launch.

use anyhow::Result;
use shell_escape::escape;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

use super::super::SessionCapsule;
use super::host::LaunchHost;
use crate::models::session::{Session, SessionType};
use crate::models::stage::Stage;
use crate::sandbox::MergedSandboxConfig;

/// The `claude` invocation for this launch; `build_claude_command`
/// shell-escapes the path, model, effort, mode and remote-control name (S-3).
/// The claude path is absolute, since macOS terminals do not inherit PATH.
/// Returns the command and its selected model and effort.
pub(super) fn claude_command(
    host: &LaunchHost,
    work_dir: &Path,
    session: &Session,
    stage: &Stage,
    signal_path: &Path,
    sandbox: &MergedSandboxConfig,
    capsule: &SessionCapsule,
) -> (String, String, String) {
    let kind = session.session_type;
    let (model, effort) = super::model_and_effort(kind, stage, session, work_dir);
    let prompt = super::initial_prompt(kind, stage, signal_path);
    let escaped_prompt = escape(Cow::Borrowed(&prompt));
    let rc_name = super::remote_control_session_name(kind, stage);
    let remote_control = crate::remote_control::resolve_invocation(work_dir, &rc_name);
    let command = super::super::build_claude_command(
        &host.claude_path.display().to_string(),
        &model,
        &effort,
        sandbox.permission_mode.as_settings_value(),
        capsule,
        &remote_control,
        &escaped_prompt,
    );
    (command, model, effort)
}

pub(super) struct CapsuleLaunch<'a> {
    pub(super) work_dir: &'a Path,
    pub(super) kind: SessionType,
    pub(super) stage: &'a Stage,
    pub(super) session_id: &'a str,
    pub(super) sandbox: &'a MergedSandboxConfig,
    pub(super) cwd: &'a Path,
    pub(super) scratch_dir: &'a Path,
}

/// The session's scratch dir and its capsule, with the capsule settings file
/// written and isolation confirmed.
pub(super) fn session_capsule_for(
    host: &LaunchHost,
    work_dir: &Path,
    kind: SessionType,
    stage: &Stage,
    session_id: &str,
    sandbox: &MergedSandboxConfig,
    cwd: &Path,
) -> Result<(PathBuf, SessionCapsule)> {
    let scratch_dir = host.prepare_scratch(session_id)?;
    let settings_file = host.write_capsule(&CapsuleLaunch {
        work_dir,
        kind,
        stage,
        session_id,
        sandbox,
        cwd,
        scratch_dir: &scratch_dir,
    })?;
    let prefix_file = super::resolve_prompt_cache_split_prefix_file(work_dir, stage);
    let capsule = super::super::session_capsule(
        host.capsule_support,
        Some(settings_file.clone()),
        prefix_file,
    );
    capsule.require_isolation(&settings_file)?;
    Ok((scratch_dir, capsule))
}

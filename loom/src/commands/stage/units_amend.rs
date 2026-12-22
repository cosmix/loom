//! `loom stage units amend`: relay one unit's amended claims to the daemon.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::relay::emit::{mode, EnvSnapshot, RelayMode, RelaySink, StdSink};
use crate::relay::{RequestKind, WorkerControlPayload};

pub fn units_amend(
    stage_id: String,
    unit_id: String,
    owns: Vec<String>,
    creates: Vec<String>,
    changes: Vec<String>,
) -> Result<()> {
    let relay_mode = mode(&EnvSnapshot::from_process_env());
    let cwd = std::env::current_dir().context("Failed to get current directory")?;
    let payload = WorkerControlPayload::AmendUnit {
        stage_id,
        unit_id,
        owns,
        creates,
        changes,
    };
    relay_amend(payload, relay_mode, &cwd, &mut StdSink::default())
}

fn relay_amend(
    payload: WorkerControlPayload,
    relay_mode: RelayMode,
    cwd: &Path,
    sink: &mut dyn RelaySink,
) -> Result<()> {
    let WorkerControlPayload::AmendUnit {
        stage_id,
        owns,
        creates,
        changes,
        ..
    } = &payload
    else {
        bail!("not an amend payload");
    };
    if owns.is_empty() && creates.is_empty() && changes.is_empty() {
        bail!("amend names no claim: pass --owns, --creates or --changes");
    }
    let context = match relay_mode {
        RelayMode::Relay(context) => context,
        RelayMode::NoScratch => bail!(
            "This session cannot relay an amend (no LOOM_SCRATCH_DIR). Run loom stage units amend from a shell that keeps the session's environment. Nothing was amended."
        ),
        RelayMode::Operator => bail!(
            "loom stage units amend runs only inside a stage session; the daemon amends the claims of the running stage. Nothing was amended."
        ),
    };
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    context.check(RequestKind::WorkerControl, Some(stage_id), cwd, uid)?;
    let line = context.emit(
        RequestKind::WorkerControl,
        serde_json::to_value(&payload)?,
        "stage units amend",
        false,
        sink,
    )?;
    writeln!(
        sink.stderr(),
        "Wait for it in your NEXT Bash call: loom request status {} --wait 90",
        line.id
    )
    .context("failed to write the amend confirmation")?;
    sink.stderr()
        .flush()
        .context("failed to flush the amend confirmation")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amend_with_no_claim_is_refused() {
        let payload = WorkerControlPayload::AmendUnit {
            stage_id: "s".into(),
            unit_id: "u".into(),
            owns: vec![],
            creates: vec![],
            changes: vec![],
        };
        let error = relay_amend(
            payload,
            RelayMode::NoScratch,
            &std::env::temp_dir(),
            &mut StdSink::default(),
        )
        .unwrap_err();
        assert!(error.to_string().contains("names no claim"), "{error}");
    }

    #[test]
    fn an_operator_shell_is_refused() {
        let payload = WorkerControlPayload::AmendUnit {
            stage_id: "s".into(),
            unit_id: "u".into(),
            owns: vec!["src/a.py".into()],
            creates: vec![],
            changes: vec![],
        };
        let error = relay_amend(
            payload,
            RelayMode::Operator,
            &std::env::temp_dir(),
            &mut StdSink::default(),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("runs only inside a stage session"),
            "{error}"
        );
    }
}

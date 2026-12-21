# native-lane: the skeleton surface

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first. This file lists what the skeleton stages (`queue-skeleton` and `native-skeleton`) merge for stage `native-lane`: the declarations the stage `dispatch` calls (`admit_unit`, `read_worktree_brief`) and the one native-lane calls (`request_unit`), with the types they share. Every stub body is `todo!("replaced by stage <id>")` with each unread parameter written with a leading underscore. Items marked "real" get their bodies in the skeleton. Statements about existing code were read at 3d7d3271f; the skeleton worker reads each file again at its base and anchors by symbol name.

## `loom/src/native_worker/admission.rs`: two module lines and three re-exports

Beside the existing `#[path = "admission_control.rs"] mod control;`:

```rust
#[path = "admission_unit.rs"]
mod unit;

pub use brief::read_worktree_brief;
pub use unit::{admit_unit, UnitStart};
```

In `admit_start`, the brief line changes to the new reader (real, a call-site change only):

```rust
let (workspace_root, brief_bytes) =
    brief::read_worktree_brief(work_dir, stage, &payload.brief_path, &payload.brief_sha256)?;
```

Nothing else in `admission.rs` changes in the skeleton. `admit_start`, `StartRequest` and the chain stay until stage `native-lane` deletes them.

## `loom/src/native_worker/admission_brief.rs`: the reader takes a path (real)

`read_brief(work_dir, stage, &StartRequest)` becomes `read_worktree_brief` with the same body; only the two fields it read become parameters. `canonical_worktree` becomes visible to the sibling `unit` module. The `use super::StartRequest;` line goes.

```rust
/// Reads the brief at `brief_path`, which must lie inside the stage worktree.
/// `Ok` is the canonical stage worktree and the exact bytes read, whose
/// sha256 equals `brief_sha256`. Containment is decided on the opened file:
/// every component is opened `O_NOFOLLOW` from a descriptor of the worktree,
/// and the read is bounded by `MAX_BRIEF_BYTES`.
pub fn read_worktree_brief(
    work_dir: &Path,
    stage: &Stage,
    brief_path: &Path,
    brief_sha256: &str,
) -> Result<(PathBuf, Vec<u8>), String>

pub(super) fn canonical_worktree(work_dir: &Path, stage: &Stage) -> Result<PathBuf, String>
```

Reason this body is real in the skeleton: stage `dispatch` reads a fix brief through it (DP12) while native-lane runs beside it, and the body is the existing one, moved. No behaviour changes.

## `loom/src/native_worker/admission_unit.rs`: new file

```rust
//! Admission of one unit the daemon starts (common.md NL1, NL2).

use std::path::{Path, PathBuf};

use super::AdmissionOutcome;
use crate::models::stage::Stage;
use crate::native_worker::model::Provider;

/// One native unit the daemon starts. Real in the skeleton.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitStart {
    /// The queue entry's id.
    pub unit_id: String,
    pub provider: Provider,
    /// A model id of the provider's list (`CODEX_MODELS`, `AGY_MODELS`).
    pub model: String,
    /// An effort the provider accepts for `model`.
    pub effort: String,
    /// The exact bytes the worker reads: at most `MAX_BRIEF_BYTES`, UTF-8.
    /// They may come from any file; admission copies them into the record.
    pub brief: Vec<u8>,
    /// The absolute path the worker's prompt names as the brief's source
    /// (`prompt::task_text`); recorded as `NativeManifest::brief_path`.
    pub shown_brief_path: PathBuf,
    /// The stage session in force when the daemon admits the unit. Recorded as
    /// `NativeManifest::owner_session_id`; no check reads it.
    pub owner_session_id: String,
}

/// Admits `unit` for `stage` and creates its record. The caller holds the
/// stage admission lock (`crate::fs::stage_admission::lock_for_daemon`) and
/// loaded `stage` under it as Executing; this function checks neither the
/// owner session nor the stage status.
pub fn admit_unit(
    work_dir: &Path,
    stage: &Stage,
    unit: &UnitStart,
) -> Result<AdmissionOutcome, String> {
    todo!("replaced by stage native-lane")
}

#[cfg(test)]
#[path = "admission_unit_tests.rs"]
mod tests;
```

Also create `loom/src/native_worker/admission_unit_tests.rs` holding the one line `//! Tests of admit_unit (stage native-lane).`, so the module compiles.

## `loom/src/units/request.rs`: the fix request (types, constants and `check_refusal` real; `request_unit` is stage `dispatch`)

```rust
use std::path::{Path, PathBuf};

use crate::models::stage::Stage;

/// Most `--check` commands one fix request carries.
pub const MAX_FIX_CHECKS: usize = 8;
/// Longest `--check` command, in bytes.
pub const MAX_FIX_CHECK_BYTES: usize = 1024;

/// A relayed `loom subagents start`: the stage session asks for a fix unit
/// (common.md NL4, DP12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixRequest {
    /// The fix unit's id (`crate::units::queue::is_unit_id`).
    pub unit_id: String,
    /// The absolute brief path the session named; read under the stage
    /// worktree through `native_worker::admission::read_worktree_brief`.
    pub brief_path: PathBuf,
    /// sha256 of the brief as the session's command read it.
    pub brief_sha256: String,
    /// The session marked the fix mechanical: it starts on `haiku`.
    pub mechanical: bool,
    /// Commands that confirm the fix (DP4), in the order given.
    pub check: Vec<String>,
}

/// Why `check` cannot be a fix request's commands, or None. Real in the
/// skeleton. At most `MAX_FIX_CHECKS` commands; each one line (no `\n`,
/// `\r` or NUL), not blank after trimming, at most `MAX_FIX_CHECK_BYTES`.
/// The texts: "at most 8 --check commands may be given" and
/// "--check must be one line of 1 to 1024 bytes" (numbers from the constants).
/// The CLI, the relay payload decoder, the relay guard and `request_unit`
/// all call it, so the rule has one home.
pub fn check_refusal<S: AsRef<str>>(check: &[S]) -> Option<String>

/// Adds a `fix` entry for `request` to the stage's queue. Called by the
/// inbox drain (`orchestrator/core/inbox_drain/worker_control.rs`) with the
/// stage admission lock held, after it checked that `session_id` owns the
/// stage and the stage is Executing. `Ok` is the id of the queued entry;
/// `Err` is the refusal the session reads.
pub fn request_unit(
    work_dir: &Path,
    stage: &Stage,
    session_id: &str,
    request: &FixRequest,
) -> Result<String, String> {
    todo!("replaced by stage dispatch")
}
```

## `loom/src/units/queue.rs`: one validator (real)

```rust
/// A unit id: `^[a-z0-9][a-z0-9-]*$`, at most 64 bytes.
pub fn is_unit_id(value: &str) -> bool
```

`shared-types.md` says the queue validates unit ids before they enter a path. When the skeleton writes that validator under another name, it exposes it under this one and calls it from the path code, so the rule has one home. The relay guard, the CLI, the payload decoder and `request_unit` call it.

## Not in the skeleton

- No clap entry for native-lane: `loom subagents start` keeps its name; its flags change in native-lane (worker c1). The `--queue` flag of `watch` and the `probe` entry that the skeleton adds to `commands/subagents/mod.rs` belong to other stages; c1 leaves them as they are.
- No change to `WorkerControlPayload`: its `Start` variant is reshaped by native-lane (worker c1); the daemon arm is worker g2.
- No line of `native_worker/mod.rs`, `model.rs` or `store.rs` beyond what `shared-types.md` already lists (`NativeEvent::Throttled`, `NativeUnitState.throttle`).

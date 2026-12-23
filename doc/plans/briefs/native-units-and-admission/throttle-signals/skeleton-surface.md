# throttle-signals: what the skeleton merges

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first. This file lists the declarations the skeleton stages (`queue-skeleton` and `native-skeleton`) merge so that the four workers of stage `throttle-signals` start in a compiling tree and stage `dispatch` can call the Claude reader. Statements about existing code were read at 3d7d3271f; the skeleton worker reads each file again at its stage base and anchors by symbol name.

## 1. `loom/src/units/throttle.rs`

The types of `shared-types.md` (`ThrottleSource`, `ThrottleSignal`), then these lines. `classify_text` is a stub; stage `throttle-signals` writes its body and the marker table.

```rust
#[path = "throttle_claude.rs"]
mod claude;

pub use claude::{claude_rows, ClaudeRead, MAX_CLAUDE_READ_BYTES};

/// Whether a provider's error code or text names a throttle, by the marker
/// table of this module. `code` is the provider's own error code as text:
/// Claude's row `error` field, an agy JSON-RPC error code, `None` for Codex.
pub fn classify_text(code: Option<&str>, text: &str) -> bool {
    let _ = (code, text);
    todo!("replaced by stage throttle-signals")
}
```

## 2. `loom/src/units/throttle_claude.rs` (new, the child module `crate::units::throttle::claude`)

```rust
//! Claude throttle rows read from a started worker's transcript.

use std::path::Path;

use super::ThrottleSignal;

/// Most bytes one call reads from a transcript.
pub const MAX_CLAUDE_READ_BYTES: u64 = 512 * 1024;

/// What one read of a worker's transcript found.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeRead {
    /// Throttle rows read, oldest first; each at its row's own timestamp.
    pub signals: Vec<ThrottleSignal>,
    /// The offset to pass to the next call for this worker.
    pub offset: u64,
}

/// The throttle rows appended to a Claude worker's transcript since `offset`.
/// `transcript`, `parent_session_id` and `agent_id` are the start row's own
/// values (`subagent_lifecycle::claude_running::StartedWorker`).
pub fn claude_rows(
    transcript: &Path,
    parent_session_id: &str,
    agent_id: &str,
    offset: u64,
) -> anyhow::Result<ClaudeRead> {
    let _ = (transcript, parent_session_id, agent_id, offset);
    todo!("replaced by stage throttle-signals")
}
```

Every item is `pub` in the `pub mod units` tree, so no stub warns `dead_code` while stage `dispatch` has not called it yet.

## 3. `loom/src/subagent_lifecycle/claude_running.rs` (real body, no stub; accepted, the skeleton owns this edit)

The path proof the reader must use is the private `fn proven_transcript(worker: &StartedWorker) -> Option<&Path>` at 3d7d3271f. Split it so a caller holding the three start-row values can prove a path, and keep `proven_transcript` as a one-line wrapper:

```rust
/// Validate the ledger path and both identity fields before any filesystem access.
fn proven_transcript(worker: &StartedWorker) -> Option<&Path> {
    proven_path(
        worker.transcript.as_deref()?,
        &worker.parent_session_id,
        &worker.agent_id,
    )
}

/// `path` when it is absolute, has no `..`, ends in `.jsonl` and names this
/// parent session and agent id (`TranscriptIdentity::from_path`). Touches no file.
pub(crate) fn proven_path<'a>(
    path: &'a Path,
    parent_session_id: &str,
    agent_id: &str,
) -> Option<&'a Path> {
    if !path.is_absolute()
        || path.components().any(|part| part == Component::ParentDir)
        || path.extension().and_then(|ext| ext.to_str()) != Some("jsonl")
    {
        return None;
    }
    let identity = TranscriptIdentity::from_path(path).ok()?;
    (identity.parent_session_id == parent_session_id && identity.agent_id == agent_id)
        .then_some(path)
}
```

The file holds 169 lines at 3d7d3271f; this adds about 8. Its tests (`claude_running_tests.rs`: `a_path_naming_another_agent_is_not_trusted`, `a_path_with_parent_dir_or_relative_form_is_not_trusted`, `a_wrong_extension_is_not_trusted`) keep passing unchanged. Stage `claude-units` (item CU3) needs the same proof for its first-row read and may call `proven_path`.

## 4. Already pinned in `shared-types.md`

`NativeEvent::Throttled { will_retry: bool }` and `NativeUnitState.throttle`. The reducers of this stage emit only `Action::Persist(NativeEvent::Throttled { .. })`; the skeleton's fold reads it. The event arrives in the journal mid-run, as `Usage` and `Message` events do, and always before the `Terminal` event of the same invocation. Per `mistakes/codex-worker-briefing.md` ("A New Journal Event the Real Supervisor Refused"), the skeleton worker searches every `read_events` caller for a position or length assumption that a mid-run event breaks.

## Seam with stages `admission` and `dispatch`

- The daemon keeps one offset per started Claude worker in memory, in the state of the tick that calls `claude_rows` (stage `dispatch`), keyed by stage id and agent id, starting at 0 and replaced by `ClaudeRead::offset` after each call. A daemon restart loses the map; the next tick reads each started worker's transcript from 0 again, at most `MAX_CLAUDE_READ_BYTES` a tick, so a throttle row of that attempt may be returned a second time.
- A signal read twice is harmless because it carries its row's own timestamp (`ThrottleSignal::at`), never the time of the read. Stage `admission` drops a signal whose time is at or before the last one it applied (`ProviderAdmission::last_throttle_at`, kept in `admission.json` across a restart), so a re-read is applied once. The attempt's throttle mark (item TH6) is a fact about the attempt, so setting it twice changes nothing. This stage only emits signals; what a signal does is stage `admission`'s.
- A transcript that shrank below the saved offset is read again from 0 under the same rule.
- `claude_rows` returns `Ok` with no signals and the offset it was given when the start row's path is unproven, missing, a symlink or not a regular file. It returns `Err` only for an I/O error after the file was found (for example a symlink swapped in between the stat and the open). The tick logs an `Err` at `warn`, keeps the old offset and goes on to the next worker.

## Test module lines (written by the stage's main agent)

Before its workers start, the main agent of `throttle-signals` adds these declarations and creates each named file empty:

```rust
// loom/src/native_worker/machine/mod.rs, among the #[cfg(test)] modules
#[cfg(test)]
mod tests_throttle;

// loom/src/native_worker/acp/mod.rs, among the #[cfg(test)] modules
#[cfg(test)]
mod tests_throttle;

// loom/src/units/throttle.rs, at the end
#[cfg(test)]
#[path = "throttle_tests.rs"]
mod tests;

// loom/src/units/throttle_claude.rs, at the end
#[cfg(test)]
#[path = "throttle_claude_tests.rs"]
mod tests;
```

The stage's contract files (`loom/src/units/throttle_contract_tests.rs`, `loom/src/native_worker/machine/throttle_contract_tests.rs`, `loom/src/native_worker/acp/throttle_contract_tests.rs`) and their module lines are in the tree already (`units/mod.rs`, `machine/mod.rs`, `acp/mod.rs`). The contract writer fills them; no main agent or worker creates, empties or edits one.

Empty files: `loom/src/native_worker/machine/tests_throttle.rs`, `loom/src/native_worker/acp/tests_throttle.rs`, `loom/src/units/throttle_tests.rs`, `loom/src/units/throttle_claude_tests.rs`.

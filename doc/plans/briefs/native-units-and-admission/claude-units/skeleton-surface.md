# claude-units: the skeleton surface

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first. This file lists what the skeleton stages (`queue-skeleton` and `native-skeleton`) merge so that the workers of stage `claude-units` start in a compiling tree and stage `dispatch` can call the binding and the give-back. Every stub body is `todo!("replaced by stage claude-units")`. Statements about existing code were read at 3d7d3271f; the skeleton worker reads each file again at its stage base and anchors by symbol name.

## 1. `loom/src/units/queue.rs`: the unit id validator (real body)

`token::write` already needs it. It is the one unit id predicate of `crate::units` (the queue's own path code turns a false answer into an error naming the id); the claude-units briefs say "the unit id validator of `units::queue`".

```rust
/// A unit id matches `^[a-z0-9][a-z0-9-]*$` and is at most 64 bytes. Called before an id enters a path.
pub fn is_unit_id(value: &str) -> bool;
```

## 2. `loom/src/units/token.rs`: three stubs and two formatters

Beside the real `write`, `admitted`, `claimed`, `prompt_head`, `admitted_dir`, `claimed_dir`:

```rust
/// Claims the unit's admitted token for one spawn: renames
/// admitted/<unit-id>.json to claimed/<unit-id>.json beneath the work directory
/// without following a symlink, stamps the claimed file's modification time with
/// the claim time and returns the token read back from claimed/. Ok(None) when no
/// admitted token of that id exists: never admitted, or another spawn won the rename.
pub fn claim(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<Option<ClaimToken>> {
    todo!("replaced by stage claude-units")
}

/// Renames claimed/<unit-id>.json back to admitted/<unit-id>.json. Ok(true) when a
/// claimed token went back, Ok(false) when the unit had none claimed.
pub fn give_back(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool> {
    todo!("replaced by stage claude-units")
}

/// The time the unit's token was claimed (the claimed file's modification time,
/// which claim sets), or None when the unit has no claimed token.
pub fn claimed_at(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<Option<DateTime<Utc>>> {
    todo!("replaced by stage claude-units")
}

/// The one line that names the exact Agent call for an admitted unit. The spawn
/// guard's denial, `loom subagents watch --queue` and the Stop rule print it.
/// `reviewer` is the (model, effort) pair the reviewer pin requires, used for a review token.
pub fn spawn_line(token: &ClaimToken, reviewer: Option<&(String, String)>) -> String {
    todo!("replaced by stage claude-units")
}

/// spawn_line for every admitted token of the stage, in unit id order.
pub fn admitted_lines(
    work_dir: &Path,
    stage_id: &str,
    reviewer: Option<&(String, String)>,
) -> Result<Vec<String>> {
    todo!("replaced by stage claude-units")
}
```

The line format, which the `doctrine` stage may quote (pinned by worker a-token-claim's tests):

```text
- <unit-id>: subagent_type "<agent type>", model "<model>", effort "<effort>", description "<unit-id>: <a few words>", prompt first line "<prompt head>"
```

A review token with a resolved pair prints the pair as model and effort. A review token with no pair prints `model and effort: run \`loom stage review status\` for the reviewer pair` in place of the two fields.

## 3. `loom/src/units/bind.rs`: types real, two stubs

`Worker::Unbound { agent_type, since }` is the shared-types variant (item CU3); `since` is the claim time of the unit's token.

```rust
use std::path::Path;
use anyhow::Result;
use chrono::{DateTime, Utc};
use super::queue::UnitQueue;

/// Seconds after its claim before a token with no bound start is given back
/// (no start row of its agent type) or its entry becomes unbound (one exists).
pub const CLAIM_GRACE_SECS: i64 = 120;
/// The most of a worker transcript the binding reads to find the prompt row.
pub const MAX_HEAD_BYTES: u64 = 256 * 1024;

/// One start row bound to a claimed token.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    pub unit_id: String,
    pub agent_id: String,
    pub started_at: DateTime<Utc>,
}

/// A claimed entry whose start row could not be tied to it: it moves to
/// Started with Worker::Unbound { agent_type, since }.
#[derive(Debug, Clone, PartialEq)]
pub struct UnboundStart {
    pub unit_id: String,
    pub agent_type: String,
    pub since: DateTime<Utc>,
}

/// How a started Claude entry's worker ended.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeEnd {
    /// The lifecycle record says it succeeded, or its transcript holds a handback.
    /// For an unbound entry: every unbound start row of its agent type has ended.
    Returned,
    /// Its transcript ends on an API error, or it left no stop, no handback and
    /// no transcript growth.
    Failed(String),
    Cancelled(String),
    /// Its start row belongs to a session that no longer holds the stage (CU4);
    /// for an unbound entry, the session holds no unbound start row of its type.
    Lost,
}

/// What one tick learns about the stage's Claude entries. The tick applies it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BindReport {
    /// By prompt head, or the one unbound entry paired with the one unbound row of its type.
    pub bindings: Vec<Binding>,
    /// Unit ids whose claimed token the tick gives back with `token::give_back`:
    /// past the grace with no start row of its agent type.
    pub give_backs: Vec<String>,
    /// Entries that become unbound this tick.
    pub unbound: Vec<UnboundStart>,
    /// Agent ids of start rows past the grace whose prompt row could not be read
    /// or named no token; the daemon logs each.
    pub unread_rows: Vec<String>,
    /// Started Claude entries whose worker ended, by unit id.
    pub ended: Vec<(String, ClaudeEnd)>,
}

/// Reads the stage's start rows of `loom_session_id`, the tokens and the worker
/// transcripts. It never writes the queue; the one token it moves is an admitted
/// one whose worker already runs (a start later than the give-back), which it claims.
pub fn bind_starts(
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    queue: &UnitQueue,
    now: DateTime<Utc>,
) -> Result<BindReport> {
    todo!("replaced by stage claude-units")
}

/// Applies `bindings` and `unbound` of a report to the queue. The tick calls it
/// inside its `queue::update` closure.
pub fn apply_report(queue: &mut UnitQueue, report: &BindReport) {
    todo!("replaced by stage claude-units")
}
```

Stage `dispatch` calls, once per tick for each executing daemon-run stage with a current session: `bind_starts` (inside or before its `queue::update` closure), `apply_report` inside the closure, `token::give_back` for each id of `give_backs`, a log line for each of `unread_rows`, and settles each `ended` entry by DP3 (`Lost` is the lost row of DP3; `Failed` and `Cancelled` are own failures; `Returned` goes to the check). It publishes one alert line in the scheduling report for each entry whose worker is `Worker::Unbound`.

## 4. `loom hook unit-claim`

`loom/src/cli/types_ops.rs`, enum `HookCommands`, beside `WorkerBrief`:

```rust
    /// Spawn-guard helper for a daemon-run stage: compare an Agent call with the
    /// stage's admitted units and claim the one it names. Not a user-facing command.
    #[command(hide = true)]
    UnitClaim,
```

`loom/src/cli/dispatch.rs`, `dispatch_hook`:

```rust
        HookCommands::UnitClaim => unit_claim(),
```

with the import at the top of the file, beside `use crate::commands::hook::idle_stop::emit_idle_stop;`:

```rust
use crate::commands::hook::unit_claim::unit_claim;
```

Import the function and call it bare. The path form `hook::unit_claim::unit_claim()` gives the source graph no edge from `dispatch_hook`, and the `reachable` check of stage `claude-units` needs that edge; `cli/dispatch.rs` is not in that stage's files.

`loom/src/commands/hook/mod.rs`: `pub mod unit_claim;` in name order. New file `loom/src/commands/hook/unit_claim.rs`:

```rust
//! `loom hook unit-claim`: the spawn guard's unit-queue check (decision D4.2).

use anyhow::Result;

/// Reads the PreToolUse payload on stdin and prints one verdict envelope line.
pub fn unit_claim() -> Result<()> {
    todo!("replaced by stage claude-units")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClaimVerdict {
    /// The call names an admitted unit exactly; its token is claimed.
    Allow { unit_id: String },
    /// Refused, with the text the guard prints after "BLOCKED: ".
    Deny(String),
    /// The stage has no unit queue: the guard behaves as at the stage base.
    Pass,
}

/// Every check, in order, for one PreToolUse payload.
pub(crate) fn decide(_work_dir: &std::path::Path, _stage_id: &str, _payload: &serde_json::Value) -> ClaimVerdict {
    todo!("replaced by stage claude-units")
}

/// One line: the verdict as the shell reads it.
pub(crate) fn envelope(_verdict: &ClaimVerdict) -> String {
    todo!("replaced by stage claude-units")
}
```

The file opens with `#![allow(dead_code)] // Nothing calls these yet: replaced by stage claude-units.` (the crate is linted with warnings denied); stage `claude-units` deletes the line. The contracts of stage `claude-units` call `decide`, and a contract is proved red in a checkout of the stage's base, so the function must exist there.

### 4a. The Stop rule's entry (`loom/src/commands/hook/idle_stop_units.rs`, new)

`loom/src/commands/hook/mod.rs`: `mod idle_stop_units;` in name order (private: `idle_stop.rs` reaches it as `super::idle_stop_units`). The file:

```rust
//! CU6: the Stop hook's rule for admitted, unspawned units.
#![allow(dead_code)] // Nothing calls these yet: replaced by stage claude-units.

use std::os::fd::OwnedFd;
use std::path::Path;

/// The rule blocks a stop at most this many times per session.
pub(super) const MAX_UNIT_STOP_BLOCKS: u32 = 3;

/// The block text while the stage's queue holds an admitted, unclaimed
/// Claude unit and the session's count is below the cap; None otherwise.
pub(super) fn unit_stop_reason(_work_dir: &Path, _stage_id: &str, _scratch: &OwnedFd) -> Option<String> {
    todo!("replaced by stage claude-units")
}
```

### 4b. The watch's answer (`loom/src/units/watch.rs`, new; `pub mod watch;` in `units/mod.rs`)

```rust
//! CU5: what a stage's queue says to its session.
use chrono::{DateTime, Utc};

use super::queue::UnitQueue;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueAnswer {
    /// The admitted, unclaimed Claude units, one spawn line each.
    Admitted(Vec<String>),
    Drained,
    /// One line per entry that is exhausted, undecided, held, cannot start, or
    /// cannot go on because its ended worker's processes are not proven stopped.
    Decide(Vec<String>),
}

/// Pure: what the queue says now, or None while it still moves without the session.
pub fn answer(_queue: &UnitQueue, _admitted: Vec<String>, _now: DateTime<Utc>) -> Option<QueueAnswer> {
    todo!("replaced by stage claude-units")
}
```

## 5. `loom subagents watch --queue`

`loom/src/commands/subagents/mod.rs`, variant `Watch`, after `json`:

```rust
        /// Wait on the stage's unit queue: return when a Claude unit is admitted,
        /// when the queue drains, or when a unit needs the session's decision
        #[arg(long, conflicts_with_all = ["workers", "session", "stall_secs", "dir"])]
        queue: bool,
```

and in `execute`, the `Watch` arm binds `queue` and passes `queue` into `wait::WatchRequest`. `loom/src/commands/subagents/wait/mod.rs`: `WatchRequest` gains `pub queue: bool,` and the first line of `run` is

```rust
    if request.queue {
        todo!("replaced by stage claude-units")
    }
```

`WatchRequest` is built only in `commands/subagents/mod.rs` at 3d7d3271f (`rg -F "WatchRequest {"`).

## 6. Three visibility changes the stage's workers call

- `loom/src/subagent_lifecycle/claude_running.rs`: `fn proven_transcript` becomes `pub(crate) fn proven_transcript` (`units::bind` proves a transcript path as the lifecycle classifier does).
- `loom/src/subagent_lifecycle/claude_running.rs`: `fn recently_active` becomes `pub(crate) fn recently_active` (`units::bind` ends a worker that left no evidence and went silent; `unpaired_start_bound` is `pub(crate)` already).
- `loom/src/commands/hook/reviewer_model.rs`: `fn resolve_for` becomes `pub(crate) fn resolve_for` (`unit_claim`, the watch and the Stop rule pass the reviewer pair to `token::spawn_line`).

No other stage owns either file in this plan's stage map.

## 7. Nothing else

The hook script `loom-hooks/_unit_queue.sh`, its `HOOK_UNIT_QUEUE` constant and `LOOM_HOOKS` row, `units/bind/ends.rs` (the transcript readers, worker g-worker-ends) and `commands/subagents/wait/queue.rs` (the watch's loop, `run_queue`) are stage claude-units' own files; no contract calls into them and no other stage calls them, so the skeleton writes none of them. A contract of the stage names no constant or helper of those files.

# native-subagents: what the skeleton merges

Read `doc/plans/briefs/native-units-and-admission/common.md` (NS1 to NS9, SK7, DP6) and `queue-skeleton/shared-types.md` first. This file lists what the skeleton stages (`queue-skeleton` and `native-skeleton`) merge so that stage `native-subagents` (gate, probe, reducers, status) and the proposed stage `native-subagent-tokens` (the accounting readers; briefs under `native-subagents/tokens/`) start in a compiling tree, and so that stages `admission` (AD2), `native-lane`, `dispatch` and `throttle-signals` call them through pinned signatures. Every statement about existing code was read at 62beb743c; the skeleton worker reads each file again at its stage base and anchors every edit by symbol name or by a sentinel for `rg -F`, never by line number.

Stub rule for this file. Rule 10 of `common.md` makes a stub panic. The stubs marked "inert" below sit on paths every native worker runs (each notification, each launch, each deadline, each status call), so a panic would break every other stage's tests: each inert stub does exactly what the tree does at 62beb743c and carries, in its doc comment, the text `replaced by stage native-subagents` (or `replaced by stage native-subagent-tokens`). The other stubs panic with `todo!("replaced by stage <id>")`. The plan's search for leftover stubs is `rg -n "replaced by stage" loom/src loom-hooks`: after both stages merge, none of these may match.

## 1. Keys (SK7; real)

`loom/src/user_config/`: section `[native]`, two rows, each mirroring `update.check` in `keys.rs` (row), `mod.rs` (field `Option<bool>` and getter), `loaded.rs` (`parse::get_bool(&doc, "native", "codex_subagents")`), `render.rs` (both arms):

```rust
KeySpec { name: "native.codex_subagents", section: "native", field: "codex_subagents", kind: ValueKind::Bool,
    help: "Let Codex workers start subagents once a probe of the installed Codex passed" },
KeySpec { name: "native.agy_subagents", section: "native", field: "agy_subagents", kind: ValueKind::Bool,
    help: "Let agy workers start subagents once a probe of the installed agy passed" },
```

```rust
/// NS2: the user may turn a provider that passed its probe off. Default: `true`.
pub fn native_codex_subagents(&self) -> bool { self.native_codex_subagents.unwrap_or(true) }
pub fn native_agy_subagents(&self) -> bool { self.native_agy_subagents.unwrap_or(true) }
```

The registry tests, the docs pins and the web configuration fixture gain the rows in the same merge (SK7).

## 2. The manifest carries the launch decision (real)

The supervisor is a separate process (`loom subagents supervise --dir <invocation dir>`, spawned by `native_worker/runner.rs`). It learns model and effort from `manifest.json` (`supervisor/session.rs::driver_for`), never from its arguments. The launch decision travels the same way: the daemon decides at admission and writes it into the manifest; the supervisor obeys it. `native_worker/model.rs`, `NativeManifest`, two fields last:

```rust
/// Whether this worker was launched with subagents on (NS2). Written only
/// when `true`; an absent field reads `false`.
#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub subagents: bool,
/// Why subagents are off for this run, as `loom subagents status` prints it;
/// `None` while they are on.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub subagents_off: Option<String>,
```

Every literal `NativeManifest { .. }` gains `subagents: false, subagents_off: None,` (`rg -n "NativeManifest \{" loom/src loom/tests`: about 50 sites, nearly all tests, plus `admission.rs::admit_start` and `testkit/{mod,seed}.rs`).

The line stage `native-lane` writes, in `admission_unit.rs::admit_unit` step 7 (brief `native-lane/u1-admit-unit.md`), before building the manifest:

```rust
let launch = crate::native_worker::subagent_gate::launch_decision(unit.provider);
```

and in the literal `subagents: launch.on, subagents_off: launch.off_reason,`. This is the only place the gate is read for a run; the plan owner moves it into native-lane's brief. Stage `native-subagents` checks it with a wiring pattern.

Supervisor (real): `supervisor/mod.rs::launch_spec`, `Tools::Codex` arm, `BoundarySpec::codex(..)` gains a last argument `manifest.subagents` (file at 370 lines, +1). `supervisor/session.rs::driver_for`, agy arm: `AcpConfig { .., subagents: manifest.subagents }`.

## 3. The gate (new file `loom/src/native_worker/subagent_gate.rs`; types real, bodies `todo!` except `launch_decision`, inert)

`native_worker/mod.rs`: `pub mod subagent_gate;` and `pub mod subagent_probe;`.

```rust
//! NS2: whether a native provider's workers may start subagents.

use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::native_worker::model::{NativeChild, Provider};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeVerdict {
    Pass,
    /// The capture lacks something NS2 asks for, or a real unit voided a pass.
    Fail,
    /// The probe did not get an answer (network, quota, login, deadline): it says
    /// nothing of the provider, and the daemon tries again after 6 hours.
    NotRun,
}

/// What a probe saw of one child, scrubbed: no provider id is kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeChild {
    /// `child-1`, `child-2`, .. in the order the stream named them.
    pub name: String,
    /// The stream reported it running at least once.
    pub started: bool,
    /// The stream's last report of it was an end.
    pub ended: bool,
    /// What it was asked was reported (a title or a description).
    pub asked: bool,
    /// Its own tokens as loom's reader counted them; `None`: not reported.
    pub tokens: Option<u64>,
}

/// `<loom user dir>/native-probes/<provider>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeRecord {
    pub v: u32,
    pub provider: Provider,
    /// The first line of `<program> --version`, trimmed, at most 200 bytes.
    pub program_version: String,
    pub loom_version: String,
    pub probed_at: DateTime<Utc>,
    pub verdict: ProbeVerdict,
    /// Every NS2 condition the capture did not meet, or why the probe did not run;
    /// empty on `Pass`.
    pub reasons: Vec<String>,
    pub children: Vec<ProbeChild>,
    /// The scrubbed capture: `<loom user dir>/native-probes/<provider>-capture.jsonl`;
    /// `None` when no worker ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture: Option<PathBuf>,
}

/// What the probe hands the gate: the reducers' folded children and the
/// token readers' figures (`crate::tokens::children::ChildTokens`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeFacts {
    pub provider: Provider,
    pub children: Vec<NativeChild>,
    /// Every `Child` event of the run in journal order, as (id, live): the fold
    /// keeps no history, and only the order shows which children ran together.
    pub lives: Vec<(String, bool)>,
    pub tokens: Vec<crate::tokens::children::ChildTokens>,
    /// The stream log was cut at its cap.
    pub log_capped: bool,
    /// Records the provider wrote for the probe run that belong to neither
    /// the worker nor a journalled child; `None`: the probe cannot tell.
    pub unattributed: Option<Vec<String>>,
}

/// A provider's state, as every surface prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateState { On, OffByKey, Off(String) }

/// The decision written into one run's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubagentLaunch { pub on: bool, pub off_reason: Option<String> }

pub fn record_path(provider: Provider) -> anyhow::Result<PathBuf> { todo!("replaced by stage native-subagents") }
pub fn load_record(provider: Provider) -> anyhow::Result<Option<ProbeRecord>> { todo!("replaced by stage native-subagents") }
pub fn save_record(record: &ProbeRecord) -> anyhow::Result<()> { todo!("replaced by stage native-subagents") }
/// NS2 on a real unit: turns a passing record of `provider` into a failing
/// one with `reason`, so its subagents stay off until a new probe passes.
pub fn void_record(provider: Provider, reason: &str) -> anyhow::Result<()> { todo!("replaced by stage native-subagents") }
/// The installed program's version line, or why it cannot be read.
pub fn installed_version(provider: Provider) -> Result<String, String> { todo!("replaced by stage native-subagents") }
/// NS2 over one capture: the reasons it fails, empty when it passes.
pub fn evaluate(facts: &ProbeFacts) -> Vec<String> { todo!("replaced by stage native-subagents") }
pub fn state(provider: Provider) -> GateState { todo!("replaced by stage native-subagents") }
/// One line per provider in `providers`, e.g. `codex subagents: on`.
/// Inert: no line until replaced by stage native-subagents.
pub fn state_lines(_providers: &[Provider]) -> Vec<String> { Vec::new() }

/// The decision from its inputs, pure: `key_on` the user's key, `record` the
/// saved probe, `installed` the installed version or why it cannot be read.
pub fn decide(provider: Provider, key_on: bool, record: Option<&ProbeRecord>, installed: Result<&str, &str>) -> SubagentLaunch { todo!("replaced by stage native-subagents") }

/// The decision for a run admitted now: `decide` over the key, `load_record`
/// and `installed_version`. Inert in the skeleton.
/// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
pub fn launch_decision(provider: Provider) -> SubagentLaunch {
    let _ = provider;
    SubagentLaunch { on: false, off_reason: Some("no probe yet".into()) }
}
```

Each `todo!` stub names its unread parameters with a leading underscore.

## 4. The probe (new file `loom/src/native_worker/subagent_probe.rs`, and the CLI)

```rust
//! NS3: one native worker run with subagents on, its capture and its verdict.
use crate::native_worker::model::Provider;
use crate::native_worker::subagent_gate::ProbeRecord;

/// The provider log of a probe run made shareable: every absolute path and
/// home-relative path becomes `<path>`, every id (a UUID anywhere, the value
/// of any key named `id` or ending in `Id`, `Ids` or `_id`, a key that is itself a
/// UUID) becomes `<id-N>`, the same value the same N; numbers, booleans, `null` and
/// absent keys are kept as they are.
pub fn scrub_capture(log: &str) -> String { todo!("replaced by stage native-subagents") }

/// Runs the probe of `provider` and saves and returns its record. Refused while the
/// user's key of the provider is off, and while another probe of it runs on this
/// installation, whoever starts it.
pub fn run_probe(provider: Provider) -> anyhow::Result<ProbeRecord> { todo!("replaced by stage native-subagents") }

/// NS3: starts one background probe of `provider` when the installed version of its
/// program has no verdict yet; returns at once.
/// Inert: starts nothing until replaced by stage native-subagents.
pub fn ensure_probed(_provider: Provider) {}

/// NS2 on a real unit, called by the daemon when a native unit's worker has
/// ended: when the unit ran with subagents on and its provider wrote a record of
/// that unit's own session that is neither the worker nor one of its journalled
/// children, the provider's passing record is voided. No other unit's records are
/// read. Never fails or delays a unit.
/// Inert: does nothing until replaced by stage native-subagents.
pub fn audit_unit(_work_dir: &std::path::Path, _stage_id: &str, _unit_id: &str) {}
```

`loom/src/commands/subagents/mod.rs` (stage native-lane's file; the skeleton adds the entry): a variant of the subagents subcommand enum beside `Supervise`:

```rust
/// Run one native worker with subagents on and record whether this
/// installation reports what its children did and cost (NS3).
Probe {
    /// codex or agy
    #[arg(long, value_parser = ["codex", "agy"])]
    provider: String,
},
```

dispatched to `probe::run(&provider)`, and `mod probe;` with a new file `loom/src/commands/subagents/probe.rs` holding `pub(super) fn run(provider: &str) -> anyhow::Result<i32> { todo!("replaced by stage native-subagents") }`. The relay and hook guards that refuse `loom subagents` subcommands inside a stage session need no change: `probe::run` itself refuses inside a stage session, as `supervise` does (worker s5). The daemon starts the probe (NS3) and the user may run it by hand.

## 5. The tokens of a child (new file `loom/src/tokens/children.rs`; stage native-subagent-tokens)

`tokens/mod.rs`: `pub mod children;`. Imports: `use std::path::Path; use crate::native_worker::index::{NativeThread, StageRecords};`. The three `todo!` stubs name unread parameters with a leading underscore.

```rust
/// One child's tokens as loom's readers count them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildTokens {
    pub unit_id: String,
    pub child_id: String,
    /// The provider reported figures of this child.
    pub reported: bool,
    /// Input, cache and output tokens counted for it.
    pub total: u64,
    /// Rows the reader left uncounted because they replay history from
    /// before the child started (a Codex fork).
    pub replayed_rows: usize,
}

/// One `NativeThread` per child thread of every Codex invocation of
/// `records`: the child's id, the parent's unit, invocation, model and effort,
/// and `started_at` the child's `first_seen`, before which none of its rows count.
pub fn child_threads_in(records: &StageRecords) -> Vec<NativeThread> {
    todo!("replaced by stage native-subagent-tokens")
}

/// The count of native units of the run under `work_dir` (every stage)
/// with at least one child whose `ChildTokens.reported` is false. Stage
/// `admission`'s statistics record reads it at run end (NS7: never a silent zero).
/// Inert: returns 0 until replaced by stage native-subagent-tokens.
pub fn unreported_units(_work_dir: &Path) -> u64 {
    0
}

/// NS2, completeness: the thread ids of the rollouts of `thread`'s session tree that
/// are neither `thread` nor in `children`. A rollout belongs to the tree when the
/// `session_id` of its first row equals `thread`. `None`: it cannot tell (the rollout
/// of `thread` is missing, or its first row names no session), which fails the gate.
/// `since`: when the worker started; it only bounds the walk.
/// Inert: returns `None` until replaced by stage native-subagent-tokens.
pub fn foreign_rollouts(
    _codex_sessions_root: Option<&Path>,
    _since: chrono::DateTime<chrono::Utc>,
    _thread: &str,
    _children: &[String],
) -> Option<Vec<String>> {
    None
}

/// Every child of every native invocation of `stage_id` under `work_root`.
/// `codex_sessions_root`: as `tokens::discover` takes it.
pub fn child_tokens(work_root: &Path, codex_sessions_root: Option<&Path>, stage_id: &str) -> Vec<ChildTokens> {
    todo!("replaced by stage native-subagent-tokens")
}
```

## 6. The launch (NS2)

`boundary/mod.rs` keeps `APP_SERVER_ARGS` with its five arguments and adds, inert (stage `native-subagents` changes the off form too, brief `s1-launch-switch.md`; the skeleton starts Codex exactly as its base does):

```rust
/// The `codex app-server` arguments; `subagents` turns the provider's
/// multi-agent feature on (NS2).
/// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
pub(super) fn app_server_args(subagents: bool) -> Vec<OsString> {
    let _ = subagents;
    APP_SERVER_ARGS.map(OsString::from).into()
}
```

`BoundarySpec::codex` gains a last parameter `subagents: bool` (put `#[allow(clippy::too_many_arguments)]` on it: it then takes 8 arguments), passed to `ProviderLaunch::codex(codex_home, codex_program, subagents)` in `boundary/launch_spec.rs`, which sets `args: super::app_server_args(subagents)`. Other callers pass `false`: `boundary/{codex_home_tests,read_roots_contract_tests,seatbelt_profile_kernel_tests,seatbelt_profile_kernel_cargo_tests,probe_mac_fixture}.rs`; `codex_home_tests.rs::argv_disables_multi_agent` keeps passing.

agy: `AcpConfig` gains `pub subagents: bool` (last); literals `acp/test_support.rs::config` and `loom/tests/agy_acp_contracts.rs::config` take `false`. `AcpMachine::on_start` calls `wire::initialize(id, &version, self.config.subagents)`; `acp/wire.rs::initialize` gains `subagents: bool` with today's body, `let _ = subagents;` as its first line, and the doc line `/// Inert: sends today's frame until replaced by stage native-subagents.`

## 7. The journal (NS5, NS7; real)

`native_worker/model.rs`, enum `NativeEvent`, after `Throttled`:

```rust
/// A subagent of this worker started (`live`) or ended or went idle.
Child {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    /// The child that started this one, where the stream names one; `None` for a
    /// child of the worker itself, and where the stream does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<String>,
    live: bool,
},
```

`NativeEvent::Usage` gains, last: `#[serde(default, skip_serializing_if = "Option::is_none")] child: Option<String>,` (the child session whose call this was; `None` for the worker's own). Its literals (`acp/answers.rs::usage_action`, tests) take `child: None`; `index_jobs.rs::usage_in` destructures it and `NativeUsage` gains `pub child: Option<String>` filled from it.

```rust
/// One subagent of an invocation, as its journal records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeChild {
    /// The provider's id: a Codex thread id or an agy session id.
    pub id: String,
    pub title: Option<String>,
    /// The child that started it (`Child.parent`); `None`: the worker, or not reported.
    pub parent: Option<String>,
    /// Running now; `false` for every child once the invocation is Terminal.
    pub live: bool,
    /// The stream's last `Child` event of it had `live: false`: a child that runs
    /// again is not ended until it ends again.
    pub ended: bool,
    /// Time of the first `Child` event naming this id.
    pub first_seen: DateTime<Utc>,
}
```

`NativeUnitState` gains `pub children: Vec<NativeChild>,` after `throttle`. `model.rs` passes 400 lines with these: move `impl NativeEvent` out first (`shared-types.md`).

`index_fold.rs::fold`: the literal takes `children: Vec::new()`; `apply_event` gains

```rust
NativeEvent::Child { id, title, parent, live } if state.outcome.is_none() => {
    fold_child(&mut state.children, id, (title.as_deref(), parent.as_deref()), *live, record.at);
}
```

and the `Terminal` arm sets `child.live = false` for every child after setting the outcome (`ended` unchanged). `fold_child`: find by id; when found set `live` and `ended = !live`, and replace the title and the parent only by a `Some`; else push `NativeChild { id, title, parent, live, ended: !live, first_seen: at }`. Skeleton test beside the fold tests (`index_tests.rs`): `a_child_is_folded_and_ends_with_the_invocation` (events, each `Child{id, title, parent, live}`: `{c1, "a", None, true}`, `{c1, None, None, false}`, `{c2, None, c1, true}`, `Terminal`: `[c1 "a" live false ended true, c2 parent c1 live false ended false]`, c1's `first_seen` the time of its first event), and `a_child_that_runs_again_is_not_ended` (c1 live, not live, live: `ended` false; not live again: `ended` true). `commands/subagents/wait/native_contract_tests.rs` builds a `NativeUnitState` literal: `children: Vec::new()`. Search every `read_events` caller for a position assumption, as for `Throttled` (`mistakes/codex-worker-briefing.md`, "A New Journal Event the Real Supervisor Refused").

The journal's own full condition (`store.rs::append` refuses a non-settlement event past `MAX_RECORD_BYTES - SETTLEMENT_RESERVE_BYTES`, and `supervisor/session.rs::persist` then ends the run) ends the unit as a failure; it is no family matter. The family record flags only a child with a start and no end and the provider log's cap marker (NS5).

AD2 (stage `admission`) counts `state.children.iter().filter(|child| child.live).count()` for each native entry in state `started`.

## 8. The Codex reducer (call sites real, module inert)

`machine/mod.rs`: `pub mod children;` (pub: the helpers below are called from `acp` and must not warn `dead_code` before then); `Machine` gains `children: children::Children`, set to `Default::default()` in `new`.

`machine/turns.rs`, `Machine::on_notification`, right after the `State::InTurn` guard:

```rust
// A notification of another thread belongs to a child of this worker (NS5, NS8).
if let Some(actions) = self.children.on_notification(
    self.thread_id.as_deref(),
    method,
    params,
    no_throttle_marker,
) {
    return actions;
}
```

`machine/turns.rs`, `Machine::on_deadline`, right before `actions.extend(self.interrupt_and_grace());`:

```rust
// NS9: each live child's turn is interrupted before the parent's.
for (thread_id, turn_id) in self.children.live_turns() {
    actions.push(self.request(Pending::TurnInterrupt, |id| {
        wire::turn_interrupt(id, &thread_id, &turn_id)
    }));
}
```

The classifier argument is a private inert function of the reducer's own file, `fn no_throttle_marker(_code: Option<&str>, _text: &str) -> bool { false }` with the doc comment `Inert: no marker table until replaced by stage throttle-signals.` (the same in `native_worker/acp/mod.rs`), because `crate::units` belongs to the other skeleton stage. Stage `throttle-signals` (workers t2 and t3) puts `classify_text` in its place and deletes the function. `Pending` is imported there already.

New file `machine/children.rs`:

```rust
//! Subagent threads of a Codex worker (NS5, NS8, NS9).
use serde_json::Value;
use super::Action;

pub const MAX_CHILD_ID_BYTES: usize = 128;
pub const MAX_CHILD_TITLE_BYTES: usize = 120;

/// `raw` when it can name a child: 1 to 128 bytes of ASCII letters, digits
/// and `-_.:`. Never cut: a cut id names another thread. Real.
pub fn child_id(raw: &str) -> Option<String> {
    let valid = !raw.is_empty()
        && raw.len() <= MAX_CHILD_ID_BYTES
        && raw.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-_.:".contains(&byte));
    valid.then(|| raw.to_owned())
}

/// `raw` without control characters, trimmed, cut to 120 bytes at a char
/// boundary; `None` when empty. Real.
pub fn child_title(raw: &str) -> Option<String> {
    let clean: String = raw.chars().filter(|ch| !ch.is_control()).collect();
    let mut title = clean.trim().to_owned();
    title.truncate(title.floor_char_boundary(MAX_CHILD_TITLE_BYTES));
    let title = title.trim_end().to_owned();
    (!title.is_empty()).then_some(title)
}

#[derive(Debug, Default)]
pub(super) struct Children {}

impl Children {
    /// Actions for a notification naming a thread other than `parent`;
    /// `None` hands it to the reducer's own arms.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn on_notification(&mut self, parent: Option<&str>, method: &str, params: &Value,
        classify: fn(Option<&str>, &str) -> bool) -> Option<Vec<Action>> {
        let _ = (parent, method, params, classify);
        None
    }
    /// (thread id, turn id) of every child turn running now.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn live_turns(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}
```

## 9. The agy reducer (call sites real, module inert)

`acp/mod.rs`: `mod children;`; `AcpMachine` gains `children: children::Children` (`Default::default()` in `new`). `on_frame`'s notification arm:

```rust
Incoming::Notification { method, params } => {
    // `on_notification` (`acp/prompts.rs`) returns the usage-snapshot actions.
    let mut actions = self.on_notification(&method, &params);
    // Child sessions and per-call usage on this worker's stream (NS5, NS7, NS8).
    // The flag: usage snapshots of the turn are journaled already.
    let turn = self.slots.first().map(|slot| (slot.turn_id.clone(), !slot.usage.is_zero()));
    let lane = (self.config.model.clone(), self.config.effort.clone());
    actions.extend(self.children.on_notification(
        &self.session_id,
        turn.as_ref().map(|(id, snapshots)| (id.as_str(), *snapshots)),
        (&lane.0, &lane.1),
        &method,
        &params,
        no_throttle_marker,
    ));
    actions
}
```

`acp/answers.rs::completion_events` (stage throttle-signals' file; the skeleton edits it before t3 starts): the line `if let Some(usage) = wire::usage(value) {` (anchor: `rg -F "if let Some(usage) = wire::usage(value)"`) becomes

```rust
// NS7: per-call figures of the worker's own session replace the answer's total.
if let Some(usage) = wire::usage(value).filter(|_| !self.children.own_calls_counted(&slot.turn_id)) {
```

and the one `Usage` literal, in `usage_action` (same file; `completion_events` and the snapshot arm of `acp/prompts.rs` both call it), takes `child: None`. `completion_events` journals only what the answer adds to the usage snapshots of the turn (`slot.usage`, filled from `usage_update` in `acp/prompts.rs`); the arm below suppresses the snapshots themselves once per-call rows came first.

`acp/prompts.rs::on_notification`, first line of the `wire::Update::Usage(snapshot)` arm:

```rust
// NS7: per-call rows came first and count this turn; a snapshot would count it again.
if self.children.own_calls_counted(&slot.turn_id) {
    return Vec::new();
}
```

**One source per turn (NS7).** The worker's own tokens of a turn can reach the stream in three forms: `usage_update` snapshots (cumulative over the turn, journaled as deltas at the stage base), per-call `token_usage` rows (constructed, never observed) and the figure of the prompt's answer. The form that reports first owns the turn. Snapshots first: they and the answer's remainder count, as at the stage base, and the turn's per-call rows are dropped. Per-call rows first: they count, and the turn's snapshots and the answer's figure are dropped. Per-call rows of a child session are another session's and always count.

`acp/close.rs`, `AcpMachine::on_deadline`, between `let mut actions = vec![Action::Persist(NativeEvent::DeadlineExpired)];` and `actions.extend(self.cancel_and_grace());` (the cancel path of `on_cancel` is unchanged; NS9 names the deadline):

```rust
// NS9: every live child that advertises cancel is cancelled first.
actions.extend(self.children.cancellable_live().iter().map(|child| Action::Send(wire::cancel(child))));
```

New file `acp/children.rs`:

```rust
//! Subagent sessions of an agy worker (NS5, NS7, NS8, NS9).
use serde_json::Value;
use super::Action;

#[derive(Debug, Default)]
pub(super) struct Children {}

impl Children {
    /// Actions for one notification. `parent`: the worker's session id, empty
    /// before `session/new` answered; `turn`: the oldest outstanding prompt's turn id, and
    /// whether usage snapshots of that turn are journaled already (the worker's own
    /// per-call rows of the turn then count nothing);
    /// `lane`: the worker's (model, effort), written on its per-call `Usage` events.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn on_notification(&mut self, parent: &str, turn: Option<(&str, bool)>, lane: (&str, &str),
        method: &str, params: &Value, classify: fn(Option<&str>, &str) -> bool) -> Vec<Action> {
        let _ = (parent, turn, lane, method, params, classify);
        Vec::new()
    }
    /// Per-call usage of the worker's own session was persisted for `turn`: its usage
    /// snapshots (`acp/prompts.rs`) and its answer's figure (`acp/answers.rs`) count nothing.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn own_calls_counted(&self, turn: &str) -> bool {
        let _ = turn;
        false
    }
    /// Live children whose `subagent_update` advertised `capabilities.cancel`.
    /// Inert: does what the tree does at 62beb743c until replaced by stage native-subagents.
    pub(super) fn cancellable_live(&self) -> Vec<String> {
        Vec::new()
    }
}
```

## 10. Projections the other stages call (`native_worker/index_children.rs`, new; inert)

`index.rs`, beside `mod fold_impl;`: `#[path = "index_children.rs"] mod children; pub use children::{children_line, family_record};`

```rust
use crate::native_worker::model::{NativeChild, NativeUnitState};

/// The `children:` line of `loom subagents status` and `result`; `None` without children.
/// Inert: returns `None` until replaced by stage native-subagents.
pub fn children_line(children: &[NativeChild]) -> Option<String> { let _ = children; None }
/// NS5: the family section of the unit's review brief; `None` for a unit
/// whose children never ran. `changed`: the unit's files that changed;
/// `work_dir`: where the invocation's `provider.log` is read for the cap marker.
/// Inert: returns `None` until replaced by stage native-subagents.
pub fn family_record(work_dir: &Path, state: &NativeUnitState, changed: &[String]) -> Option<String> { let _ = (work_dir, state, changed); None }
```

(`use std::path::Path;`). `supervisor/io.rs`: `CAPPED_MARKER` becomes `pub(crate)` so the family record tests for it without a second copy. Stage `dispatch` (DP6) calls `crate::native_worker::index::family_record(work_dir, &state, &changed)` while writing a native unit's review brief and appends the text when `Some`; the plan owner adds that line to dispatch's brief.

## 11. Status surfaces (real lines in other stages' files)

A unit without children, and a provider no stage licenses, print exactly what they print at 62beb743c, so `native_cli_view_tests.rs::status_text_and_json_fields` (key list) and `result_full_prints_everything` (bytes) pass unchanged.

`commands/subagents/native_view.rs` (stage native-lane):
- `status_text`, after the `thread:` line:

```rust
if state.manifest.subagents {
    writeln!(out, "subagents: on")?;
}
if let Some(line) = index::children_line(&state.children) {
    writeln!(out, "{line}")?;
}
```

  (a run with them off prints nothing new; its reason is in the JSON and in the scheduling report).
- `status_json`: `let mut value = json!({..});` then `if state.manifest.subagents || state.manifest.subagents_off.is_some() { value["subagents"] = json!({"on": state.manifest.subagents, "off_reason": state.manifest.subagents_off}); }` and `if !state.children.is_empty() { value["children"] = json!(state.children); }`.

  The first condition is false for every manifest the existing tests write, so the pinned key list holds.
- `write_result`, text branch, after the truncation note: `if let Some(line) = index::children_line(&state.children) { if !truncated && !report.ends_with('\n') { writeln!(out)?; } writeln!(out, "{line}")?; }`; JSON branch: the `children` key as in `status_json`.

The line's text (stage native-subagents writes it): `children: ` then each child in journal order, separated by `, `: `<id> live`, `<id> ended` or `<id> stopped` (not live, never ended on the stream), with ` (<title>)` after the id when known. Example: `children: 019a7c1e-5b2d-7c40-9e11-3f0a6d2b8c55 ended, sess_child_1 (Test investigator) live`.

`orchestrator/scheduling_report.rs` (skeleton): `SchedulingReport` gains

```rust
/// NS3: one line per native provider a running stage licenses, e.g.
/// `codex subagents: off: no probe yet; the daemon starts one at the first codex unit it admits`.
#[serde(default, skip_serializing_if = "Vec::is_empty")]
pub native_subagents: Vec<String>,
```

Literals take `Vec::new()`. `orchestrator/core/stage_executor.rs` (stage dispatch), where `codex_lane_unavailable` is filled: `native_subagents: crate::native_worker::subagent_gate::state_lines(&licensed)`, where `licensed` lists `Provider::Codex` when a stage that is neither completed nor skipped lists codex in `implementers`, and `Provider::Agy` likewise (the conditions the two lane notes use). Rendering: `scheduling_report.rs` gains `#[path = "scheduling_report_subagents.rs"] mod subagents;` and, in `alerts`, after `alerts.extend(agy::agy_lane_alert(&report));`, the line `alerts.extend(subagents::subagent_alerts(&report));`. New file `orchestrator/scheduling_report_subagents.rs` (stage native-subagents): `pub(super) fn subagent_alerts(report: &SchedulingReport) -> Vec<Alert>`, returning `Vec::new()`, with the doc line `/// Inert: no line until replaced by stage native-subagents.` `scheduling_report::alerts` feeds `loom status` (text, TUI and web: `loom/src/commands/status.rs`, `commands/status/ui/tui/app.rs`, `commands/status/web/model.rs`), so the lines reach every status surface.

## 12. Operator checks after the install

No stage can run these: the changed launch exists only in the worktree's build, a stage session holds no provider credentials, and a host job has no network.

1. The daemon probes a native provider by itself at the first unit it admits for that provider (NS3), so the first check is to read the result: `loom status` shows `<provider> subagents: on` or `off` with the reason, and `<loom home>/native-probes/<provider>.json` holds the verdict, reasons and children. A verdict `not_run` (network, quota, login) is tried again by the daemon after 6 hours. To probe by hand or again, run `loom subagents probe --provider codex` or `loom subagents probe --provider agy`.
2. With Codex off, start one Codex unit and search its rollout for `spawn_agent`: the tool list must not hold it.
3. On a pass, start one Codex unit whose brief tells the worker to hand a piece to a subagent (Codex tells its model not to start one unasked). Read `loom subagents status --worker codex:<unit>` for `subagents: on` and the `children:` line; `loom status` for `codex subagents: on`; `loom usage --stage <stage>` for the children's tokens and no "reported no token figures" line; the unit's review brief for "## Subagents of this unit". The same for agy once a version of it passes.
4. For agy 1.6.2 the expected record is a fail with the reason `this agy version has no subagent reporting`, written without a paid run.
5. On a fail, compare `<loom home>/native-probes/<provider>-capture.jsonl` with the constructed fixtures in `loom/src/native_worker/machine/children_tests.rs`, `loom/src/native_worker/acp/children_tests.rs` and `loom/src/tokens/children_tests.rs`: each difference of form (present, `null`, absent, a field name) is the input of the fix.
6. After a Codex update, run `codex debug prompt-input -c agents.enabled=false --disable multi_agent --disable multi_agent_v2 x` (no model run): its output must not hold `multi_agent_role`.

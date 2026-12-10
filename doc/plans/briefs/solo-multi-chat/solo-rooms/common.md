# solo-rooms: shared context

Where this brief and the plan differ, the plan is right.

Every worker of the stage reads this file first. The plan's Decisions (D1 to D14) are in
`doc/plans/PLAN-solo-multi-chat.md` (`IN_PROGRESS-PLAN-solo-multi-chat.md` once the run has
started); this file repeats only what the workers build against. The plan's section "Stage
`solo-rooms`" lists what each worker builds beyond the Decisions and the named tests of the stage;
your brief repeats your part of it.

## What the stage delivers

A solo planner (`loom plan` without `--hosted`) runs a feature's chats as rooms, the way a hosted
planner does: several chats per feature, each with its own Claude session, stored in a records
store, listed, readable after they end and after a restart. Hosted behaviour does not change,
with the one exception D12 names. The web app is untouched in this stage; the next stage moves
the solo panel onto the room frames.

## Pinned interfaces

Workers build against these names from the first minute. The owner of each writes it first.

```rust
// loom/src/plan_server/records/solo.rs  (owner: L1)
pub(crate) const SOLO_DIR: &str = "solo";
/// Opens `<runtime_dir>/solo/records.sqlite` with `schema::all_parts()`. Creates `solo/` with
/// mode 0700. Refuses a `solo` entry that is a symlink or is not a directory. Never opens,
/// creates or changes `<runtime_dir>/records.sqlite`.
pub(crate) fn open(runtime_dir: &Path) -> anyhow::Result<Records>;

// loom/src/plan_server/context_solo.rs  (owner: L1; a new module declared in
// loom/src/plan_server/mod.rs, because context.rs is near the 400 line limit)
impl PlanContext {
    /// Solo only: opens the solo store and keeps it. An error on a hosted context or a second call.
    pub(crate) fn open_solo_records(&self) -> anyhow::Result<()>;
    /// The store chats live in: the hosted store on a hosted planner, the solo store on a solo one.
    pub(crate) fn chat_records(&self) -> Option<Arc<Records>>;
}

// loom/src/plan_server/collab/rooms/local.rs  (owner: L1)
/// The one author of a solo planner. Every solo chat and message is stored under this id.
pub(crate) const LOCAL_AUTHOR: &str = "local";

// loom/src/plan_server/collab/rooms/address.rs  (owner: L1)
// The third parameter is the existing `standing: Standing`; the fourth is new.
pub fn classify(text: &str, standing: Standing, role: FeatureRole, audience: Audience) -> Addressing;
pub enum Audience { People, ClaudeOnly }

// loom/src/plan_server/ws/hub.rs  (owner: L1)
/// Every registered connection, signed in or not.
pub fn connections(&self) -> Vec<ConnId>;

// loom/src/plan_session/bridge  (owner: S1)
pub enum EndCause { Holder, GraceExpired, Draining, Caller, Agent, Paused }
pub struct BridgeConfig {
    // existing fields stay
    /// Crash recovery gives each recovered session the closing write before teardown.
    /// Solo: true. Hosted: false. Replaces the `rooms.is_none()` test on the `final_write`
    /// line of `recovery.rs`. No stop reads it: `drain` already ends every live session at
    /// once in both modes.
    pub closing_write_on_recovery: bool,
    /// The permission card offers "Always allow <host>". Solo: true. Hosted: false.
    /// Replaces `view.listable &= !rooms` in `requests.rs`.
    pub standing_host_grants: bool,
}
impl Bridge {
    /// Names sessions that crash recovery tears down whatever `closing_write_on_recovery` says.
    pub fn skip_closing_write(&self, sessions: Vec<String>);
    /// Sets a pause and returns the ids of every `Authoring` session that is neither ended nor
    /// failed, one still preparing included. While it is set, `check_capacity` (which `reserve`
    /// runs under the lock that inserts a session) answers `BridgeError::Busy(reason)` for an
    /// `Authoring` start; `Pressure`, `Summary` and `FindingsSort` starts ignore it.
    pub fn pause_authoring(&self, reason: &'static str) -> Vec<String>;
    /// Clears the pause.
    pub fn resume_authoring(&self);
}
// `Bridge::enable_rooms(turn_cap)` is called in both modes.

// loom/src/plan_server/pressure  (owner: W1)
/// A pressure run is live on this planner: true from the moment a run claims its slot until it
/// ends or fails. L1's `refuse_claude` calls it.
pub(crate) fn run_active(ctx: &PlanContext) -> bool;
```

Wire, additive in this stage (`loom/src/plan_server/wire/chat.rs`, owner L1). No variant is
removed and no file under `web/` changes. Every new optional field carries
`#[serde(default, skip_serializing_if = "Option::is_none")]`, because
`wire/tests_chat.rs` serialises each parsed fixture again and compares it with the fixture:

- `ChatCommand::Send` gains `session: Option<String>`. A `send` without it is refused with
  `This message names no session.`. A `send` that names a room's session is refused with
  `Use the room's composer.` in both modes.
- `ConfirmKickoff` gains `session`, the kickoff's own session, which is never a room's;
  `SetAsideKickoff` routes by the `session` it already carries. A `confirm_kickoff` that names no
  session is refused with the text of `NO_CHAT`.
- `Withdraw`, `Permission`, `AllowSessionFetches`, `AllowFetchHost`, `AskFetchesAgain`,
  `Interrupt` and `End` carry `chat` (a room) or `session` (a session that is no room). The two
  fetch commands have neither field today: both gain `chat` and `session`. A control that names
  neither is refused with the text of `NO_CHAT` in `chat/dispatch.rs`; a control that names both
  is refused with `This command names both a chat and a session.`.
- A `start` that names a feature, or a plan that belongs to a feature, is refused with
  `Use the room's composer.` in both modes.
- A solo planner runs one session that is no room at a time: while a live `Authoring` session
  that is no room exists, a `start`, a `continue_kickoff` and a kickoff start are refused with
  `A chat outside a feature is already open. End it first.` A feature's chats do not count.
- A successful post is answered by a room frame with `room == "accepted"` and the post's
  `client_id`, never by a `result` frame; a refusal and every other command is answered by a
  `result` frame.
- A solo planner sends `ChatFrame::Room`, `ChatFrame::Session`, `ChatFrame::SessionSnapshot`,
  `ChatFrame::Result` and `ChatFrame::QueueReturned`. It never sends `ChatFrame::Snapshot` or
  `ChatFrame::Delta` again.

## Rules every worker keeps

- `Records::of(ctx)` keeps meaning the hosted store and still returns `None` on a solo planner.
  Only room and chat code reads `ctx.chat_records()`. No hosted-only feature (comments, reviews,
  inbox, people, roles, live versions) may start working on a solo planner.
- A solo connection has `conn.person == None`. Never set it: `files/save.rs` and others read a
  present person as "hosted".
- Nothing a solo planner does may write to the hosted operations log (`oplog::emit`): solo's
  standard output is the user's terminal.
- No migration and no compatibility code. A solo session that is running when the new binary
  starts is recovered by the existing crash recovery and its conversation is not converted.
- Loom drives projects in any language. Nothing here may assume a Rust or web project.
- Files stay under 400 lines and functions under 50. Several files are near the limit
  (`collab/rooms/worker.rs` 396, `chat/drafts.rs` 398, `plan_session/bridge/mod.rs` 380,
  `collab/rooms/post.rs` 377, `context.rs` 375, `chat/dispatch.rs` 374, `collab/rooms/room.rs`
  373, `chat/mod.rs` 371, `wire/chat.rs` 361): new code goes into new modules. Run
  `cargo test --manifest-path loom/Cargo.toml --test maintainability` before you report. Nobody
  edits `loom/maintainability-baseline.txt` by hand: the commit hook tightens its rows and stages
  it, and a file that grew past a limit is split.
- Every consumer of the per-session stream gets a test in each mode
  (`doc/loom/knowledge/mistakes/planner-rooms-and-reviews.md`, "A Second Publish Stream Silenced
  One Mode").
- Never remove or weaken a `require_live_profile` or `require_facility` guard you find in a test
  file (`PLAN-live-test-lane.md` adds them to single functions of the files this stage edits);
  move a guarded test to the per-session API with its guard in place.
- A struct literal has no default. Until S1, L1 and W1 have all set the two new `BridgeConfig`
  fields in their literals, a worker's own `cargo check` fails; that is expected during the wave
  and is no reason to edit another territory.
- Before you report: `cargo build --manifest-path loom/Cargo.toml`, the module filter your brief
  names, and an `rg` for every caller of each function you renamed or whose signature you changed.
- Record mistakes and decisions with `loom memory note` or `loom memory decision`, at the moment
  they happen. Never write `doc/loom/knowledge/` and never use auto-memory.
- Never run `git add`, `git commit` or any `loom stage` command. Report what you changed.

## Frozen contracts

Fourteen contracts are frozen before you start. Read them; do not edit them:

- `loom/src/plan_server/collab/rooms/tests/solo_contracts.rs` and
  `loom/src/plan_server/collab/rooms/tests/session_send_contracts.rs`, both child modules of the
  rooms test module;
- `loom/src/plan_server/records/solo_contract_tests.rs`;
- `loom/src/plan_server/launch/solo_contract_tests.rs`, a child module of `launch.rs`.

`tests/solo_contracts.rs` uses `tests/harness.rs` (`context`, `project_with_alpha`) and
`test_host.rs`: keep the signatures it calls.

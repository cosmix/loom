# L1: the sort session (lead engineer)

Read `doc/plans/briefs/findings-rethink/common.md` first: D12 and D14 are your spec; the
proposal `doc/plans/findings-rethink.md` section 4.2 describes the step. Load `loom-rust` through
`Skill(skill="loom-skills", args="loom-rust")`. You are a `loom-lead-engineer`: settle the design
below with your team of at most 3, then review and validate their work. The findings-core stage
has merged: `planning::findings::apply::{apply_sort, SubmittedBatch}`,
`planning::findings::write::{set_statuses, add_entry, apply_result_file}`, `loom plan findings
set|add`, the findings import (`plan_server/trace/findings_import.rs`) and the new ledger types exist; read them
first. Line numbers below are from the tree before this plan; locate each site with `rg` or
`loom map --outline`, never by line.

## Files you own

- `loom/src/plan_server/findings_sort/**` (new: queue, spawner, triggers, route handler, tests)
- `loom/src/plan_session/kind.rs` (`SessionKind::FindingsSort` and `SessionKind::is_background()`)
  and every `SessionKind::Summary` test the compiler does not flag, converted to
  `is_background()` (list them with `rg -n "SessionKind::Summary" loom/src`):
  - `plan_session/bridge/start.rs` (~154: a sort would otherwise replace the person's chat in
    `inner.chat`), `bridge/gate.rs` (`check_capacity` ~110-125 and `with_gate` ~183),
    `bridge/recovery.rs` (~256), `bridge/ending.rs` (~221), `bridge/publish.rs` (~148: a sort gets
    no `ChatSnapshot`), `bridge/driver.rs` (~206; the compile-forced `closing_done` arm copies the
    Summary close-on-Stop), `bridge/opening.rs` (~96 `opening_fails`)
  - `plan_session/permission.rs` (~184: a background session's permission prompt is auto-denied,
    never left waiting for a person nobody shows it to)
  - `plan_server/chat/release.rs` (~76 `chat_open`), `plan_server/chat/access.rs` (~42),
    `plan_server/chat/background/groups.rs` (~22), `plan_server/review/turn_routes.rs` (~64),
    `plan_server/commands/owner.rs` (~255: a hosted sort gets no chat side process)
  - `plan_server/summaries/rebuilds/session.rs` (~50, 143, 288: the summary scheduler ignores
    `FindingsSort` ends and never attributes a sort as a chat)
- `loom/src/plan_session/sandbox/**` and `loom/src/plan_session/guard/mod.rs` (the new kind's
  target, write lists and rules), with their tests (`tests_kinds.rs`, `tests_kinds_fixture.rs`,
  `tests_hosted.rs`, `tests_scope.rs`); `loom/tests/plan_session_confinement.rs` (one
  `#[path]` module line only) and the new `loom/tests/plan_session_confinement/findings.rs`
- `loom/src/planning/guidance/mod.rs` (`SessionGuidanceKind::FindingsSort { feature, ids, mode }`
  and its dispatch), the new `loom/src/planning/guidance/sort.rs` with the sort's brief, opening,
  display name and batch data, and new test files beside it;
  `loom/src/planning/guidance/plugin.rs` (a `skills/sort-findings/` prefix branch). Never write in
  C2's `brief.rs`, `start.rs`, `opening.rs` or W3's `guidance/tests.rs` and `tests/drafting.rs`.
- `loom/src/user_config/**`, `loom/src/fs/work_dir/config_sections/plan_config.rs`
  (`plan.findings_sort`), and the config payload consumers a new key changes:
  `loom/src/commands/status/web/config_api/**`, `web/src/api/fixtures/config.json`,
  `web/src/components/settings-model.ts` (`ROW_CAPTIONS`),
  `web/src/components/settings-plan-section.test.ts` (pins the plan rows' count and list)
- `loom/src/plan_server/routes.rs` (`install_all`: install the sort service beside
  `summaries::install` and `trace::install`), `loom/src/plan_server/services.rs` (the queue's
  `Slot`, like `set_settle_queue`), `loom/src/plan_server/mod.rs` if a module line is needed
- `loom/src/plan_server/trace/view_route.rs` (the trace-load request and attaching
  `findings_sort`) and `loom/src/plan_server/trace/mod.rs` (route registration only)
- `loom/src/plan_server/wire/trace.rs`, `wire/trace/**`, `wire/fixtures/trace.json`,
  `web/src/plan/api/schema-trace.ts`, `web/src/plan/api/fixtures/trace.json`,
  `web/src/plan/help/sample-trace.ts` (the `findings_sort` field; `help/topics.ts` parses the
  sample trace with `traceViewSchema` at import, so a required field missing there breaks help)

Read-only, frozen at the contract phase: `plan_session/bridge/sort_capacity_contract_tests.rs`,
`plan_server/findings_sort/queue_contract_tests.rs` and
`planning/guidance/findings_start_contract_tests.rs` (C2's subject, in your `mod.rs`). Add any
`#[cfg(test)] mod <name>;` line the contract session left out of `plan_session/bridge/mod.rs`,
`plan_server/findings_sort/mod.rs` and `planning/guidance/mod.rs`.

## Where things are

- Summary scheduler: `plan_server/summaries/scheduler.rs` (`SessionSpawner` trait, pure),
  `spawner.rs` `RealSpawner::start_summary` builds `StartRequest { kind: SessionKind::Summary,
  guidance, opening_origin: None, offer: None, feature: None, plan: None, extra_env }`;
  `plan_session/bridge/launch.rs` `StartRequest`; `backend.rs` and `codex_spawner.rs`
  (`runs_outside_bridge`: a codex summary never takes the bridge slot).
- Capacity: `bridge/gate.rs::check_capacity` (one Summary and one non-Summary slot; it returns Ok
  early for a non-summary start when rooms are on, so without `is_background()` a hosted sort is
  never capacity-checked). Busy text today "a summary session is running" also becomes the summary
  panel's `start_error` (`summaries/scheduler/queue.rs`).
- Sandbox: `sandbox/filesystem.rs` (`summary()` denies writes to everything but
  `docs/loom/summaries`; `authoring()` denies the docs root for hosted sessions; the allowWrite
  list for non-pressure kinds is drafts, claims and `summaries_lock`), `sandbox/permissions.rs`
  (`permission_mode`, `summary()`: read-only plus `Bash(loom plan summary *)`), `guard/mod.rs`
  (~268, the Edit-tool target per kind).
- Lock: `fs/locking.rs::plan_lock_dir()` is `/tmp/loom-plan-locks-<uid>`, outside every session's
  allowWrite. `loom plan findings set|add` take `lock_plan` in the chat's sandbox; the sort's
  result is applied by the server process (`apply_result_file`), which needs no sandbox grant.
- Batch hooks: `PlanContext::on_batch` (`plan_server/context.rs`), run by `watch.rs` after
  `project.refresh`; the initial batch is skipped. Shutdown: `ShutdownHook`, precedent
  `plan_server/trace/settle_queue.rs`. Push: `ctx.hub().broadcast(&PlanMessage::TraceChanged {
  feature })`.
- Settings: `user_config/keys.rs` (`plan.summary_backend` style `KeySpec`), `plan.rs`
  `PlanSection`, `plan_config.rs` (`deny_unknown_fields`), `plan_keys_tests.rs`.
- Models: `GuidanceModels` (`planning/guidance/models.rs`) `summary_session` (the overview
  model and effort).
- Access: `Action::TriageFindings` exists (`plan_server/hosted/access/table.rs`);
  `trace/status_route.rs::check_feature` is `pub(in crate::plan_server)` after findings-core.

## Pinned queue API

The contract `plan_server/findings_sort/queue_contract_tests.rs` is written against this; keep
every name.

```rust
pub trait SortSpawner: Send + Sync {
    /// Starts one sort session for `feature` over `ids`; returns its session id. The real one
    /// keeps the session's feature and `SubmittedBatch::of(ledger_text, ids)` for `finish`.
    fn start_sort(&self, feature: &str, ids: &[String], mode: SortMode) -> anyhow::Result<String>;
    /// Ends a running sort session (timeout or shutdown).
    fn stop(&self, session: &str);
    /// Applies the ended session's result in the server process: the real one calls
    /// `planning::findings::write::apply_result_file` with the batch kept at start.
    fn finish(&self, session: &str) -> SortFinish;
    /// A feature's sort state changed: the real one broadcasts `TraceChanged { feature }`.
    fn changed(&self, feature: &str);
}
pub enum SortFinish { NoResult, Malformed(String), Applied { applied: usize, refused: usize } }
pub enum SortSetting { Auto, Manual, Off }
pub enum SortMode { Unsorted, Recheck }
pub enum Trigger { TraceLoad, SortNow, PlanDone }
pub enum Requested { Started, Queued, Ignored, Refused(String) }
pub struct SortState { pub state: SortPhase, pub detail: Option<String>, pub unsorted: usize }
pub enum SortPhase { Idle, Queued, Running, Failed, Off, Manual }

impl SortQueue {
    pub fn new(
        spawner: Arc<dyn SortSpawner>,
        setting: Box<dyn Fn() -> SortSetting + Send + Sync>,
        unsorted: Box<dyn Fn(&str) -> Vec<String> + Send + Sync>,
        recheck: Box<dyn Fn(&str) -> Vec<String> + Send + Sync>,
        clock: Box<dyn Fn() -> Instant + Send + Sync>,
    ) -> Self;
    pub fn request(&self, feature: &str, trigger: Trigger) -> Requested;
    pub fn session_ended(&self, session: &str);
    pub fn background_slot_freed(&self);
    pub fn tick(&self);
    pub fn state(&self, feature: &str) -> SortState;
}
/// The one call every trigger goes through; the reachable check names it.
pub fn request_sort(ctx: &PlanContext, feature: &str, trigger: Trigger) -> Requested;
```

The setting is re-read at each request (as `BackendSpawner::use_codex` does), never cached.
`unsorted(feature)` is the open, unpinned entries without a current `Sorted:` hash;
`recheck(feature)` is every open, unpinned entry. `tick` runs the time limit; the real queue calls
it from a timer thread every 30 seconds. `session_ended` calls `finish` exactly once per known
session, then decides the run's next step.

## Required outcome

1. Capacity (D14): `SessionKind::FindingsSort`, `is_background()`, every site above converted;
   `check_capacity` compares `is_background()` on both sides, including the hosted early return;
   Busy text "a background session is running", and the summary scheduler still retries.
2. Queue: a project-wide FIFO of features, at most one sort running; a start that answers Busy
   stays queued and is retried on `background_slot_freed` (a bridge `subscribe` listener for
   Ended events of any background kind). A codex summary runs outside the bridge and may overlap
   a sort (common.md D14 accepts it). Each feature keeps `{phase, detail, attempt_hash, run}`,
   where `run` is the ids snapshot of the current run and the ids already sent in it:
   - A trace-load request is `Ignored` when the setting is not `auto`, when `unsorted` is empty,
     or when the hash of `unsorted` equals the hash of the last failed or partial attempt.
     `SortNow` clears that latch; a changed unsorted set clears it too.
   - `SortNow` is `Refused("sorting is off in settings (plan.findings_sort)")` when the setting is
     `off`, else Started or Queued.
   - `PlanDone` (any setting but `off`) starts a `SortMode::Recheck` run over a snapshot of
     `recheck(feature)`, and starts nothing when that is empty.
   - A run sends at most 40 ids per session, takes each next batch from its snapshot minus the ids
     already sent (a refused id is never resent in the same run), and ends when the snapshot is
     exhausted or a batch applied nothing.
   - `session_ended`: `finish(session)`; `NoResult` means `Failed` "ended without a result",
     `Malformed(e)` `Failed` "the result could not be read", `Applied { applied: 0, .. }` ends the
     run as `Failed` "N decisions were refused"; otherwise the next batch starts, and an exhausted
     run reads `Idle` when `unsorted` is empty, else `Failed` "N decisions were refused" (N summed
     over the run). The latch records the hash of `unsorted` at the run's end, so reopening the
     page never retries the same set.
   - Time limit: a sort running 20 minutes is ended through `SortSpawner::stop` and reads `Failed`
     "the sort timed out".
   - Every phase change calls `SortSpawner::changed(feature)` (the real one broadcasts
     `TraceChanged { feature }`), so a mounted page follows queued, running and failed while no
     file changes.
   - The state lives in memory: a restart forgets queued features and failed states, and
     `session_ended` ignores a session it does not know. A `ShutdownHook` stops accepting requests
     and ends a running sort.
3. Triggers:
   - Trace load: `trace_route` (`view_route.rs`) calls `request_sort(ctx, feature,
     Trigger::TraceLoad)` (import it with a `use` line; the source graph binds `use`-imported
     calls) only when the server is not read-only and the caller can `TriageFindings`, so a hosted
     viewer's page load never bills a session.
   - Sort now: `POST /api/findings/sort {feature}` in `findings_sort/route.rs`, registered in
     `findings_routes()` with `path: "/api/findings/sort"`, `role: Role::Viewer` (never
     `HolderOrTake`, which takes the authoring lease) and `access: RouteAccess::Handler`; the
     handler calls `check_feature` and requires `Action::TriageFindings`; `Refused` answers 409
     with the reason; a read-only server answers as the other findings writers do.
   - Plan done: a batch hook registered at install keeps each feature's set of Done plan slugs,
     baselined at install, and requests `PlanDone` for a feature that gains one.
   - A route-through-service test (`findings_sort/install_tests.rs`): install the service on a
     `PlanContext::for_test` project with a recording spawner, then call
     `view_route::trace_route` as an editor (one `start_sort` recorded) and as a viewer (none),
     and run the batch hook on a project update that renames a plan to `DONE-` (one Recheck start
     recorded).
4. The real spawner (`findings_sort/spawner.rs`): always a Claude bridge session, whatever
   `plan.summary_backend` says; model and effort from `GuidanceModels` `summary_session`;
   `StartRequest { kind: SessionKind::FindingsSort, feature: None, plan: None, offer: None,
   opening_origin: None, .. }`; the feature reaches the session through guidance only. It keeps
   `session -> (feature, SubmittedBatch)` from start to finish; `finish` calls
   `crate::planning::findings::write::apply_result_file(root, feature,
   <drafts>/findings-sort-<session>.json, &batch)` (fully qualified or through a `use` import, so
   the stage's reachable check binds it) and forgets the session.
5. Guidance (`planning/guidance/sort.rs`): the batch (at most 40 entries: id, text, `Where:`,
   `where_exists` computed by the server with the D2 path rules, `Source:`), existing groups (id,
   title, summary, importance only), the feature's plans with states, stage ids and `Resolves:`,
   the mode (sort or recheck), and the session-private result path
   `<runtime>/drafts/findings-sort-<session id>.json`; the session ends by writing that file once
   with the Write tool. Finding text is quoted as data. The
   skill text is W3's; you own the wiring and the guidance data. `plugin.rs`'s Authoring branch
   provisions `skills/` with a prefix; exclude `skills/sort-findings/` from it.
6. Sandbox and permissions:
   - `FindingsSort` gets its own `Target` and write-list arm: denyWrite every top-level entry of
     the project, allowWrite the default runtime list (drafts, claims, summaries lock) and nothing
     else; `permission_mode` "default"; rules: Read, Grep, Glob and the runtime rules
     (`runtime_rules`: Edit and Read on the drafts) only, no Bash; `guard/mod.rs` arm "writes only
     runtime drafts".
   - The planner server creates `plan_lock_dir()` at start (`install_all`), so a sandboxed solo
     chat never has to.
   - Solo Authoring sessions get `Bash(loom plan findings set *)`, `Bash(loom plan findings add *)`
     and `plan_lock_dir()` in allowWrite. Hosted Authoring gets neither: `authoring()` denies the
     whole docs root to a hosted session, so an "ask" rule cannot work; W3's findings skill tells a
     hosted chat to describe the change and let the person make it on the Findings page.
   - Real-sandbox proof: a new `loom/tests/plan_session_confinement/findings.rs` (declared with a
     `#[path]` line in `loom/tests/plan_session_confinement.rs`, beside `fixture` and `srt`; the
     file is at 367 lines, so the tests go in the new module) runs, under the srt translation of
     the solo Authoring sandbox, `loom plan findings set --feature alpha --ids F-1 --status
     dropped` and `loom plan findings add --feature alpha --text "x"` against a fixture ledger:
     both exit 0 and the ledger changes (the lock in `plan_lock_dir()` and the temporary sibling
     of the no-follow replace both succeed); under the hosted Authoring translation the same
     `set` fails and the ledger is byte-identical; under the FindingsSort translation a raw write
     to the ledger is refused and a write to the drafts succeeds. Like the existing tests it skips
     (printing why) where srt cannot start.
   - Update the rule-string tests, including `tests_scope.rs` (it compares the kickoff and open
     allow lists after removing only the knowledge and summary rules).
7. Wire: `findings_sort: FindingsSortView { state, detail, unsorted }` on `TraceView`
   (common.md "Pinned wire shape"). `TraceView::from(&Trace)` sets `Idle`; `view_route.rs`
   overwrites it from the queue after conversion; `trace/changed.rs` excludes it. Regenerate the
   fixture with `LOOM_WRITE_FIXTURES=1 ... trace_fixture` and `cp` it; update `sample-trace.ts`.
8. Setting: `plan.findings_sort` `auto` (default) | `manual` | `off`, project and user scope,
   modelled on `plan.summary_backend`; the new key changes the config payload, so regenerate
   `web/src/api/fixtures/config.json` with the `REGEN_FIXTURE` step that
   `config_api/tests.rs` documents, add the row caption in `settings-model.ts`, and update
   `settings-plan-section.test.ts`'s row list.
9. Failure never blocks the import, the page or a run; a partial apply keeps what applied.

## Verify

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_server::findings_sort
cargo test --manifest-path loom/Cargo.toml --lib plan_session::
cargo test --manifest-path loom/Cargo.toml --lib plan_server::summaries
cargo test --manifest-path loom/Cargo.toml --lib plan_server::trace::
cargo test --manifest-path loom/Cargo.toml --lib user_config::
cargo test --manifest-path loom/Cargo.toml --test plan_session_confinement
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
cd web && bun run test src/components src/plan/help src/plan/api
```

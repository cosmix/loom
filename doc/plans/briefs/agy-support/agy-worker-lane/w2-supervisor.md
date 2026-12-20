# W2 supervisor: provider dispatch, run home lifecycle, agy prompt

Tier: opus, effort medium. Starts after W0 returned, in parallel with W1 and W3 to W5.

## Working rules

- Read doc/plans/briefs/agy-support/common.md first; it is not repeated here.
- Edit only the files under "Files you own". Never run git, never spawn subagents, never edit
  doc/loom/knowledge, never use auto-memory. Record a mistake, a surprise or a decision the
  brief left to you at once: `loom memory note "<text>"` or `loom memory decision "<text>"`.
- Format only the files you touched: `rustfmt --edition 2021 <file>...` (never a project-wide
  format command; doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Briefs Named
  Project-Wide Commands the Subagent Guard Blocks, and the Wrong Edition (2026-12-02)").
- Keep every non-test file under 400 lines and every function under 50 lines;
  loom/maintainability-baseline.txt may never gain a row or a larger number.
- Run only the test commands this brief names, never the whole suite. Where the tree
  contradicts this brief, the tree wins: say so in your report.
- Contract files are frozen: never edit a file whose name ends in `contract_tests.rs` or
  `_contracts.rs` unless this brief lists it as yours. Make them pass.

## Goal

`loom subagents start --provider agy` admits a record whose manifest says `provider: agy`.
Make the supervisor run that record end to end: agy preflight, a private agy run home,
the agy proxy allowlist, the agy launch inside the boundary, the ACP machine (W1), and
removal of the run home once the boundary is proven released. A Codex record must run
exactly as today.

## Files you own

- loom/src/native_worker/supervisor/mod.rs (keeps the `#[cfg(test)] mod agy_contract_tests;` line the contract session's scaffold added, also after Session moves out)
- loom/src/native_worker/supervisor/session.rs (new: the `Session` struct and impl moved out
  of supervisor/mod.rs:71-251)
- loom/src/native_worker/supervisor/driver.rs (new)
- loom/src/native_worker/supervisor/io.rs, supervisor/tests_io.rs
- loom/src/native_worker/supervisor/preflight.rs, supervisor/preflight_tests.rs
- loom/src/native_worker/supervisor/agy_tests.rs (new)
- loom/src/native_worker/prompt.rs, loom/src/native_worker/prompt_tests.rs
- loom/src/native_worker/testkit/peer.rs

Read only: the files stage agy-boundary added or changed (loom/src/agy/**,
loom/src/native_worker/boundary/**), loom/src/native_worker/acp/** (W1, in progress),
supervisor/teardown.rs, supervisor/claim.rs, the frozen
loom/src/native_worker/supervisor/agy_contract_tests.rs.

## Pinned interfaces

From stage agy-boundary (merged before this stage; common.md section 4 holds every name):

```rust
crate::agy::{agy_lane, AgyLane, find_agy_path, AGY_SANDBOX_DOMAINS};
// agy_lane() -> AgyLane { Unavailable(String), Native }; starts no agy process
crate::agy::home::login_home() -> anyhow::Result<PathBuf>;
crate::agy::home::RunHome::create(login_home: &Path, run_id: &str, rules: Option<&str>)
    -> anyhow::Result<RunHome>;                    // run_id: the invocation id
RunHome::root(&self) -> &Path; RunHome::state_dir(&self) -> &Path;
RunHome::run_id(&self) -> &str; RunHome::remove(self) -> anyhow::Result<()>;
RunHome::mark_spawn_begun(&self) -> anyhow::Result<()>;
RunHome::record_boundary(&self, identity: &BoundaryIdentity) -> anyhow::Result<()>;
RunHome::finish(self, quiescence: &Quiescence) -> anyhow::Result<bool>;
crate::native_worker::supervisor::stop_unrecorded(boundary: SpawnedBoundary) -> Quiescence;
    // pub(crate) since agy-boundary; the retire path for a boundary with no recorded identity
crate::agy::launch::worker_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch;
    // args ["acp", "--dangerously-skip-permissions"], package Executable,
    // home HomeKind::Agy { run_dir: run.root() }, protected AGY_PROTECTED, extra_env AGY_ENV,
    // worktree writable
crate::native_worker::boundary::BoundarySpec { worktree: PathBuf, launch: ProviderLaunch,
    proxy_socket: PathBuf, loom_program: PathBuf, stage_cache: Option<StageCache>,
    invocation: String }
BoundarySpec::codex(worktree, codex_home, codex_program, proxy_socket, loom_program,
    stage_cache, invocation) -> BoundarySpec       // the Codex path keeps using this
crate::native_worker::supervisor::retire_recorded(process: &mut OwnedProcess,
    identity: &BoundaryIdentity) -> Quiescence     // pub(crate), teardown.rs
```

Unchanged by agy-boundary, and binding here: `preflight::preflight(&manifest) ->
Result<(PathBuf, PathBuf, PathBuf), String>` returns `(codex_home, codex_program,
loom_program)` and first calls `boundary::native_backend_qualified()` (the Codex nesting
probe), so the agy path never calls it. `SpawnedBoundary::activate(&mut self) ->
anyhow::Result<SandboxMode>` keeps its signature: on macOS it releases the bridge that starts
the provider process, on Linux it returns `Ok(SandboxMode::WorkspaceWrite)`; the agy path
calls it in the same place and ignores the mode.

From W0 (already in the tree): `Provider`, `NativeManifest::provider`, `NativeEvent::Usage`,
`testkit::agy_invocation()` and `testkit::agy_invocation_with(model, effort)`.

From W1 (in progress; write against it, it compiles when W1 returns):
`crate::native_worker::acp::{AcpConfig { cwd, model, effort, task_text, client_version },
AcpMachine::new, step, is_finished}`.

You give:

```rust
// loom/src/native_worker/prompt.rs
/// The first prompt of an agy worker: ACP has no instruction slot, so the developer
/// instructions Codex gets in thread/start go in front of the shared preamble and brief.
pub fn agy_task_text(brief_path: &Path, brief: &str) -> String; // = format!("{DEVELOPER_INSTRUCTIONS}\n\n{}", task_text(brief_path, brief))

// loom/src/native_worker/supervisor/driver.rs
pub(super) enum Driver { Codex(Machine), Agy(AcpMachine) }
impl Driver {
    pub(super) fn step(&mut self, input: Input) -> Vec<Action>;
    pub(super) fn is_finished(&self) -> bool;
}
/// "codex app-server" | "agy acp": names the provider process in log and error texts.
pub(super) fn process_name(provider: Provider) -> &'static str;

// loom/src/native_worker/testkit/peer.rs
pub(crate) const SESSION: &str = "sess-runtime";
pub(crate) struct AcpPrompt { pub(crate) updates: Vec<Vec<u8>>, pub(crate) stop_reason: &'static str }
impl ScriptedPeer {
    /// Answers initialize, session/new ({"sessionId": SESSION}), session/set_model ({}),
    /// then each session/prompt in order: its updates, THEN the answer carrying the
    /// request's id and {"stopReason", "usage": {...}} (inputTokens 15122,
    /// outputTokens 188, cachedReadTokens 17133, cachedWriteTokens 0, thoughtTokens 81).
    pub(crate) fn acp(prompts: Vec<AcpPrompt>, end: End) -> Self;
}
pub(crate) fn acp_chunk(text: &str) -> Vec<u8>;      // a session/update agent_message_chunk
pub(crate) fn acp_tool_call(id: &str) -> Vec<u8>;    // a session/update tool_call
```

`run_session<T: Transport>(dir, transport, clock: &dyn Clock, mode: SandboxMode)` keeps its
signature (supervisor/mod.rs:62-69): its callers are frozen tests. `mode` is used only for
a Codex manifest.

## Tasks

1. Move `Session` (supervisor/mod.rs:71-251) into session.rs unchanged except: the field
   `machine` becomes `driver: Driver`; `Session::new` (now in session.rs) builds
   `Driver::Codex(Machine::new(MachineConfig { .. sandbox: mode }))` for a Codex manifest
   exactly as today, and for an agy manifest `Driver::Agy(AcpMachine::new(AcpConfig { cwd:
   manifest.workspace_root, model, effort, task_text: prompt::agy_task_text(..),
   client_version }))`. The send-failure log at supervisor/mod.rs:219 names
   `process_name(manifest.provider)` ("send to codex app-server failed" stays
   byte-identical for Codex).
2. io.rs (drain_stderr, near :235-252; locate it by symbol): `drain_stderr` takes the prefix (the provider's `as_str()`) and writes
   `"<prefix>: <line>"`; Codex keeps "codex: ". Update its caller and tests_io.rs.
3. run_from_dir (supervisor/mod.rs:257-306, as stage agy-boundary left it): dispatch on
   `manifest.provider`. Codex: unchanged. Agy:
   - preflight (a new `agy_preflight(manifest) -> Result<(PathBuf, PathBuf), String>` in
     preflight.rs returning `(agy_program, loom_program)`; the agy lane check lives in
     preflight.rs, which the stage's wiring check looks at): `crate::agy::agy_lane()` must be
     `AgyLane::Native`, else `settle_unspawned(dir, &reason)` with the lane's reason; then
     `find_agy_path()` canonicalised, `boundary::loom_program::current()`, and
     `prepare_claude_dir(&manifest.workspace_root)`: the boundary binds an existing
     worktree .claude read-only, and without one an agy worker could create .claude settings
     that a later Claude session in this worktree loads;
   - run home: `RunHome::create(&login_home()?, &manifest.invocation_id,
     Some(crate::assets::AGENTS_MD_TEMPLATE))`; any error settles unspawned with
     "agy run home: <error>";
   - proxy: `proxy::start(&proxy_socket, &crate::agy::AGY_SANDBOX_DOMAINS)`, written in
     supervisor/mod.rs beside the Codex call that starts the proxy with CODEX_SANDBOX_DOMAINS
     (the stage's wiring check looks for AGY_SANDBOX_DOMAINS in that file; a helper file
     does not satisfy it);
   - spec: `BoundarySpec { worktree: manifest.workspace_root, launch:
     crate::agy::launch::worker_launch(agy_program, &run_home), proxy_socket, loom_program,
     stage_cache: Some(stage_cache), invocation }`, the same socket, loom program, stage cache
     and invocation as Codex; spawn it from this (main) thread as the Codex path does;
   - the run home is removed only when `teardown::retire_recorded` (or `stop_unrecorded`)
     returned `Quiescence::Released` (crate::native_worker::boundary::Quiescence). Put that rule in
     `pub(crate) fn finish_run_home(home: Option<RunHome>, quiescence: Quiescence) ->
     anyhow::Result<bool>` in supervisor/mod.rs: Some calls `RunHome::finish(&quiescence)`
     (Released removes the run directory, then its lease, and returns true; Unverified keeps both
     for `sweep_run_homes` and returns false), None returns false. For an agy record call
     `run_home.mark_spawn_begun()` before `boundary::spawn` (an error settles unspawned after
     `run_home.remove()`) and `run_home.record_boundary(&identity)` beside the existing
     `record_boundary(dir, &identity)` once `identity_for` succeeds (an error is handled like
     a record_boundary failure). When `identity_for` fails for an agy record, call
     `teardown::stop_unrecorded(spawned)` directly, pass its `Quiescence` to finish_run_home and
     settle with `teardown::settle_exit` as `settle_unrecorded` does (that one returns only an
     ExitCode). A spawn error for which `boundary::spawn_started(&e)` is true keeps the run home
     (drop the value without removing it); any other spawn error calls
     `run_home.finish(&Quiescence::Released)`. No preflight change for absent `.agents`,
     `.gemini` or `.codex`: the boundary creates and binds them read-only (agy-boundary w1). Thread the
     `Option<RunHome>` into `supervise_boundary` next to `keep_scratch_unless_released`
     (:338-340) and call finish_run_home( on the settle path; the frozen contract
     run-home-kept-unless-released and a wiring check pin both;
     every exit between its creation and the spawn removes it too (nothing ran in it). A
     boundary not proven empty keeps it for `sweep_run_homes`. A removal error is printed
     to stderr and does not change the outcome.
   Keep each function under 50 lines: put the agy preparation in a helper (in
   preflight.rs or a new supervisor/agy.rs you add to this list in your report).
4. supervise_boundary's comment at :318 says "Codex starts only once": make it provider
   neutral.
5. prompt.rs: add `agy_task_text` (import `DEVELOPER_INSTRUCTIONS` from
   protocol/wire.rs:1-40); prompt_tests.rs: it starts with the developer instructions and
   contains the brief path and brief; `task_text` output unchanged.
6. testkit/peer.rs: add the ACP peer above. Every new pub(crate) item there (SESSION,
   AcpPrompt, ScriptedPeer::acp, acp_chunk, acp_tool_call, and any new field of Answer)
   carries #[allow(dead_code)]: the testkit is compiled as a private #[path] copy by several
   test modules that do not call them, and clippy -D warnings is the stage's first gate. The existing `Answer` queues the answer BEFORE
   its `then` lines (:104-118); give it a flag so ACP prompt answers follow their updates.
   `through_turn_start` must behave exactly as today.
7. agy_tests.rs (declare `#[cfg(test)] mod agy_tests;` in supervisor/mod.rs; the module
   that includes the testkit declares it with `#[allow(clippy::duplicate_mod, dead_code)]`), driving
   `run_session` over `testkit::agy_invocation()` with `ScriptedPeer::acp` and
   `SteppingClock` (pattern: supervisor/tests.rs:150-300): a run that ends Succeeded stores
   the report and journals ThreadStarted with `SESSION`, TurnStarted, TurnCompleted
   "end_turn" and one Usage; a set_model error answer ends Failed; a closed peer ends
   Failed "agy acp closed its output"; a deadline (clock armed) sends session/cancel and
   then the hand-off prompt and ends TimedOut. Every agy test asserts the peer saw no
   `thread/start`. One more test, `agy_session_uses_the_manifests_non_default_pair`: it runs
   `testkit::agy_invocation_with("gemini-4-carbon", "low")` through `run_session` and finds, in
   `peer.sent`, a `session/set_model` request whose `params.modelId` is exactly
   "gemini-4-carbon-low" (neither the bare family nor the documented gemini-helium-high); the
   journalled Usage events carry model "gemini-4-carbon" and effort "low". Worker model and
   effort are not settings anywhere: they come from the start request's `--model` and `--effort`
   (StartArgs requires both), through the manifest, to this one frame.

## Traps

- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "No Test Chained a Scripted Run to
  the Final Settled Result": chain at least one agy run through `settle` and the index
  (pattern loom/src/commands/subagents/native_cli_e2e_tests.rs:21-60).
- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Sandboxed Subagents Cannot Prove
  Boundary or Socket Behaviour": do not try to launch agy or bwrap; the boundary launch
  itself is stage agy-boundary's and integration-verify's.
- doc/loom/knowledge/architecture/codex-concurrency.md, "Supervisor, Runner and Settlement"
  and "Record Store": settlement order and the record caps are unchanged.
- D4 of common.md: nothing is copied back from the run home, and the login home is never
  passed to the boundary.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::supervisor
cargo test --manifest-path loom/Cargo.toml --lib native_worker::prompt
cargo test --manifest-path loom/Cargo.toml --lib native_worker::runtime_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::handoff_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::native_cli_e2e_tests
```

## Report

Files changed (with any helper file you added), test results, and every Codex test you had
to touch (there should be none).

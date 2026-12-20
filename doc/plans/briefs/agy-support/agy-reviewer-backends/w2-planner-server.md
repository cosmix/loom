# w2-planner-server: the agy review in the planner server pressure run

Read doc/plans/briefs/agy-support/common.md first; this brief repeats nothing from it. Record
every mistake and decision with loom memory note / loom memory decision; never edit
doc/loom/knowledge. Locate before reading: loom map --outline <file>, loom map --find-all
<symbol>, loom map --impact <symbol>.

## Problem

The planner server runs the same pipeline as loom pressure through AppDriver
(loom/src/plan_server/pressure/driver.rs) with Codex as a CodexHalf beside the Claude step
(codex.rs, driver/step.rs). This worker adds an AgyHalf beside it, the wire fields the dialog and
the rail read, option validation, Stop and recovery for the agy process, and the cleanup of the
agy report.

## Files you own

- loom/src/plan_server/pressure/driver.rs, driver/step.rs, driver/live.rs, driver/claude_only.rs,
  driver/reviewers.rs (new), agy.rs (new), codex.rs (only the call shape the Reviewers type needs),
  install.rs (Tools), recover.rs, view.rs, view/tests.rs, options.rs, options/tests.rs,
  routes.rs, mod.rs, tests.rs and tests/fake.rs, tests/runs.rs, tests/routes.rs,
  tests/duties.rs, tests/stalls.rs, tests/recovery_baseline.rs, tests/authoring.rs and
  tests/agy.rs (new); never the frozen tests/baseline_contract_tests.rs or
  tests/queue_cause_contract_tests.rs. options.rs keeps its `#[cfg(test)] mod agy_contract_tests;`
  line and view.rs keeps its own: the contract session's scaffold added both next to the
  existing contract mod lines (options.rs:217); add one only if it is absent
- loom/src/plan_server/wire/pressure.rs, loom/src/plan_server/wire/tests_pressure.rs
- loom/tests/plan_handoff_contracts/drive.rs (the PressureSlots literal at line 67 only)

Read-only: loom/src/pressure/** and loom/src/commands/pressure/** (w1), loom/src/agy/** (stage
agy-boundary), web/src/plan/api/schema-pressure.ts and web/src/plan/api/fixtures/pressure-*.json
(w3 edits them to the wire below; your parity test reads them), the frozen contract files
loom/src/plan_server/pressure/options/agy_contract_tests.rs and
loom/src/plan_server/pressure/view/agy_contract_tests.rs.

## Pinned interfaces (binding; siblings write against these names)

From stage agy-boundary (pub, already in the tree when this stage starts; the producer's text is
common.md section 4 S1 and wins over this copy):

```rust
// crate::agy
pub const AGY_MODEL_HELIUM: &str;   // "gemini-helium"
pub const AGY_MODEL_NEON: &str;     // "gemini-4-neon"
pub const AGY_MODEL_CARBON: &str;   // "gemini-4-carbon"
pub const AGY_MODELS: &[&str];      // those three, that order
pub const AGY_EFFORTS: &[&str];     // low, medium, high, xhigh
pub const DEFAULT_PRESSURE_AGY_MODEL: &str;  // AGY_MODEL_CARBON
pub const DEFAULT_PRESSURE_AGY_EFFORT: &str; // "high"
pub fn agy_efforts(model: &str) -> &'static [&'static str]; // carbon: low, medium, high
pub fn resolve_agy_model(id: &str) -> Option<&'static str>;
pub fn agy_model_id(model: &str, effort: &str) -> Option<String>; // "<model>-<effort>"
#[derive(Debug, Clone, PartialEq, Eq)] pub enum AgyLane { Unavailable(String), Native } // Default: Unavailable("")
pub fn agy_lane() -> AgyLane; // starts no agy process; cheap to call
// crate::agy::print (all fields pub)
#[derive(Debug, Clone)] pub struct PrintRequest { pub prompt: String, pub model: String,
    pub effort: String, pub cwd: PathBuf, pub writable: bool,
    pub extra_env: Vec<(String, String)>, pub timeout: Duration }   // no extra_writable
pub enum PrintStatus { Success, Error }
pub struct AgyUsage { pub input_tokens, pub output_tokens, pub thinking_tokens,
    pub cache_read_tokens, pub total_tokens: u64 }
pub struct PrintOutcome { pub status: PrintStatus, pub response: String, pub usage: AgyUsage,
    pub finished_reason: Option<String>, pub error: Option<String>, pub duration_secs: f64 }
#[derive(Debug, Clone, Default)] pub struct PrintStop; // Send + Sync; clones share one state; one handle per run
impl PrintStop { pub fn new() -> PrintStop; pub fn from_flag(flag: Arc<AtomicBool>) -> PrintStop;
    pub fn stop(&self); pub fn is_stopped(&self) -> bool;
    pub fn stop_and_wait(&self, limit: Duration) -> bool; } // true: the owner finished teardown (or nothing ran)
#[derive(Debug)] pub enum AgyRunEnd<T> { Exited(anyhow::Result<T>), TimedOut { after: Duration }, Stopped }
pub type PrintEnd = AgyRunEnd<PrintOutcome>;
pub fn spawn_print(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<PrintRun>; // a free function
pub struct PrintRun; // Send: is_finished(&self) -> bool, stopper(&self) -> PrintStop, wait(self) -> PrintEnd
pub const AGY_PROMPT_MAX_BYTES: usize; // 180_000
pub const AGY_NOT_SIGNED_IN: &str;
```

PrintRun rules (common.md section 4, "Owner rule"): spawn_print starts one owner thread per run.
That thread spawns the boundary, watches the deadline (now + request.timeout) and the PrintStop
every 50 ms, tears down and is the only code that signals or reaps the boundary. The deadline
and a stop act whether or not any caller polls or waits. A consumer creates the run's PrintStop,
registers a clone where its stop path can reach it, and only then calls spawn_print; a stop
before the spawn gives a run whose wait is Stopped, and a stop after the end is a no-op. Refusals
(not signed in, sandbox, prompt too large) are the Err of spawn_print on the calling thread.
There is no pid() and no cancel(): nothing in this stage signals a process or a process group,
so crate::process::signal_group_id and the private crate::process::owned are never named here.
A TimedOut or Stopped end is never an Exited error.

agy usage: cache_read_tokens is part of input_tokens; thinking_tokens is part of output_tokens.

From worker w1-pipeline-and-terminal (loom/src/pressure and loom/src/cli/types_pressure.rs):

```rust
// loom/src/pressure/mod.rs
pub struct PressureResult { pub verdict: StepVerdict, pub codex_model_used: Option<String>,
    pub agy_model_used: Option<String> }           // agy id "<model>-<effort>", None when no review
pub trait PressureDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()>;   // as today
    fn run_pressure(&mut self, round: u32, claude: &str, codex: Option<&str>, agy: Option<&str>)
        -> Result<PressureResult>;                 // agy: the plan invocation, Some when agy reviews
    fn run_address(&mut self, round: u32, slash: &str) -> Result<StepVerdict>;
    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict>;
}
pub struct PipelineInput<'a> { /* existing fields */ pub agy_report: &'a Path, pub agy: bool }
// loom/src/pressure/steps.rs
Step::Pressure { claude: String, codex: Option<String>, agy: Option<String> }
pub fn plan_steps(rounds: u32, invocation: &str, report: &Path, agy_report: &Path,
    codex: bool, agy: bool) -> Vec<Step>;
// loom/src/pressure/paths.rs
pub fn agy_report_path(fs_path: &Path) -> PathBuf; // agy-<plan file name> beside the plan
// loom/src/pressure/record.rs: RecordLine gains
pub agy_models: Vec<String>, pub agy_missing_rounds: Vec<u32>, pub agy: bool
// loom/src/pressure/models.rs: PressureModels gains
pub agy: String, pub agy_effort: String
// loom/src/cli/types_pressure.rs: PressureModelFlags gains
pub agy_model: Option<String>, pub agy_effort: Option<String>   // --agy-model, --agy-effort
// loom/src/pressure/agy_review.rs (new)
pub(crate) fn agy_review_prompt(invocation: &str) -> String;
pub(crate) fn agy_review_request(repo_root: &Path, invocation: &str, model: &str, effort: &str,
    timeout: Duration) -> PrintRequest;           // writable false, extra_env empty, cwd repo_root
pub(crate) fn agy_model_label(model: &str, effort: &str) -> anyhow::Result<String>;
    // Ok(agy id); Err "agy effort <e> is not offered by <model>; it offers <list>"
pub(crate) fn agy_plan_visible(repo_root: &Path, plan: &Path) -> Result<(), String>;
    // Ok when the canonical plan path lies inside the canonical repo_root; else Err(reason)
pub(crate) enum AgyReview { Written, Empty, Failed(String), Stopped }
pub(crate) fn settle_agy_review(end: &PrintEnd, report: &Path) -> anyhow::Result<AgyReview>;
    // writes the report only for Exited(Ok(Success with text)); Stopped writes nothing
pub(crate) trait AgyProcess: Send {
    fn is_finished(&self) -> bool;
    fn wait(self: Box<Self>) -> PrintEnd;
}
pub(crate) type AgySpawn = fn(&PrintRequest, &PrintStop) -> anyhow::Result<Box<dyn AgyProcess>>;
pub(crate) fn spawn_print_run(request: &PrintRequest, stop: &PrintStop)
    -> anyhow::Result<Box<dyn AgyProcess>>;       // boxes crate::agy::print::spawn_print
// loom/src/pressure/agy_env.rs (new): where loom pressure and loom ask read the host
pub(crate) fn agy_lane() -> AgyLane;                       // crate::agy::agy_lane
pub(crate) fn agy_spawn() -> AgySpawn;                     // spawn_print_run
pub(crate) fn codex_availability() -> CodexAvailability;   // CodexAvailability::detect
// #[cfg(test)] loom/src/pressure/agy_env/test_support.rs (new; w5 uses it too)
pub(crate) fn install(lane: fn() -> AgyLane, spawn: AgySpawn,
    codex: fn() -> CodexAvailability) -> Installed;        // thread-local override; Drop restores
pub(crate) fn native() -> AgyLane;                         // AgyLane::Native
pub(crate) fn no_codex() -> CodexAvailability;             // Missing(MissingCodex::Binary)
pub(crate) fn recording_spawn(request: &PrintRequest, stop: &PrintStop)
    -> anyhow::Result<Box<dyn AgyProcess>>;                // see What to build 13
pub(crate) fn run_in_child(test: &str, envs: &[(&str, &OsStr)], cwd: &Path) -> std::process::Output;
pub(crate) const CASE_ENV: &str;                           // "LOOM_TEST_AGY_CASE": set in a child
```

From worker w2-planner-server (loom/src/plan_server/wire/pressure.rs; serde snake_case as today):

```rust
pub enum PressureStepKind { ClaudePressure, Codex, Agy, ClaudeAddress }   // wire "agy"
pub enum AgyState { Running, ReviewWritten, NoReview, Failed }
pub struct AgyStatus { pub model: String, pub state: AgyState,
    pub report_path: Option<String>, pub error: Option<String> }
// PressureStepView gains, after codex:     pub agy: Option<AgyStatus>
// PressureSlots gains, after codex_effort:  pub agy_model: String, pub agy_effort: String
// PressureOptions gains, after codex_missing: pub agy_missing: Option<String>
//                 and after codex_efforts:  pub agy_models: Vec<String>,
//                                           pub agy_efforts: BTreeMap<String, Vec<String>> // model -> efforts
// PressureRunView gains, after codex:       pub agy: bool
```

From worker w4-config-keys (loom/src/user_config, loom/src/fs/work_dir/config_sections):

```rust
impl UserConfig { pub fn pressure_agy_model(&self) -> &str; pub fn pressure_agy_effort(&self) -> &str; }
impl PressureConfig { pub fn agy_model(&self) -> Option<&str>; pub fn agy_effort(&self) -> Option<&str>; }
// keys pressure.agy_model (Enum AGY_MODELS, default gemini-4-carbon),
//      pressure.agy_effort (Enum AGY_EFFORTS, default high); the only agy settings of loom pressure
```

## Order

w1 changes the pipeline types at the same time. Write against the names above; when cargo check
reports errors only inside loom/src/pressure or loom/src/commands/pressure, w1 is not done yet:
keep writing your own files and build again later.

## What to build

1. Wire (wire/pressure.rs): the fields and types pinned above, serde as the file does today, doc
   comments in its style. agy_efforts maps each of crate::agy::AGY_MODELS to
   crate::agy::agy_efforts(model).
2. Tools (install.rs:32): add agy_lane: fn() -> crate::agy::AgyLane (standard:
   crate::agy::agy_lane) and agy_spawn: crate::pressure::agy_review::AgySpawn (standard:
   spawn_print_run) and agy_sweep: fn() -> anyhow::Result<usize> (standard:
   crate::agy::home::sweep_run_homes). The production Tools value in install.rs is where
   agy_spawn gets spawn_print_run, so the planner's production path reaches the print runner
   from there (the terminal path reaches it from commands/pressure/mod.rs execute). Tests set
   all three, so no test ever reaches a real agy or the operator's loom user directory.
3. Options (options.rs): options_for gains the lane; agy_missing is the Unavailable reason or
   None; default_slots fills agy_model and agy_effort from PressureModels (w1), and falls back
   to DEFAULT_PRESSURE_AGY_MODEL and DEFAULT_PRESSURE_AGY_EFFORT when the configured pair fails
   agy_efforts (a configured agy_effort of xhigh with the carbon default is such a pair);
   validate_slots (signature unchanged) also requires agy_model in AGY_MODELS and agy_effort in
   agy_efforts(agy_model), else "invalid_model". validate_start takes the lane the route
   already reads (routes.rs:80-96): when the lane is not Native it replaces agy_model and
   agy_effort with the two defaults before calling validate_slots, so a configured pair that
   suits no model cannot block a Claude-only or Codex-only start on a machine without agy.
   options() reads the lane from the installed runs' Tools when present, else
   crate::agy::agy_lane(). When the lane is Native, agy_missing is still set (reason from
   crate::pressure::agy_review::agy_plan_visible(ctx.root(), <the plans shelf
   ctx.root().join(docs_root.plans())>)) if the shelf resolves outside the repository, so the
   dialog shows a specific reason instead of an Agy row that would never review.
4. Start (routes.rs:80-96): agy_lane_native = matches!((tools.agy_lane)(), AgyLane::Native);
   pass it to accept (driver.rs:195) beside codex_path. accept, once `resolve(&ctx,
   &start.plan)?` has the plan, sets agy = agy_lane_native &&
   agy_plan_visible(ctx.root(), &plan.fs_path).is_ok(); a Native lane with a plan that resolves
   outside the repository (an absolute path or a link out of it, loom/src/pressure/paths.rs:36-45)
   logs tracing::warn!(plan, reason, "agy review skipped") and runs without agy, as the terminal
   does with its "agy review skipped:" line; the grant is never widened. RunEnv gains agy: bool;
   RunView::new gains agy; execute (driver.rs:284) fills PipelineInput.agy and agy_report =
   agy_report_path(&plan.fs_path).
5. AppDriver::run_pressure (driver.rs:329): neither reviewer calls claude_only_step; otherwise
   pressure_step(round, codex: Option<(&str, &Path)>, agy: Option<&str>). In driver/step.rs replace
   the CodexHalf argument of wait_claude (line 205) with a Reviewers value from the new
   driver/reviewers.rs: Reviewers { codex: Option<CodexHalf>, agy: Option<AgyHalf> } with start,
   poll, finish (Codex first, then agy; the first Stop verdict wins; both model ids returned in
   one PressureResult) and abandon (both). A start error of either half ends the Claude step
   Stopped and returns Stop for "round <r> Codex" or "round <r> Agy", abandoning a half already
   started.
6. AgyHalf (agy.rs; mirror codex.rs lines 100-140 and 232-245 for the view calls only): start
   creates the run's PrintStop, registers it with Live (Live::set_agy(stop.clone())) BEFORE it
   calls Tools.agy_spawn(&request, &stop), builds the request with agy_review_request(repo root,
   plan invocation, model, effort, step timeout), keeps the Box<dyn AgyProcess> and publishes
   begin_agy. There is no ProcessIdentity and no record_child for agy: the boundary's lease and
   the sweep cover a crash. A spawn error (a refusal included) clears Live's stop and is the
   start error. finish: while the process has not finished, show agy_alone, poll
   is_finished() every 500 ms, and on stopping() call stop.stop_and_wait(Duration::from_secs(10))
   and return a Stop; then wait() and settle_agy_review(&end, report), the same function the
   terminal driver calls (write no second copy of the settle rule): Written publishes
   finish_agy ReviewWritten (report_path shown repo-relative as codex.rs Report::of does),
   Empty NoReview, Failed Failed with the error (a TimedOut end reads "agy did not finish
   within <n> s"), Stopped returns a Stop for "round <r> Agy" with no failure line; then clear
   Live's stop; the agy id is returned only for Written. A failed review never stops the run.
   The deadline needs no code here: the run's owner thread ends the review at the request
   timeout while Claude is still in the foreground. abandon: stop_and_wait(10 s), wait, publish
   the step Stopped.
7. Live and teardown (driver/live.rs): Live gains agy: Option<PrintStop> with set_agy and
   clear_agy. teardown (line 175) clones the PrintStop out of the Live lock and, outside the
   lock, calls recover::stop_agy(&stop); in recover.rs add pub(super) fn stop_agy(stop:
   &PrintStop) -> bool: stop.stop_and_wait(Duration::from_secs(10)), warning when it returns
   false. The Codex lines of recover.rs stay byte-identical. The Stop route and server shutdown
   both reach teardown, so both reach the PrintStop. interrupted_runs (line 66) deletes the agy
   report too (delete_report, line 89, removes both paths) and calls (tools.agy_sweep)() with an
   error logged, never returned: the lease names the boundary and nothing signals a pid.
   codex_still_running and the configuration baseline stay Codex-only: agy runs with a
   read-only worktree.
8. View (view.rs): begin_agy(round, model_label, effort), agy_alone(), finish_agy(round, state,
   AgyStatus); end() turns a Running agy status into NoReview as it does for Codex (line 158).
   skip_address keeps its shape.

## Traps

- doc/loom/knowledge/architecture/planning-document-model.md, "One Pipeline, Two Drivers".
- Codex children are signalled only through a verified ProcessIdentity (recover.rs:36-62), and that
  path stays as it is. Nothing in this worker signals a pid or a process group for agy: Stop,
  abandon and server shutdown call stop_and_wait on the run's PrintStop and the owner thread of
  the run (crate::agy::print) retires the boundary, macOS session cleanup included.
- Stop arrives on another thread (install.rs stop, live.rs teardown); every Live lock is held for
  one short step, as today: clone the PrintStop out, then call stop_and_wait outside the lock.
  The PrintStop is Send + Sync and the only agy object another thread touches. The
  Box<dyn AgyProcess> stays with the run's driver thread, which alone calls is_finished and wait;
  the Stop thread never calls wait. Register the stop with Live before Tools.agy_spawn, so a Stop
  that lands during the spawn is seen by the owner.
- doc/loom/knowledge/mistakes/completion-runner-blocks.md, "A Pressure Run Waited Forever on a
  Session That Had Nothing to Do": the pipeline gates /address; the driver never starts one
  itself.

## INTEGRITY (existing tests you must edit, and why)

- wire/tests_pressure.rs: enum_values_are_in_schema gains Agy and AgyState; the fixtures gain
  the new keys (w3).
- options/tests.rs:36 slots(), tests/fake.rs, tests/runs.rs and the other tests/ files: struct
  literals and accept/RunView::new calls gain the agy arguments; Tools literals gain the three
  fields (agy_lane, agy_spawn, agy_sweep) with a lane that returns Unavailable unless the test is
  about agy.
- loom/tests/plan_handoff_contracts/drive.rs:67: PressureSlots gains agy_model and agy_effort.

## Tests to add

All in loom/src/plan_server/pressure/tests/agy.rs unless a file is named. Fakes implement
AgyProcess with the owner thread's semantics: wait returns TimedOut after the fake's own
deadline, Stopped once its PrintStop is stopped, else the scripted outcome.
- A run with a fake AgySpawn that answers Success: the report file exists before /address runs,
  the step view shows review_written, the record names the agy id.
- A fake that answers Error: the run continues, the agy step is failed with the error, /address
  still runs when Codex wrote a review and is skipped when neither did.
- agy_stop_reaches_the_registered_print_stop: Stop during the agy wait; the fake's PrintStop is
  stopped through teardown, the run ends stopped, no agy report remains, and no pid or group was
  signalled (the test names no ProcessIdentity and starts no stand-in child for agy).
- server_shutdown_stops_a_live_agy_review: the shutdown path reaches the same PrintStop.
- agy_stop_at_registration_never_starts_the_review: a Stop that lands after Live::set_agy and
  before the spawn gives a fake whose wait is Stopped; the run ends stopped and no report is
  written.
- agy_stop_after_completion_changes_nothing: Stop once the fake has finished and its report is
  written does not remove or rewrite the report before the run's own cleanup.
- agy_deadline_ends_the_review_while_claude_is_still_busy: the fake never finishes with a 1 s
  timeout, the fake Claude step blocks 2 s; when the Claude step returns, the agy status is
  failed with "agy did not finish within 1 s" and the run continues. A TimedOut end and a
  Stopped end give distinct view states (Failed with the text versus a Stop verdict).
- interrupted_runs deletes both report files and calls the injected agy_sweep once.
- Codex-only behaviour is unchanged: the existing Codex stand-in tests in tests/duties.rs
  (near lines 255-300, which use crate::test_stand_in after `require_orphan_signals!()`) keep
  passing, and the stage's integration stand_in_signal_guard criterion
  (`cargo test --manifest-path loom/Cargo.toml --test integration -- binary_spawn_guard stand_in_signal_guard`)
  must pass.
- options: carbon with xhigh is invalid_model; agy_missing carries the lane reason; with the
  lane Unavailable and agy_effort configured as xhigh, a start is accepted (validate_start
  uses the defaults then); a plans shelf that is a symlink out of the repository makes
  agy_missing carry "is outside the repository" while the lane is Native.
- start with a symlinked plan that resolves outside the repository: the run is accepted, its
  view has agy false and the AgySpawn is never called (tests/agy.rs).

## Size notes

step.rs is 382 lines and codex.rs 388: the new logic goes to agy.rs and driver/reviewers.rs, and
step.rs must not grow. view.rs is 298, driver.rs 348. tests/fake.rs is 418 lines (a test file,
no cap) but put agy fakes in a new tests/agy.rs.

## Check before reporting

```bash
rustfmt --edition 2021 --check <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure
cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::tests_pressure
cargo test --manifest-path loom/Cargo.toml --test plan_handoff_contracts
```

## Report

Files changed; how Stop and shutdown reach a running agy review (the PrintStop path); whether codex.rs needed changes and which;
every place the tree differed from this brief.

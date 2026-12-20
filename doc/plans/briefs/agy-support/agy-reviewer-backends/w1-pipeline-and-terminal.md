# w1-pipeline-and-terminal: agy as a second reviewer in the pressure pipeline and loom pressure

Read doc/plans/briefs/agy-support/common.md first; this brief repeats nothing from it. Record
every mistake and decision with loom memory note / loom memory decision; never edit
doc/loom/knowledge. Locate before reading: loom map --outline <file>, loom map --find-all
<symbol>, loom map --impact <symbol>.

## Problem

loom pressure runs Claude /pressure with Codex $pressure beside it, then Claude /address when a
review exists. This worker adds agy as a second, independent reviewer: it runs beside Claude in
the same round, read-only, and loom (never agy) writes its answer to agy-<plan file name> beside
the plan. /address folds in whichever reviews exist. The shared pipeline (loom/src/pressure) is
also used by the planner server (worker w2), so its types change first.

## Files you own

- loom/src/pressure/mod.rs, steps.rs, record.rs, paths.rs, models.rs, tests.rs,
  record/tests.rs, fallback_contract_tests.rs (call-list edit, see INTEGRITY below)
- loom/src/pressure/agy_review.rs (new), loom/src/pressure/agy_review.md (new prompt text)
- loom/src/pressure/agy_env.rs (new) and loom/src/pressure/agy_env/test_support.rs (new, test
  only): the one place the agy lane, the agy spawn function and the Codex lookup are read by
  loom pressure and loom ask, and the test seam over them
- loom/src/cli/types_pressure.rs
- loom/src/cli/types.rs (one line: the Pressure variant's doc comment)
- loom/src/commands/pressure/** (mod.rs, terminal.rs, dry_run.rs, paths.rs, spawn.rs, tests.rs,
  terminal_tests.rs, fallback_contract_tests.rs, agy.rs new, agy_tests.rs new,
  dispatch_tests.rs new)
- commands/address.md
- loom/tests/pressure_pipeline_contracts.rs, loom/tests/pressure_pipeline_contracts/support.rs,
  loom/tests/pressure_gate_policy_contracts.rs
- loom/src/planning/tests/pressure_tests.rs (the RecordLine literal at line 57 only)

Read-only: loom/src/agy/** (stage agy-boundary), loom/src/plan_server/pressure/** (w2),
loom/src/user_config/** (w4), codex/skills/pressure/SKILL.md, commands/pressure.md, the contract
file loom/src/pressure/agy_contract_tests.rs (frozen; never edit it).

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
pub(crate) fn dispatch_and_exit(argv: &[&str]) -> !;       // child side: Cli::try_parse_from(argv), then
    // crate::cli::dispatch(cli.command); exit 0 on Ok, print the error with {:#} to stderr and exit 1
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

1. Land the shared types first and keep the crate compiling: PressureResult.agy_model_used, the
   run_pressure signature, PipelineInput.agy_report and .agy, Step::Pressure.agy, plan_steps,
   RecordLine fields, PressureModels fields, PressureModelFlags fields, agy_report_path, the
   agy_review.rs signatures (AgyProcess, AgySpawn, spawn_print_run, AgyReview, settle_agy_review,
   agy_plan_visible) and agy_env.rs with agy_env/test_support.rs (w5 compiles against them). Fix
   every literal and call site in your files (cargo check --manifest-path loom/Cargo.toml). w2
   compiles against these names while you work; errors in loom/src/plan_server are w2's, errors
   from missing UserConfig::pressure_agy_model or PressureConfig::agy_model are w4's and close
   when w4 returns.
2. Pipeline behaviour, the record line, agy_review.rs, the prompt text.
3. The terminal driver, the dry run, address.md, tests.

## What to build

1. Report paths. paths.rs:80 codex_report_path: add agy_report_path the same way with prefix
   "agy-". steps.rs plan_steps: each round pushes DeleteReport(report) then
   DeleteReport(agy_report), then Pressure{claude "/pressure <inv>", codex Some("$pressure <inv>")
   when codex, agy Some(<inv>) when agy}, then Address("/address <inv>") when codex or agy; at the
   end Record, DeleteReport(report), DeleteReport(agy_report). Both reports are deleted every
   round even when a reviewer is off: a stale agy- file from an earlier run must never reach
   /address.
2. mod.rs run_step (lines 140-169): at Step::Address compute codex_present = input.codex &&
   review_present(input.report) and agy_present = input.agy && review_present(input.agy_report);
   a reviewer that took part and wrote nothing adds the round to its own missing list
   (RoundResults gains agy_models: Vec<String>, agy_missing_rounds: Vec<u32>); run_address when
   either is present, else address_skipped. Push result.agy_model_used (or "") into agy_models
   per round when input.agy, as codex_models is filled today. write_record (lines 200-218) fills
   the new fields.
   Cleanup must attempt every report delete (loom/src/pressure/mod.rs:99-120 returns from the
   first post-Record delete today, so a second delete step would never run):
   - Add a private fn delete_reports(driver: &mut dyn PressureDriver, input: &PipelineInput<'_>)
     -> Result<()>: delete input.report, then input.agy_report, always both, return the first
     error (let first = driver.delete_report(input.report); let second =
     driver.delete_report(input.agy_report); first.and(second)).
   - The Err arm of run_pipeline calls delete_reports, logs a cleanup error with tracing::warn!
     and returns the step's own error. The Stop arm calls delete_reports and returns its error
     with ?, else the Stopped outcome. Both arms delete both reports even when agy is off.
   - After Record, the DeleteReport arm (the `Step::DeleteReport(report) if
     record_result.is_some()` arm) no longer returns. It calls driver.delete_report(&report),
     keeps the first error in a local Option<anyhow::Error> (cleanup.get_or_insert(error)) and
     continues the loop. After the loop: Some(Ok(outcome)) returns the first cleanup error if
     any, else the outcome; Some(Err(error)) logs a cleanup error and returns the record error
     (the record error stays primary); None keeps the bail "pressure pipeline did not contain
     final report cleanup".
3. record.rs render (lines 44-79). Neither reviewer: the existing Claude-only line, byte for
   byte. Otherwise head "- <date>: Claude <m>", then ", Codex <models>" when codex, then
   ", Agy <models>" when agy (the same collapse rule: one value when every round agrees, else
   joined with " / ", an empty entry reads "unknown"; extract one private helper for both), then
   "; <n> round(s), <outcome>". Outcome: "review addressed" when no list has a round, else the
   parts "Codex review missing in round <r, ..>" and "Agy review missing in round <r, ..>" that
   apply, in that order, joined with " and ". Codex-only lines stay byte-identical to today.
4. models.rs PressureModels::resolve (line 47): agy from flags.agy_model, project.agy_model(),
   user.pressure_agy_model(); agy_effort the same, through the existing slot helper (line 37).
   cli/types_pressure.rs: --agy-model with clap::builder::PossibleValuesParser over
   crate::agy::AGY_MODELS and --agy-effort over crate::agy::AGY_EFFORTS, help texts in the style
   of lines 78-84 ("Agy model for the agy review (default: gemini-4-carbon, or
   pressure.agy_model)"); after_help (line 46) also says the agy review is skipped when agy is
   unavailable. The pair is checked at run start, never at parse time. These two keys and two
   flags are the only agy settings of loom pressure; there is no ask key (w5).
5. agy_review.md: adapt codex/skills/pressure/SKILL.md for a model that cannot write files: no
   frontmatter, the plan path as {{PLAN}}, "reply with the whole review as your answer; loom saves
   it", "do not edit the plan or any file". Keep the numbered review questions word for word
   (loom/tests/pressure_gate_policy_contracts.rs compares them across files).
6. agy_review.rs: include_str!("agy_review.md"); agy_review_prompt replaces {{PLAN}};
   agy_review_request sets writable false, extra_env empty, cwd repo_root;
   agy_model_label wraps crate::agy::agy_model_id with the error text pinned above;
   settle_agy_review(end: &PrintEnd, report): Exited(Ok(outcome)) with PrintStatus::Success and a
   response with a non-whitespace byte writes the response to the report (temp file in the same
   directory then rename) and returns Written; Success with a blank response returns Empty and
   writes nothing; PrintStatus::Error returns Failed(error, else finished_reason, else "agy
   reported an error"); Exited(Err(e)) returns Failed(format!("{e:#}")); TimedOut { after }
   returns Failed(format!("agy did not finish within {} s", after.as_secs())); Stopped returns
   Stopped (no file, no failure line). Only a failed write is Err. AgyProcess is implemented for
   crate::agy::print::PrintRun by delegation (is_finished, wait); spawn_print_run boxes
   spawn_print. Declare the modules agy_review and agy_env in mod.rs. The contract module line
   `#[cfg(test)] mod agy_contract_tests;` was added by the contract session's scaffold: keep it
   and add it only if it is absent (a second declaration is E0428).
7. Terminal (commands/pressure/mod.rs execute, terminal.rs, new agy.rs). execute: first
   agy_model_label(models.agy, models.agy_effort) is validated, before the lane check, so a
   label error fails the run (the dry run included) whatever the lane verdict. Then the agy
   decision, in this order, made once and shared by the dry run and the live run (a small
   enum AgyPlan { Run { label }, Skip(reason) } in agy.rs): agy_env::agy_lane() Unavailable(reason)
   gives Skip(reason); agy_plan_visible(repo_root, resolved.fs_path) Err(reason) gives
   Skip(reason) (see 12); otherwise Run. A skip prints "agy review skipped: <reason>" the way
   codex_notice does, in the live run and in the dry run's header, and the run goes on without
   agy. TerminalDriver gains agy: Option<AgyReviewer> holding the model, effort, label, step
   timeout (crate::pressure::models::resolve_step_timeout), report path, an AgySpawn (production:
   agy_env::agy_spawn(); tests: a fake) and the AgyStopSlot below. run_pressure with agy Some:
   1. create the review's PrintStop, store a clone in the AgyStopSlot, and only then call the
      AgySpawn with (&request, &stop) (a spawn error, including a refusal, is
      StepVerdict::Stop for step "round <r> Agy" with the error text); this happens before the
      foreground Claude starts;
   2. run Claude in the foreground. Nothing polls agy meanwhile: its owner thread enforces the
      deadline, so the review ends at its deadline whether or not this thread is waiting;
   3. when Claude stops or fails: stop.stop_and_wait(Duration::from_secs(10)) on the agy run's
      PrintStop, then wait for it (the wait is immediate after a stop) before returning;
   4. otherwise wait with the spinner the Codex wait uses (poll is_finished every 100 ms), call
      wait() and settle_agy_review(&end, report), and print one line: "agy review: <path>" for
      Written, "! round <r>: agy wrote no review" for Empty, "! round <r>: agy review failed:
      <reason>" for Failed, and for Stopped the verdict StepVerdict::Stop for step "round <r>
      Agy" with the reason "agy review was stopped".
   address_skipped prints "! round <r>: no reviewer wrote a review; /address skipped".
8. Ctrl-C. retire_on_signal (terminal.rs:41-48) gains the slot:
   retire_on_signal(retirement, agy: AgyStopSlot, notice). The slot is
   pub(super) type AgyStopSlot = Arc<Mutex<Option<PrintStop>>> (agy.rs), shared by the
   TerminalDriver and the handler, and agy.rs holds pub(super) fn stop_agy(slot: &AgyStopSlot,
   limit: Duration) -> bool: clone the PrintStop out of the lock (never hold the lock across the
   wait) and call stop_and_wait(limit); true when nothing is registered. The handler calls
   stop_agy(&slot, Duration::from_secs(10)), then retires Codex, prints the notice and exits 130
   as today. No ProcessIdentity, no process_start_time, no signal_group_id and no
   crate::process::owned path appears on the agy path: only the run's owner thread signals the
   boundary, and its teardown includes the macOS session cleanup that a bare group signal would
   skip (loom/src/native_worker/supervisor/teardown.rs:197-208). The slot is never cleared: a
   stop after the end is a no-op, and each round replaces the stored handle. The one remaining
   existing call site, terminal_tests.rs:171 await_signal_with_codex_running, passes
   AgyStopSlot::default().
9. Dry run (dry_run.rs): models_line adds "  agy=<label>" or "  agy=not available"; push_step
   matches the new Step::Pressure field and prints one line for the agy review (model label,
   "read-only", the report path); header names the agy report and, for a skipped agy, the
   "agy review skipped: <reason>" line. The header (mod.rs print_run_header) says which
   reviewers run.
10. cli/types.rs: the Pressure variant's doc line (`/// Pressure-test a plan with alternating
   Claude and Codex review rounds`) names agy as well, still on one line: "Pressure-test a plan
   with Claude, Codex and agy review rounds".
11. commands/address.md line 6: the reviews are codex-<basename of $1> and agy-<basename of $1>
   in the plan's directory; read whichever exist. Line 8: stop only when neither exists; keep
   "An empty review file counts as missing." and the completion sentence as they are.
12. External plan. resolve_plan_path (pressure/paths.rs:36-45,65-76) accepts an absolute path
   and canonicalizes it, so a plan outside the repository (or a link in the repository that
   points out of it) keeps an absolute invocation, and agy, whose worktree is the repository
   read-only, cannot open it; its "I cannot open the file" answer would count as Written.
   agy_plan_visible(repo_root, plan) canonicalizes both paths and returns Ok when the plan lies
   inside the repository root, else Err(format!("the plan {} is outside the repository {}; agy
   can read only the repository", plan.display(), repo_root.display())); a path that cannot be
   canonicalized is Err("cannot resolve the plan path <p>: <error>"). The grant is never widened:
   there is no extra grant to add (PrintRequest has none), the request keeps cwd repo_root and
   writable false, and a skipped run never calls the AgySpawn. The Claude and Codex reviews of an
   external plan run as before.
13. Test seam and dispatch tests. agy_env.rs holds the production values; under #[cfg(test)]
   each function first consults a thread-local installed by test_support::install (restored when
   the returned Installed drops). test_support also holds: recording_spawn, which appends
   "model=<m>\neffort=<e>\nwritable=<b>\ncwd=<p>\ncwd_entries=<n>\nprompt_has_plan=<b>\n--\n"
   for each request to the file named by env LOOM_TEST_AGY_CAPTURE (n counts the entries of the
   cwd at spawn time; prompt_has_plan is whether the prompt names the plan in env
   LOOM_TEST_AGY_PLAN, when set), and returns a process that is already finished with a Success
   outcome whose response is env LOOM_TEST_AGY_ANSWER (default "1. a finding"); run_in_child,
   which re-executes std::env::current_exe() with `--exact <test path> --nocapture`, the given
   environment and current directory, and returns its Output. The ctrlc crate allows one handler
   per process and loom pressure and loom ask each install one, so a dispatch test never runs
   its command in the test process: the same test function checks agy_env::test_support::CASE_ENV
   first (the pattern of a_termination_signal_retires_codex_and_exits_130 in terminal_tests.rs):
   in the child it installs the seam (native lane, recording_spawn, no_codex) and calls
   dispatch_and_exit(argv), which parses a crate::cli::types::Cli with Cli::try_parse_from (the
   pattern of loom/src/cli/dispatch_stage.rs:173-185), runs `crate::cli::dispatch(cli.command)`
   and exits; in the parent it builds the temporary repository, calls run_in_child and asserts on
   the exit status, the capture file, stdout, stderr and the files left behind.

## Traps

- doc/loom/knowledge/mistakes/completion-runner-blocks.md, "A Pressure Run Waited Forever on a
  Session That Had Nothing to Do": /address must never start without a review on disk.
- doc/loom/knowledge/architecture/planning-document-model.md, "One Pipeline, Two Drivers":
  review_present is the one test of a written review; reuse it.
- agy never writes the report itself; the boundary keeps the worktree read-only. Loom writes the
  file, and only after a Success result.
- The record line is a dated list item that planning/pressure.rs extracts and the plan trace
  shows; no statistic parses its words. Keep the Codex-only and Claude-only lines
  byte-identical anyway.
- A spawn error or a refusal of the AgySpawn arrives on the calling thread before any owner
  thread exists: nothing to stop, nothing to wait for. A PrintStop is one per run: build a new
  one for every round, store it in the slot before the spawn, never reuse a stopped one.
- The deadline is the owner's. Never start a thread, timer or poll in this stage to enforce it.
- The cleanup order is part of the contract: a stale agy- file reaching /address is the failure
  this stage guards against, so every path deletes both reports and attempts the second delete
  even when the first fails.

## INTEGRITY (existing tests you must edit, and why)

- loom/src/pressure/fallback_contract_tests.rs, loom/src/commands/pressure/fallback_contract_tests.rs,
  loom/tests/pressure_pipeline_contracts/support.rs: frozen contracts of an earlier plan; add the
  agy parameter, agy_model_used: None, and the new PipelineInput/RecordLine fields (run_pressure
  gains `_agy: Option<&str>`; recorded() builds agy_report with crate::pressure::paths::agy_report_path
  and sets agy false). Verified in the current tree: only loom/src/pressure/fallback_contract_tests.rs
  pins a delete call list; commands/pressure/fallback_contract_tests.rs has no delete assertion and
  support.rs only records Call::Delete and checks Address and Pressure with contains.
- The one assertion that changes, and the exception that allows it: the exact call list of
  a_run_without_codex_is_claude_only in loom/src/pressure/fallback_contract_tests.rs. It cannot
  keep three deletes, because plan_steps now deletes two reports at every boundary even with both
  extra reviewers off, and a driver that collapsed the two calls into one would hide a missing
  cleanup. Edit it this way and no other way:
  - `Call::Delete` becomes `Call::Delete(PathBuf)`; ContractDriver::delete_report pushes
    `Call::Delete(report.to_path_buf())` before it removes the file (every other use of the
    variant in the file, if any, follows).
  - The test seeds both stale files (the codex report as today and agy_report_path(&plan) with
    "1. stale") and the exact list is, in order: Delete(report), Delete(agy_report), Pressure
    round 1 codex false, Delete(report), Delete(agy_report), Pressure round 2 codex false,
    Delete(report), Delete(agy_report). That is both deletions, in that order, at every round
    boundary and at the end.
  - The test also asserts both files are gone, and keeps every other assertion untouched:
    codex_invocations is empty, no Address and no Skipped call (the exact list holds none), the
    line ends with "2 rounds, Claude review only (Codex not installed)" and does not contain
    ", Codex "; add one assertion that it does not contain ", Agy ".
- loom/src/pressure/tests.rs: Call::Delete becomes Call::Delete(PathBuf) here too (RecordingDriver
  keeps the path it is given). The expectations that change are exactly those that list deletes:
  test_pipeline_two_rounds_driver_call_order (six deletes, record_visible_at_deletes
  [false, false, false, false, true, true]), test_record_failure_still_deletes_report_and_returns_error,
  test_failed_step_still_deletes_report_and_returns_its_error,
  interior_record_refusal_is_an_error_and_still_cleans_up_report (its last two calls are the two
  deletes), and the plan_steps tests (test_plan_steps_order_and_count, test_plan_steps_single_round,
  plan_steps_without_codex_drops_only_address). Other expectations do not change.
- loom/tests/pressure_gate_policy_contracts.rs: add the agy prompt file to the list and
  assert_eq!(questions[0], questions[2]); no existing assertion changes.
- loom/src/planning/tests/pressure_tests.rs:57, loom/src/pressure/record/tests.rs,
  loom/src/commands/pressure/tests.rs and terminal_tests.rs: struct literals gain the new fields;
  expectations change only where a step list now holds the agy report deletions.

## Tests to add

Names are binding where the stage's acceptance or integration-verify runs them.

Pipeline (loom/src/pressure/tests.rs; add an FsDriver beside RecordingDriver: delete_report
records Call::Delete(path), removes the real file when present, and can be told to fail the
delete of one named path after recording it):
- post_record_cleanup_attempts_both_deletes_when_the_first_fails: Ok record, the first final
  delete fails; run_pipeline returns that error, and the calls end Delete(report) (failed),
  Delete(agy_report); the agy file is gone from disk.
- record_error_stays_primary_when_cleanup_also_fails: non-UTF-8 plan (as
  test_record_failure_still_deletes_report_and_returns_error does) and the first final delete
  fails; the returned error is the record error, both deletes were attempted, the agy file is
  gone.
- stop_deletes_both_reports_even_when_the_first_delete_fails and
  step_error_deletes_both_reports_and_keeps_its_error: a Stop verdict and a failing run_pressure
  with the first delete failing; both deletes are attempted, the step error (or the Stopped
  outcome) is what returns.
- both_reports_are_gone_after_ok_record_failure_and_stop: seed both stale files, run to an Ok
  record, to a record failure and to a Stop with the real-file driver, and assert neither file
  exists afterwards (this is real file absence, not the step list).
- the counting test of the INVARIANTS: after Record the driver sees exactly two delete_report
  calls, in the order codex report then agy report.
Steps and record:
- plan_steps for agy only, codex only, both, neither: address present exactly when a reviewer
  runs; both deletions each round and at the end.
- run_pipeline with a fake driver: agy review written and Codex missing gives address run and
  "Codex review missing in round 1"; neither written gives address_skipped and both phrases.
- render: Codex and agy, agy only, rounds that disagree on the agy model.
- settle_agy_review (loom/src/pressure/agy_review.rs tests): Exited(Ok(Success with text)) is
  Written with the file holding exactly the response; Success blank is Empty; Error status is
  Failed(error); Exited(Err) is Failed; TimedOut { after: 30 s } is Failed("agy did not finish
  within 30 s"); Stopped is Stopped; no file exists after Empty, Failed and Stopped.
- models (loom/src/pressure/tests.rs): models_resolve_agy_from_flag_project_user_default sets a
  flag, a project value and a user value for model and effort and checks flag over project over
  user over default, with non-default values (gemini-4-neon, medium) reaching
  PressureModels.agy and .agy_effort.
- types_pressure: --agy-effort rejects "max"; --agy-model lists the three models.
Owner semantics at the terminal (loom/src/commands/pressure/agy_tests.rs; a ScriptedAgy fake
that behaves as the owner thread does: its wait returns TimedOut after its own deadline,
Stopped once its PrintStop is stopped, else the scripted outcome; Claude is a temporary
executable script that sleeps):
- agy_deadline_ends_while_claude_is_still_busy: the fake never finishes with a 1 s timeout and
  the fake Claude sleeps 2 s; when run_pressure returns, the printed result is "agy review
  failed: agy did not finish within 1 s", the verdict is Continue and no report exists. No poll
  loop ran during the Claude step.
- claude_failure_stops_agy_and_waits: Claude exits non-zero; the fake's PrintStop reports
  is_stopped, the fake's wait was called, and the verdict names the Claude step.
- stop_at_registration_never_starts_the_review: stop_agy is called on the slot after the
  PrintStop was stored and before the spawn; the fake's wait is Stopped, no report exists, the
  verdict is Stop for "round 1 Agy" with "agy review was stopped".
- stop_after_completion_changes_nothing: the fake has finished with Success; stop_agy returns
  true, the report written by settle remains, no failure line is printed.
- stop_through_the_handler_path_settles_stopped: stop_agy on the slot while the run is
  in flight ends it Stopped; the report is not written; timeout (TimedOut) and stop (Stopped)
  are distinct results in the printed line.
- a_fake_agy_finishing_with_success_writes_the_report.
Planning of the review:
- external_plan_skips_agy_with_a_reason: agy_plan_visible for an absolute plan outside the repo
  (Err with "is outside the repository"), a symlink inside the repo pointing outside (Err), a
  plan inside the repo reached through an absolute path (Ok), a symlinked directory that stays
  inside the repo (Ok), a missing path (Err "cannot resolve"); the run decision for an
  external plan is Skip, the AgySpawn is never called and the dry run prints "agy review
  skipped:" with that reason (loom/src/commands/pressure/tests.rs).
Dispatch through the real command path (loom/src/commands/pressure/dispatch_tests.rs; each
case follows What to build 13; the repository is a temporary git repository holding
doc/plans/PLAN-x.md with the metadata end marker, a stale agy-PLAN-x.md and a stale
codex-PLAN-x.md, and a bin directory first on PATH whose `claude` is a symlink to /bin/true;
LOOM_HOME is a fresh temporary directory):
- pressure_dispatch_runs_agy_and_cleans_reports: `loom pressure doc/plans/PLAN-x.md --rounds 1`
  with a project config setting pressure.agy_model gemini-4-neon and pressure.agy_effort medium
  (.loom/work/config.toml): the capture shows model=gemini-4-neon, effort=medium,
  writable=false, cwd=<the repository>, cwd_entries>0 and prompt_has_plan=true; afterwards
  neither report file exists and the plan's record line holds "Agy gemini-4-neon-medium".
- pressure_dispatch_flags_override_configured_agy_pair: the same repository with
  --agy-model gemini-helium --agy-effort low: the capture shows gemini-helium and low.
- pressure_dispatch_external_plan_skips_agy: the plan path is an absolute file outside the
  repository: no capture file is written, stdout holds "agy review skipped:", both stale
  reports are gone, exit 0.
- pressure_dispatch_dry_run_lists_agy_and_both_deletes: in the test process (a dry run
  installs no handler): the output names the agy model label, "read-only", the agy report path and
  two delete lines per boundary.
Run only filtered tests while working (cargo test --lib pressure::tests, commands::pressure).

## Size notes

terminal.rs is 269 lines and its test file 355: put the agy waiting, printing, slot and stop in the
new commands/pressure/agy.rs (and its tests in agy_tests.rs). mod.rs (pressure) is 221 lines:
the AgyPlan decision lives in agy.rs. loom/src/pressure/mod.rs gains only the delete_reports
helper and the field plumbing; move run_step's address arm into steps-side code only if the
file would pass 400 lines. Functions stay under 50 lines. loom/maintainability-baseline.txt is a
ratchet.

## Check before reporting

```bash
rustfmt --edition 2021 --check <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib pressure::
cargo test --manifest-path loom/Cargo.toml --lib commands::pressure::dispatch_tests
cargo test --manifest-path loom/Cargo.toml --lib cli::types_pressure
cargo test --manifest-path loom/Cargo.toml --lib planning::tests::pressure_tests
cargo test --manifest-path loom/Cargo.toml --test pressure_pipeline_contracts
cargo test --manifest-path loom/Cargo.toml --test pressure_gate_policy_contracts
cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts
```

## Report

Files changed; the exact record lines your tests pin; every place the tree differed from this
brief; anything left for w2 or w5 (the agy_env seam names they use); the dispatch test names and
what each child run asserted.

# w5-ask-agy: loom ask --backend agy

Read doc/plans/briefs/agy-support/common.md first; this brief repeats nothing from it. Record
every mistake and decision with loom memory note / loom memory decision; never edit
doc/loom/knowledge. Locate before reading: loom map --outline <file>, loom map --find-all
<symbol>, loom map --impact <symbol>.

## Goal

loom ask answers a question from project documents through a one-shot model run. Add an agy
backend: loom ask --backend agy [--model gemini-helium|gemini-4-neon|gemini-4-carbon] runs the
assembled payload as one agy print run inside loom's boundary (crate::agy::print), read-only, in
a fresh empty directory, and prints the answer and its usage the way the other backends do.

## Files you own

- loom/src/commands/ask/backend.rs, mod.rs, run.rs, run_tests.rs, eval.rs, eval_tests.rs,
  agy.rs (new), agy_tests.rs (new), dispatch_tests.rs (new)

Read-only: loom/src/agy/** (stage agy-boundary), loom/src/commands/ask/contract_tests.rs (frozen,
an earlier plan) and loom/src/commands/ask/agy_contract_tests.rs (frozen, this stage),
loom/tests/ask_contracts.rs, loom/src/pressure/** (w1 provides the seam named below).

## Interfaces you use (stage agy-boundary, pub)

```rust
crate::agy::{AGY_MODEL_HELIUM, AGY_MODELS, resolve_agy_model, AGY_NOT_SIGNED_IN};
crate::agy::print::{PrintRequest, PrintOutcome, PrintStatus, AgyUsage, PrintStop, PrintEnd,
    AgyRunEnd, AGY_PROMPT_MAX_BYTES};
// PrintStop: new(), stop(), stop_and_wait(&self, limit: Duration) -> bool; PrintEnd =
// AgyRunEnd<PrintOutcome> { Exited(Result), TimedOut { after }, Stopped }
// usage: cache_read_tokens is part of input_tokens; thinking_tokens is part of output_tokens
// From worker w1 (stage agy-reviewer-backends; same stage, lands first, see its Order):
crate::pressure::agy_review::{AgyProcess, AgySpawn};
// AgyProcess: is_finished(&self) -> bool; wait(self: Box<Self>) -> PrintEnd
// AgySpawn = fn(&PrintRequest, &PrintStop) -> anyhow::Result<Box<dyn AgyProcess>>
crate::pressure::agy_env::agy_spawn() -> AgySpawn;          // production: spawn_print_run
// #[cfg(test)] crate::pressure::agy_env::test_support::{install, native, no_codex,
//     recording_spawn, run_in_child, dispatch_and_exit, CASE_ENV}
```

The run is owned by the boundary's owner thread (common.md section 4, "Owner rule"): there is no
pid() and no cancel(). The deadline is the owner's and acts whether or not this thread polls; a
stop goes through the run's PrintStop. The request has no extra_writable field.

Effort and model: loom ask --backend agy has a fixed effort (ASK_AGY_EFFORT, low) and an
overridable --model (default gemini-helium). There is no ask configuration key: the only agy
settings in this stage are the pressure keys pressure.agy_model and pressure.agy_effort (w4).

## Interfaces you provide (the frozen contract calls them)

```rust
// backend.rs
pub enum Backend { Claude, Codex, Agy }        // clap ValueEnum, "agy"
impl Backend { pub fn name(self) -> &'static str; pub fn default_model(self) -> &'static str;
    pub fn stdin_lead(self) -> &'static str; pub fn process(self) -> Option<ProcessLane>; }
pub enum ProcessLane { Claude, Codex }         // binary, child_env, args, parse move here
// agy.rs
pub(super) const ASK_AGY_EFFORT: &str = "low";
pub(super) fn reply(outcome: &PrintOutcome) -> anyhow::Result<WorkerReply>;
pub(super) fn ask(payload: String, model: &str, timeout: Duration) -> anyhow::Result<WorkerReply>;
    // = ask_with(agy_env::agy_spawn(), run::interrupted, payload, model, timeout)
fn ask_with(spawn: AgySpawn, interrupted: &dyn Fn() -> bool, payload: String, model: &str,
    timeout: Duration) -> anyhow::Result<WorkerReply>;      // the tested core
// mod.rs: AskRequest::model() for Agy resolves with resolve_agy_model; an unknown id fails with
// "unknown agy model <id>; known models: gemini-helium, gemini-4-neon, gemini-4-carbon", the id
// quoted the way the Codex arm quotes it (mod.rs:73-80)
```

## Steps

1. backend.rs: add Agy with name "agy", default_model AGY_MODEL_HELIUM, stdin_lead MODE_PROMPT.
   Move binary, child_env, args and parse (all exhaustive matches over Claude and Codex) onto
   ProcessLane; Backend::process returns Some for Claude and Codex, None for Agy. Keep
   printable, parse_claude, parse_codex and codex_usage where they are. backend.rs is 275 lines.
2. run_tests.rs (about nine sites) and eval_tests.rs: Backend::Claude.parse and
   Backend::Codex.parse become ProcessLane::Claude.parse and ProcessLane::Codex.parse; no
   assertion changes.
3. mod.rs: AskArgs --model help names "gemini-helium on agy"; AskRequest::model (lines 68-80)
   gains the Agy arm; ask_documents (lines 128-145) sends Agy to agy::ask with the assembled
   payload and the request timeout, and the other two through backend.process().
4. agy.rs: ask_with, in this order. (a) Refuse a payload over AGY_PROMPT_MAX_BYTES before
   anything starts, with "the question and documents are <n> bytes; agy accepts at most 180000;
   pass fewer or smaller documents". (b) If interrupted() already holds, bail "interrupted"
   (run.rs:113) without spawning. (c) Build PrintRequest { prompt: payload, model, effort:
   ASK_AGY_EFFORT, cwd: a new tempfile::tempdir() kept alive until wait returns, writable:
   false, extra_env: vec![], timeout }. (d) Create a PrintStop and call spawn(&request, &stop);
   an Err is returned as it is, except that when LOOM_SESSION_ID or LOOM_STAGE_ID is set and
   non-blank and the error text contains AGY_NOT_SIGNED_IN, " (loom sessions cannot read loom's
   agy login)" is appended (sessions deny the agy tree by design). (e) Poll: while
   !process.is_finished(), check interrupted(); when it holds, call
   stop.stop_and_wait(Duration::from_secs(10)) and bail "interrupted"; sleep 100 ms. The
   finished check comes first, so a signal after completion changes nothing. Nothing here
   enforces the deadline. (f) wait(): Exited(Ok(outcome)) goes to reply; Exited(Err(e)) is
   Err(e); TimedOut { after } is bail!("worker timed out after {} s", after.as_secs()), the
   text run.rs:137 gives the other lanes; Stopped is bail "interrupted". Timeout and stop are
   therefore distinct errors.
5. reply: PrintStatus::Success with a response that printable() accepts gives WorkerReply {
   answer, input_tokens: input - cache_read (saturating), cache_read_tokens: cache_read
   (at most input), cache_write_tokens: 0, output_tokens: output_tokens, latency_ms:
   duration_secs * 1000 rounded }; Error gives Err "agy failed: <error, else finished_reason,
   else 'no reason given'>"; an empty answer gives the error the Codex lane gives for a reply
   without an answer (backend.rs parse_codex). Keep the `#[cfg(test)] mod agy_contract_tests;` line in
   mod.rs that the contract session's scaffold added; add it only if it is absent (a second
   declaration is E0428).

## Traps

- The payload goes to agy on stdin only (the boundary does this); never put it in an argument.
- agy runs read-only in an empty directory: the documents are already in the payload, so agy
  needs no project access.
- Never double-count cached input: agy's input_tokens already includes cache_read_tokens.

## Tests to add

In loom/src/commands/ask/agy_tests.rs (a ScriptedAgy fake with the owner thread's semantics:
wait returns TimedOut after its own deadline, Stopped once its PrintStop is stopped, else the
scripted outcome; interrupted is a closure the test controls):
- reply: the token mapping with input 1000, cache_read 400, output 50, thinking 20 gives input
  600, cache read 400, output 50; Error status; empty answer.
- the size refusal fires before any spawn (the fake's spawn is never called).
- ask_with_sends_the_requested_model_at_the_fixed_effort: model gemini-4-neon reaches
  PrintRequest.model, effort is "low", writable is false, extra_env is empty, the prompt is the
  payload and cwd is an existing empty directory.
- ask_deadline_does_not_depend_on_polling: the fake never finishes with a 1 s timeout; ask_with
  returns Err "worker timed out after 1 s" within 3 s while the test's interrupted closure stays
  false.
- ask_interrupt_stops_the_run: the closure turns true on the second poll; the fake's PrintStop
  is stopped, the error is "interrupted", and the error differs from the timeout error.
- ask_interrupt_before_spawn_never_spawns and ask_interrupt_after_completion_returns_the_reply
  (the fake finished first; the closure true afterwards changes nothing).
- ask_not_signed_in_in_a_session_is_explained: with LOOM_SESSION_ID set, an AGY_NOT_SIGNED_IN
  spawn error gains the sessions suffix (serial test, env guard).
- clap: --backend agy parses; --model help text names the default.
Dispatch through the real command path (loom/src/commands/ask/dispatch_tests.rs; each case
follows w1's What to build 13: the test function checks test_support::CASE_ENV first, the child
installs the seam with recording_spawn and calls dispatch_and_exit, the parent runs
run_in_child in a temporary project holding README.md with LOOM_HOME a fresh temporary
directory):
- ask_dispatch_agy_default_model_reaches_launch: `loom ask --backend agy --question q --paths
  README.md`: exit 0, the capture holds model=gemini-helium, effort=low, writable=false,
  cwd_entries=0 and a cwd that is not the project; stdout holds the recorded answer.
- ask_dispatch_agy_model_override_reaches_launch: with `--model gemini-4-neon --json`: the
  capture holds model=gemini-4-neon and effort=low (fixed), and the JSON reply carries input
  600, cache read 400 and output 50 for a recorded outcome of input 1000, cache read 400,
  output 50 (the field names the Claude lane prints).
- ask_dispatch_agy_unknown_model_never_spawns: `--model gemini-pro`: exit 1, stderr holds
  "unknown agy model", and no capture file exists.

## Check before reporting

```bash
rustfmt --edition 2021 --check <each .rs file you changed>
cargo test --manifest-path loom/Cargo.toml --lib commands::ask
cargo test --manifest-path loom/Cargo.toml --lib commands::ask::dispatch_tests
cargo test --manifest-path loom/Cargo.toml --test ask_contracts
```

## Report

Files changed; how Ctrl-C and the deadline end an agy run (the PrintStop path); the dispatch test
names and what each child run asserted; every place the tree differed from this brief.

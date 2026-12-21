Read doc/plans/briefs/tail-and-shape/common.md first.

# a-excerpt-core: a failing contract carries the output of its run

Tier: codex terra (gpt-6.1-terra, effort high). Starts first, beside b-report-causes. Worker c-companions starts after you and b-report-causes have both reported.

## Problem

`completion::judge` receives a failing contract's stdout and stderr in `ProbeRun` and returns one line of the form "contract 'id' fails" followed by the command. `run_contract` then drops the output. A gate that names four failing contracts prints none of their output, and an agent cannot tell a fixture fault from missing behaviour. This worker selects a bounded excerpt of the run's output for any language, carries it on `ContractVerdict`, and renders it in the two places a verdict is rendered: the `loom check` outcome summary and the completion error.

## Files you own

- loom/src/verify/contracts/failure_output.rs (new)
- loom/src/verify/contracts/failure_output_tests.rs (new)
- loom/src/verify/contracts/completion.rs
- loom/src/verify/contracts/completion_judge.rs (new: code moved out of completion.rs)
- loom/src/verify/contracts/completion_report.rs
- loom/src/verify/contracts/completion_output_tests.rs (new)
- loom/src/verify/contracts/completion_tests.rs (one string literal, in the last bullet of step 3; otherwise read-only)

Read-only for you: loom/src/verify/contracts/completion/failure_output_contract_tests.rs. The contract session writes and freezes it. Its `#[cfg(test)] mod failure_output_contract_tests;` line is already in completion.rs (derived scaffold; the file sits in the new directory `completion/`, which Rust resolves for a plain `mod` declared in completion.rs). Keep the line. Never edit the contract file. You do not touch loom/src/verify/contracts/mod.rs: another stage edits it.

You do not touch loom/src/host_verify/** (worker c-companions edits `child_contracts.rs` and `run_fingerprint.rs` once you report).

## Read-only context

Anchor by symbol; line numbers are hints from authoring. Re-read a range before you edit it.

- loom/src/verify/contracts/completion.rs: `findings_with` (about 101-137, the only place a `ContractVerdict` is built), `run_contract` (about 170-216), `judge`, `judge_cached`, `judge_exit_code` (about 284-363), `check_with` (cfg(test), about 140-149). The file is 383 lines at e15c51f46: the extraction in step 1 comes first.
- loom/src/verify/contracts/completion_report.rs: `ContractCheck`, `ContractVerdict`, `into_result`, `guidance` (the file is 73 lines at e15c51f46).
- loom/src/verify/criteria/probe.rs: `ProbeRun` (fields `stdout`, `stderr`, `exit_code`, `timed_out`, `output_complete`, `cached`, all `pub(in crate::verify)`) and the cfg(test) constructor `ProbeRun::finished(stdout, stderr, exit_code)`. Output is captured up to 10 MiB (`executor_capture.rs`).
- loom/src/testrun/mod.rs: `TestRunnerAdapter::failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>>` (about 230). Six adapters implement it: cargo-test, cargo-nextest, jest, vitest, pytest, go-test (readers in loom/src/testrun/failed.rs). Every other adapter keeps the default `None`. `RunOutput { stdout, stderr, exit_code }`.
- loom/src/testrun/registry.rs: `by_name(&str) -> Option<&'static dyn TestRunnerAdapter>`.
- loom/src/testrun/recognize.rs: `pub fn strip_ansi(&str) -> Cow<str>` (about 317).
- loom/src/models/dispute.rs: `strip_control(&str, &[char]) -> String` (about 244), `tail_to_byte_limit(&str, usize) -> String` (about 252), `truncate_to_byte_limit(&str, usize) -> String` (about 233), all `pub(crate)`.
- loom/src/context/render.rs: `pub(crate) fn render_excerpt_block(&str) -> String` (about 107): neutralizes terminal controls and wraps the text in a backtick fence one longer than any backtick run inside it, ending in a newline.
- Pattern for combining the two streams: `output_tail` in loom/src/verify/impact_tests/failure.rs (about 92): stdout first, then `--- stderr ---`, then stderr; the tail is cut with `tail_to_byte_limit`. That function stays private to its module. Copy its shape, not its call.
- Existing production use of `failed_tests`: the impact gate's `failed_tests` helper in loom/src/verify/impact_tests/runs.rs (about 187-194). It builds a `RunOutput` from a `ProbeRun`; copy that construction.
- Test helpers: loom/src/verify/contracts/completion_tests.rs (`Replay`, `fixture_with`, `run_check`, `ONE_PASS`, all `pub(super)` and reachable from a test module declared inside completion.rs, as completion_adapter_tests.rs does with `use super::tests::{...}`).
- Recorded runner outputs: loom/src/testrun/fixtures/{cargo-test,go-test,pytest,jest}/one-fail.stdout and .stderr, and cargo-test/build-error.stdout and .stderr. Read the ones you use before you write an assertion about their text, and assert on no line that holds an absolute path: the capture directory in these recordings is rewritten by a later plan of this program.
- Callers: `ContractVerdict` is built only in completion.rs. Its `failures` are read by `host_verify/child_contracts.rs::record_check` (worker c-companions) and rendered by `ContractCheck::into_result`, which `commands/verify.rs` (two sites) and `verify/completion/complete_verification_v2.rs::check_contracts` call.

## Pinned signatures (worker c-companions and the contract tests depend on these exactly)

```rust
// loom/src/verify/contracts/failure_output.rs, a module of completion.rs
pub(super) const EXCERPT_MAX_BYTES: usize = 3_072;
pub(super) fn failure_excerpt(
    adapter: Option<&dyn TestRunnerAdapter>,
    run: &ProbeRun,
) -> Option<String>;

// loom/src/verify/contracts/completion_report.rs, re-exported by completion.rs
// (`pub use report::{guidance, ContractCheck, ContractVerdict, OUTPUT_LABEL};`)
pub const OUTPUT_LABEL: &str = "Output of the failing run, quoted as data:";
pub struct ContractVerdict {
    pub id: String,
    pub failures: Vec<String>,
    pub marker: Option<&'static str>,
    /// The bounded, sanitized excerpt of the failing run's output (`failure_excerpt`).
    pub output: Option<String>,
}
impl ContractVerdict {
    /// What `loom check` records for this contract.
    pub fn failure_summary(&self) -> String;
}
```

## What to build

0. Pinned items first. Before anything else, write the items under "Pinned signatures" with their final signatures and visibility (`EXCERPT_MAX_BYTES`, `failure_excerpt`, `OUTPUT_LABEL`, the `output` field, `failure_summary` and the re-export); the steps below build each body, and none is left unfinished when you report. The frozen contract modules of this stage name them, so the stage's test profile compiles only once they exist (and b-report-causes's and c-companions's items). Until every worker has finished, use `cargo check --lib` (the library build), never the test profile.

1. Extraction first. Move `judge`, `judge_cached` and `judge_exit_code` unchanged into the new file loom/src/verify/contracts/completion_judge.rs. Declare it in completion.rs beside the report module with `#[path = "completion_judge.rs"] mod judgement;` and `use judgement::judge;`. Give `judge` the visibility `pub(super)` and add the imports the moved code needs. Run `cargo check` and the existing `verify::contracts::` tests: they must pass with no edit. completion.rs drops to about 300 lines.

2. loom/src/verify/contracts/failure_output.rs (new, under 400 lines, each function under 50 lines). `failure_excerpt` works for any runner:
   - A cached run (`run.cached.is_some()`) is a certified pass: return `None`.
   - Clean each stream: `strip_ansi`, then `strip_control(text, &['\n', '\t'])`. Cut every line longer than 500 bytes at a char boundary and end it with `…`. If both cleaned streams are blank, return `None`.
   - Names: when `adapter` is `Some`, call `adapter.failed_tests(&RunOutput { stdout, stderr, exit_code })` on the cleaned text. Keep at most 20 names, each non-empty and at most 300 bytes. Needles are each name plus, for a name containing `::`, the part after the last `::` when it has at least 4 bytes (pytest prints the bare function name in its failure headers). Dedupe.
   - With needles: for stdout, then stderr, find every line containing a needle. Each hit selects the window from one line before to twelve lines after, clipped to the stream. Merge overlapping or adjacent windows. A stream with windows contributes a line `--- stdout ---` or `--- stderr ---` followed by its selected lines in output order. Stop adding lines when the next line would pass `EXCERPT_MAX_BYTES` and add the line `[output cut at 3072 bytes]`. When no stream has a window, fall back to the tail below.
   - Tail (no adapter, no names, or no window): stdout, then `--- stderr ---` and stderr when both streams are non-blank (stderr alone when stdout is blank), cut with `tail_to_byte_limit(&combined, EXCERPT_MAX_BYTES)`. When the cut dropped bytes, drop the partial first line and start the excerpt with the line `[earlier output cut]`.
   - The result is a `String` (valid UTF-8 by construction) of at most `EXCERPT_MAX_BYTES` plus 64 bytes. A timed-out run, a build failure and a run with incomplete capture all go through the same rules.
   - Nothing here depends on Rust, Cargo or this repository: the only language knowledge is the adapter's own `failed_tests`.

3. loom/src/verify/contracts/completion_report.rs:
   - Add `pub output: Option<String>` to `ContractVerdict` and the constant `OUTPUT_LABEL` (exact text above). Re-export `OUTPUT_LABEL` from completion.rs.
   - `failure_summary(&self)`: the `contract '<id>' passes` line when `failures` is empty; else the failures joined with `\n`. Then, when `marker` is `Some`, the advice sentence exactly as `child_contracts.rs::record_check` writes it at the stage base (`The output names a restriction of the confined runner ('<marker>'): advice only, it changes no result.`, after a newline). Then, when failures are present and `output` is `Some`, a newline, `OUTPUT_LABEL`, a newline and `render_excerpt_block(output)` with its trailing newline trimmed. The block always comes last.
   - `into_result` keeps its text and adds the output after the failure list and before `guidance`: for each failing contract with output, in order, the line `contract '<id>':`, then `OUTPUT_LABEL` and the fenced block. Total excerpt bytes across the contracts are capped at 5,120 (`COMPLETION_OUTPUT_BUDGET_BYTES`, private). A block that does not fit the remaining budget is omitted along with every later one, and one line `output of <n> more failing contracts omitted; run loom check <stage> --contracts for each contract's output.` follows. Why: the completion job records this text as one outcome that `summarized_outcome` cuts to its first 2,048 and last 6,016 bytes. Revisit when completions routinely show only one block: then give each failing contract an equal share.
   - Split `into_result` so no function passes 50 lines.
   - `guidance`: its text still teaches the list of contract ids, a form this plan retires (decision A1 of stage `dispute-fast-path` makes `--contract` optional when a replacement is given, and the doctrine stage stops teaching the list). In the format string replace `` `loom stage dispute-contract {stage_id} --contract <id> [--contract <id> ...] --replacement <frozen-file>=<path> --reason ...` `` by `` `loom stage dispute-contract {stage_id} --replacement <frozen-file>=<path> --reason ...` (loom adds every contract the replaced file holds) `` and change nothing else in the sentence. One existing test pins the old text: in completion_tests.rs the line `let dispute = "dispute-contract s1 --contract <id> [--contract <id> ...] --replacement";` becomes `let dispute = "dispute-contract s1 --replacement";`. Change no other line of that file. This is the one expected test-integrity event of the stage.

4. loom/src/verify/contracts/completion.rs: `run_contract` returns `Result<ContractVerdict>` instead of the tuple. It is 47 lines at e15c51f46 (about 170-216) and has four returns; four `ContractVerdict` literals spread by rustfmt would take it near 68. Add a private helper `fn verdict(id: &str, failures: Vec<String>, marker: Option<&'static str>, output: Option<String>) -> ContractVerdict` and return through it, so `run_contract` stays under 50 lines after `cargo fmt` (`loom/tests/maintainability.rs` counts it). The two early returns (the contract cannot be run; the shared build already failed) set `output` to `None`. After a failing `judge`, set `output: failure_excerpt(adapter, &run)` (call it before the run is dropped; `adapter` is the `Option` already in scope). `findings_with` pushes the returned verdict. Do not put the excerpt into `failures`: the first lines are pinned byte for byte (completion_tests.rs and loom/tests/host_verification_e2e.rs).

5. Declare the new module in completion.rs, next to the `report` and `judgement` modules: `#[path = "failure_output.rs"] mod failure_output;` and `use failure_output::failure_excerpt;`. The items are `pub(super)`: visible in completion.rs and in every module declared inside it, which includes the frozen contract module and your test modules. In failure_output.rs declare `#[cfg(test)] #[path = "failure_output_tests.rs"] mod tests;`.

## Tests to write

The plan's integration-verify stage requires `a_failing_contract_carries_the_runs_output` by name (its acceptance checks `a_failing_contract_carries_the_runs_output ... ok`): the name is pinned there and must not change.

failure_output_tests.rs (pure; each test under 50 lines; load fixtures with `include_str!` as completion_tests.rs does; build runs with `ProbeRun::finished`):

- `a_libtest_failure_keeps_the_named_tests_section`: cargo-test one-fail run (exit 101); the excerpt contains `tests::beta_fails`, `deliberate failure` and `left: 4`.
- `a_failing_section_far_from_the_end_is_kept`: the same output followed by 120 lines `noise line N`; the excerpt still has `deliberate failure` and not `noise line 119`.
- `each_adapter_that_names_failed_tests_keeps_its_failure`: cargo-test, go-test, pytest and jest one-fail fixtures, each followed by 120 noise lines; each excerpt holds the fixture's own failure message (read each fixture and pick a string unique to its failing test).
- `a_runner_without_failed_test_names_gets_the_tail`: an inline failing run whose output holds no per-test failure line (a few lines of a build or collection error written in the test, exit code 1), passed with a real adapter (pytest); read that adapter's `failed_tests` first and keep the text free of anything it reads as a test name, so it returns `None`; the excerpt ends with the text's last non-blank line. The test uses no recorded fixture of an adapter without `failed_tests`: a later plan gives every adapter that method.
- `no_adapter_gets_the_tail_of_both_streams`: adapter `None`, 300 stdout lines and two stderr lines; both stderr lines are present, the first stdout line is not, and the excerpt starts with `[earlier output cut]`.
- `a_cached_run_has_no_excerpt` and `blank_output_has_no_excerpt`.
- `escape_sequences_and_controls_are_removed`: ESC colour codes and a NUL byte in either stream are gone, tabs and newlines stay.
- `a_huge_line_is_cut_and_the_excerpt_stays_bounded`: a 1 MiB line and a multi-byte character at the cut; the result is at most `EXCERPT_MAX_BYTES + 64` bytes.
- `overlapping_windows_merge`: two failing names 3 lines apart give each line once.

completion_output_tests.rs (declared in completion.rs as `#[cfg(test)] #[path = "completion_output_tests.rs"] mod output_tests;`, next to the other test modules; uses `super::tests::{fixture_with, run_check, Replay, ONE_PASS}` and a local `ProbeRunner` that returns `ProbeRun::finished(stdout, stderr, Some(101))`):

- `a_failing_contract_carries_the_runs_output`: cargo one-fail through `run_check`; the error text holds `deliberate failure` and still holds the pinned first line, which starts with `contract 'rejects-x' fails:` and a space.
- `a_build_failure_carries_the_compiler_tail`: cargo-test build-error fixture; assert on the compiler's error text (`this is a deliberate syntax error`, `could not compile`), never on the `Compiling` line, which holds the capture directory.
- `a_passing_contract_has_no_output`: `findings_with` over `Replay(ONE_PASS)` gives `output: None`.
- `a_check_summary_is_the_failure_line_then_the_labelled_fenced_output` and `a_pass_summary_is_one_line` (`failure_summary`, including a verdict with a `marker`).
- `the_completion_error_caps_all_output_at_the_budget`: a hand-built `ContractCheck` with six failing verdicts of 3,000 bytes each; `OUTPUT_LABEL` appears once and the omitted-contracts line says 5.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 --check loom/src/verify/contracts/failure_output.rs loom/src/verify/contracts/failure_output_tests.rs loom/src/verify/contracts/completion.rs loom/src/verify/contracts/completion_judge.rs loom/src/verify/contracts/completion_report.rs loom/src/verify/contracts/completion_output_tests.rs
wc -l loom/src/verify/contracts/completion.rs loom/src/verify/contracts/failure_output.rs loom/src/verify/contracts/completion_report.rs
```

The test profile does not compile until every worker has finished: the frozen contract modules name items of workers b-report-causes and c-companions (and a frozen contract module of this stage names yours). Check your own files with the library build above and with `rustfmt`; errors in a file you do not own are not yours, so name them in your report. The orchestrator runs every test after the last worker returns. A codex unit runs no git and touches nothing under .loom.

## Traps

- Size: completion.rs is 383 lines at e15c51f46; no file may pass 400 after `cargo fmt` (keep a 10% margin), no function 50 lines (test functions included).
- Untrusted text: the output is written by the code under test. Strip terminal controls at creation (step 2) and fence at render (`render_excerpt_block`). Never interpolate raw output into a summary. Knowledge: mistakes/untrusted-value-boundaries.md, "Containment At One Render Site Is Only As Good As the Set of Surfaces" and "Enumerate Every PRODUCER of a Rendered Field".
- Pinned text: do not change the first line of any failure string; tests and loom/tests/host_verification_e2e.rs read them.
- The recorded summary keeps its first 8 KiB (`truncate_to_byte_limit` in `child_contracts.rs::outcome`) and drops the rest. The block stays last and the excerpt small, or the cut falls inside the fence.
- `OUTPUT_LABEL` is read by run_fingerprint.rs: a failure fingerprint hashes the summary up to its first occurrence, because thread ids, temp paths and ports in the output differ on every run. Keep it the first thing on its line, never inside a failure line, and never put loom-authored text after the block that a repeated failure would vary.
- Literal braces inside `format!` are doubled; a rustdoc link to a private item fails `cargo doc -D warnings` (use a code span); CLI placeholders in rustdoc go in backticks.
- `judge` keeps its warning `eprintln!` for an exit-code-only pass.
- Record a gotcha with `loom memory note` when the tree contradicts this brief.

## Report

Files changed with line counts of completion.rs, failure_output.rs and completion_report.rs; every command above and its result; any assertion you could not make because a fixture reads differently than this brief says; anything you left undone.

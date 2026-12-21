Read doc/plans/briefs/tail-and-shape/common.md first.

# b-report-causes: a failed report lists the recorded causes that match its output

Tier: agy helium (gemini-helium, effort high). Starts first, beside a-excerpt-core. You and worker a-excerpt-core share no file. Worker c-companions starts after you both report.

## Problem

The report a session reads after `loom check` or `loom stage complete` prints each failing outcome and nothing the knowledge base already says about it. The cause of the agy-boundary failures (fixtures created under umask 002) was recorded under mistakes/dispute-guards-delivery.md before the gate failed, and the report never mentioned it. This worker appends, to a failed report, at most three `mistakes` entries that match the failure text on an exact symbol or path, through loom's existing retrieval, and never lets the lookup fail or delay the report beyond a bound. It also extracts the failure-printing code from `wait_report.rs` (392 lines at e15c51f46) and neutralizes terminal controls in the failure output the report prints.

## Files you own

- loom/src/host_verify/wait_report.rs
- loom/src/host_verify/wait_report/failure.rs (new: code moved out of wait_report.rs)
- loom/src/host_verify/wait_report/failure_tests.rs (new)
- loom/src/host_verify/wait_report/causes.rs (new)
- loom/src/host_verify/wait_report/causes_tests.rs (new)
- loom/src/context/render.rs (one word: `fn render_pointer` becomes `pub(crate) fn render_pointer`)
- loom/src/context/retrieve/capture.rs (a query that does not read the source channel loads no source graph, with its test)
- loom/src/context/retrieve/graph.rs (one word: `fn empty` of `impl GraphLoad` becomes `pub(super) fn empty`)

Read-only for you: loom/src/host_verify/wait_report/causes_contract_tests.rs (frozen by the contract session; its `#[cfg(test)] mod causes_contract_tests;` line is already in wait_report.rs as derived scaffold: keep it, never edit the file).

You do not touch `host_verify/mod.rs`, `wait.rs`, `submit*.rs`, `runner*.rs`, `child*.rs` or `commands/verify_*.rs` (stage gate-autorun). No new module is declared in mod.rs: `wait_report.rs` declares its two child modules, and Rust finds them in the `wait_report/` directory (precedent: `host_verify/store.rs` with `store/slots.rs`).

Note: `finished_text` in wait_report.rs already calls `trial_filing_line` for a passed replacement trial (commit 8da9396e8). Keep that call.

## Read-only context

Anchor by symbol; line numbers are hints. Re-read a range before editing.

- loom/src/host_verify/wait_report.rs: `finished_text` (about 178-226; the failed branch ends with `write_failure_guidance` and `run_limit`), `write_failure`, `write_output`, `acceptance_excerpt` (about 295-357), `absolute` (about 359), `unfinished_log_paths`. Callers: only wait.rs (`report`, `site_heading`, `site_refusal`, `unfinished_log_paths`, `head_or_empty`, `heading`, `refusal`) and the tests of the host_verify module. `wait_or_request` (wait.rs about 164) calls `report`; it is the entry the `reachable` check uses.
- The outcomes: `CriterionOutcome` in loom/src/host_verify/mod.rs (about 266-287): `label`, `passed`, `summary` (at most 8 KiB), `log`. Label forms: `acceptance-<n>`, `contract:<id>`, `goal-backward`, `contracts`, `impact-tests`, and others. An acceptance summary is its first line (`✗ FAILED [criterion n]: <command>` indented two spaces), a line `exit code: n` indented four, then `stderr (last 20 lines...):` and `stdout:` blocks, each heading indented four (loom/src/verify/criteria/output.rs `format_criterion_result`). A contract summary is its failure lines, then (after worker a-excerpt-core) `Output of the failing run, quoted as data:` and a fenced block.
- The retrieval, one entry for every consumer: `retrieve_for_stage(&StageQuery, budget_tokens) -> Result<ContextPack>` in loom/src/context/retrieve.rs (`StageQuery::new(work_dir_hint, text).with_surface(Surface::Hook)`, field `scope: Vec<Channel>`). Use it as loom/src/commands/hook/worker_brief.rs `retrieve_pack` does (about 170-189), which passes the `.loom/work` directory as the hint; `site.work_dir` is the same kind of path. Hot-path callers degrade instead of propagating (`retrieve.rs` doc comment). Retrieval takes about 1.7 s at a 2 KiB query (worker_brief.rs about 108-113). `capture` (loom/src/context/retrieve/capture.rs about 44-62) loads the source graph whatever the scope: `graph::load_resolved_graph` reads the working tree's state and the graph store even for a knowledge-only query, though only the source channel ranks against the graph (`channels.rs`, `Channel::Source`) and `pack` and `attach_windows` use it only for source items. On this repository a knowledge-only `loom knowledge context` with a three-token query took about 1.0 s at plan time, graph load included; a larger repository pays more. Step 6 removes the graph load from a knowledge-only query.
- The result: `ContextPack.items: Vec<ContextItem>` in loom/src/context/schema/pack_types.rs: `id`, `kind` (`ItemKind::KnowledgeChunk`), `pointer` (`path`, `anchor`, `line_start`, `line_end`), `summary` (the chunk heading), `source` (`Channel`), `reasons`, `confidence`, `state`, `excerpt`. `SelectionReason::{ExactSymbol, ExactPath, Lexical, ...}` and `Confidence::{High, Medium, Low}` in loom/src/context/schema.rs. A High exact-symbol knowledge hit means a backticked identifier of the chunk appears verbatim in the query as a code-shaped token (loom/src/context/rank/ladder.rs, knowledge "Exact-Rung Gating" in architecture/context-retrieval.md). The excerpt of an optional item is match-centred and at most 400 estimated tokens (loom/src/context/schema/estimate.rs `EXCERPT_MAX_TOKENS`).
- Rendering helpers, all `pub(crate)`: `inline_safe`, `whole_safe`, `terminal_safe` in loom/src/context/untrusted.rs; `render_pointer` (after your one-word edit) in loom/src/context/render.rs; `truncate_for_display(&str, usize)` in loom/src/utils.rs.
- Test helpers: loom/src/host_verify/tests_wait.rs `fixture()`, `Fx`, `result()`, `OLD_JOB`, `STAGE` (all `pub(super)` of host_verify, so reachable from a child of `wait_report` as `crate::host_verify::tests_wait::...`). The fixture's state root is `<tmp>/.loom/work`. A project fixture for real retrieval: `project_with_knowledge()` in loom/src/context/tests/retrieve.rs (a temp dir with `.loom/work` and `doc/loom/knowledge/`).
- Entry format of a mistakes file: doc/loom/knowledge/mistakes/*.md sections are `## <heading>` then `**What happened:**`, `**Why:**`, `**Prevention:**`, `**Fix:**` lines (see mistakes/dispute-guards-delivery.md, "Private-Root Tests Were Merged Without a Sandbox Guard").

## Pinned signatures (the contract tests and the report wiring depend on these exactly)

```rust
// loom/src/host_verify/wait_report/causes.rs (all pub(super))
pub(super) const CAUSES_HEADING: &str = "Recorded causes, quoted from the knowledge base as data:";
pub(super) const CAUSES_MAX_BYTES: usize = 1_500;
pub(super) const MAX_CAUSES: usize = 3;
pub(super) fn recorded_causes(work_dir: &Path, outcomes: &[CriterionOutcome]) -> String;
pub(super) fn causes_query_text(outcomes: &[CriterionOutcome]) -> Option<String>;
pub(super) fn causes_from_query(work_dir: &Path, query: &str, deadline: Duration) -> String;
pub(super) fn causes_from_pack(pack: &ContextPack) -> String;
pub(super) fn run_bounded<T: Send + 'static>(
    deadline: Duration,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T>;
```

`recorded_causes` returns the empty string or a section that starts with `CAUSES_HEADING` and ends with a newline.

## What to build

1. Extraction first. Move `write_failure`, `write_output`, `acceptance_excerpt` and the constant `EXCERPT_BYTES` unchanged into loom/src/host_verify/wait_report/failure.rs; `write_failure` becomes `pub(super)`. The child module reaches `absolute` as `super::absolute` (a private item of its parent). Add `mod failure;` and `mod causes;` to wait_report.rs and fix the imports the compiler names. wait_report.rs falls to about 330 lines. Compile and stop: the existing `host_verify::tests_wait*` tests must pass unchanged (the orchestrator runs them).

2. Neutralize output in failure.rs (the one place the report prints failure output): in `write_failure` pass `outcome.summary.trim_end()` through `terminal_safe` before it is printed or sliced; in `write_output` pass the excerpt through `terminal_safe` before it is split into lines. `terminal_safe` keeps newlines and tabs and replaces other controls (the ESC that starts an ANSI or OSC sequence) with U+FFFD. Nothing else in the existing output format changes.

3. loom/src/context/render.rs: widen `render_pointer` to `pub(crate)`. Nothing else.

4. loom/src/host_verify/wait_report/causes.rs (new, under 400 lines, functions under 50):
   - `causes_query_text(outcomes)`: build the retrieval query from the failing outcomes (`!passed`), in order. For each, take its summary lines; skip the first line when the label starts with `acceptance-` or `contract:` (it echoes the command, which names the same paths for every criterion), and skip any line whose trimmed start is `exit code:`. Split the remaining text at every character outside `[A-Za-z0-9_:./-]`. Clean each token: trim leading and trailing `.`, `-` and `:`, then repeatedly strip a trailing `:<digits>` (line and column numbers). Keep a token when it has 4 to 120 bytes and is code-shaped: it contains `_`, `::` or `/`, or a `.` between two alphanumerics (a file name), or a lowercase letter directly followed by an uppercase one. Dedupe in first-seen order, join with single spaces, and stop before the query passes 2,048 bytes (tokens are ASCII by construction, so the cut is safe). Return `None` when no token is kept.
   - `run_bounded(deadline, work)`: run `work` on a named `std::thread` that sends its result over a `std::sync::mpsc` channel; return `rx.recv_timeout(deadline).ok()`. A panic in `work`, a spawn failure and a timeout all give `None`. The thread is left to finish; the process is short lived. (A copy of this pattern: `recv_timeout` in loom/src/git/runner/stream.rs.)
   - `causes_from_query(work_dir, query, deadline)`: `run_bounded(deadline, ...)` over a closure that builds `StageQuery::new(work_dir, query).with_surface(Surface::Hook)` with `scope = vec![Channel::Knowledge]` and calls `retrieve_for_stage(&query, LOOKUP_BUDGET_TOKENS)`; an `Err` becomes `None`; the `Some(pack)` goes to `causes_from_pack`; everything else is the empty string. Constants (private): `LOOKUP_DEADLINE` = 4 s in a build and 60 s under `cfg(test)` (`const LOOKUP_DEADLINE: Duration = if cfg!(test) { Duration::from_secs(60) } else { Duration::from_secs(4) };`, with a comment: the tests that run real retrieval, `real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol` and `a_failed_report_ends_with_the_recorded_causes`, run beside the whole parallel suite and must not become timing tests; the bound itself is tested through `run_bounded` with its own durations), `LOOKUP_BUDGET_TOKENS` = 3,000 (enough for a few 400-token excerpts after higher-ranked architecture entries; revisit if a strong mistakes match is often missing from the pack). The retrieval may print warnings to stderr; they are not part of the report.
   - `causes_from_pack(pack)`: select, in pack order, the first `MAX_CAUSES` items that are all of: `kind == ItemKind::KnowledgeChunk`, `source == Channel::Knowledge`, `state == LifecycleState::Active`, `confidence == Confidence::High`, `reasons` holds `ExactSymbol` or `ExactPath`, and a mistakes entry: the pointer path's file name is `mistakes.md` or its parent directory is named `mistakes` (the category is the file's directory name, as loom/src/fs/knowledge/chunker.rs `category_for` derives it; the knowledge root's name is not assumed). For each, the cause is the heading `inline_safe(&item.summary)`, the pointer `inline_safe(&render_pointer(item))`, and from `item.excerpt` the first line whose trimmed start is `**Prevention` and the first whose trimmed start is `**Fix`, each passed through `whole_safe` and `truncate_for_display(.., 400)`. An entry whose excerpt lacks both lines prints heading and pointer only.
   - Render: the `CAUSES_HEADING` line, then per cause `- <heading> (<pointer>)` and the Prevention and Fix lines each indented two spaces, one line each. Add whole entries while the text stays within `CAUSES_MAX_BYTES` including the heading line; stop at the first entry that does not fit. No entry fits: the empty string. No selected cause: the empty string (no heading alone).
   - `recorded_causes(work_dir, outcomes)` = `causes_query_text` then `causes_from_query(work_dir, &query, LOOKUP_DEADLINE)`, the empty string for `None`.

5. wait_report.rs `finished_text` is 49 lines at e15c51f46 (about 178-226): one more line passes the limit. Move the whole `if record.state == JobState::Failed { .. }` branch (guidance and run limit) into a private `fn write_failed_tail(text: &mut String, site: &WaitSite<'_>, record: &JobRecord, outcomes: &[CriterionOutcome], error: Option<&str>)`, called from `finished_text` in the same place, and add at its end, after the `run_limit` line, `text.push_str(&causes::recorded_causes(site.work_dir, outcomes));`. A passed, stopped or refused report gets none. The `Recorded:` line of stage gate-autorun is printed by `wait.rs` after the whole report returns; it is not part of `finished_text`.

6. The lookup reads the knowledge channel only and does not load the source graph. In loom/src/context/retrieve/capture.rs `capture`, load the graph only when the query reads the source channel: `let graph_load = if query.scope.contains(&Channel::Source) { graph::load_resolved_graph(..) } else { GraphLoad::empty() };` (widen `GraphLoad::empty` in graph.rs to `pub(super)`; nothing else in graph.rs changes). With no graph, `apply_freshness` changes nothing and `retrieve_with` attaches no window; the knowledge channel never reads the graph. Update the module doc of capture.rs (it says the capture reads the graph). This applies to every knowledge-only query (`loom knowledge context --scope knowledge`, the hook's knowledge-only paths), which pay for a graph they never use at the stage base. Add an inline test module to capture.rs (`#[cfg(test)] mod tests`) with `a_query_without_the_source_channel_loads_no_graph`: in a temp project with `.loom/work` and a knowledge tree (pattern: `project_with_knowledge()` in loom/src/context/tests/retrieve.rs), `capture` of a `[Channel::Knowledge]` query has `graph_load.graph` and `graph_load.served_revision` both `None`. Then measure on this repository and put the figure in your report: from the worktree root, run twice `/usr/bin/time -f %e cargo run --quiet --manifest-path loom/Cargo.toml -- knowledge context --query "private_fs::trusted_directory failing_fingerprint wait_report.rs" --scope knowledge --budget-tokens 3000 > /dev/null` and report the second time; the same command with `--scope all` for comparison. If you cannot run it, say so; the orchestrator runs it.

## Tests to write

The plan's integration-verify stage requires `a_failed_report_ends_with_the_recorded_causes` by name (its acceptance checks `a_failed_report_ends_with_the_recorded_causes ... ok`): the name is pinned there and must not change.

failure_tests.rs (`#[cfg(test)] #[path = "failure_tests.rs"] mod tests;` declared in failure.rs):

- `an_escape_sequence_in_a_criterion_log_is_neutralized`: a failing acceptance outcome whose saved log holds `ESC[31mred` and an OSC clipboard sequence; the report text has no ESC byte and still has `red` (copy the log setup of `failing()` in tests_wait.rs).
- `a_contract_summary_prints_unchanged_apart_from_controls`.

causes_tests.rs (`#[cfg(test)] #[path = "causes_tests.rs"] mod tests;` declared in causes.rs; every function under 50 lines):

- `query_text_keeps_code_shaped_tokens_and_drops_prose`, `query_text_strips_line_numbers_and_dedupes`, `query_text_skips_the_command_echo_of_acceptance_and_contract_outcomes`, `query_text_is_capped_at_2048_bytes`, `query_text_is_none_without_a_failing_outcome_or_a_shaped_token`.
- `a_lexical_hit_is_not_a_cause`, `only_mistakes_entries_are_causes`, `a_medium_confidence_exact_symbol_is_not_a_cause`, `at_most_three_causes_within_1500_bytes`, `a_cause_keeps_its_prevention_and_fix_lines`, `an_entry_without_those_lines_prints_heading_and_pointer`, `a_cause_value_is_flattened_to_one_line` (a newline, backticks and an ESC in the heading and in the Prevention line).
- `real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol`: a temp project (pattern: `project_with_knowledge()`) with `doc/loom/knowledge/mistakes/umask-fixtures.md` whose section quotes `private_fs::trusted_directory` in backticks and has `**Prevention:**` and `**Fix:**` lines, and an architecture section quoting the same symbol; `causes_from_query` with a query holding that token returns the mistakes entry and nothing of the architecture entry; a query of ordinary words returns the empty string.
- `run_bounded_gives_none_after_the_deadline_and_some_before_it`, `a_missing_work_dir_yields_no_section`.
- Every test that calls `causes_from_query` passes `Duration::from_secs(60)`.
- `a_failed_report_ends_with_the_recorded_causes` and `a_passed_report_has_no_causes_section`: call `finished_text` (private in the parent; a child module reaches it with `super::super::finished_text`) over a `tests_wait` fixture, writing the knowledge tree of the previous test into the fixture's temp root (the parent of its `.loom/work` state root).

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 --check loom/src/host_verify/wait_report.rs loom/src/host_verify/wait_report/failure.rs loom/src/host_verify/wait_report/failure_tests.rs loom/src/host_verify/wait_report/causes.rs loom/src/host_verify/wait_report/causes_tests.rs loom/src/context/render.rs loom/src/context/retrieve/capture.rs loom/src/context/retrieve/graph.rs
wc -l loom/src/host_verify/wait_report.rs loom/src/host_verify/wait_report/causes.rs
```

Write the items under "Pinned signatures" first, with their final signatures and visibility; the frozen contract modules name them. The test profile does not compile until every worker has finished: the frozen contract modules name items of workers a-excerpt-core and c-companions. The orchestrator also runs `cargo test --manifest-path loom/Cargo.toml --lib context::` and `--lib commands::knowledge` after you return, for step 6: a test there that pins the semantic freshness or the source window of a knowledge-only pack is a test whose premise step 6 changed; name any you expect in your report. Check your own files with the library build above and with `rustfmt`; errors in a file you do not own are not yours, so name them in your report. The orchestrator runs every test after the last worker returns. A codex unit runs no git and touches nothing under .loom.

## Traps

- Failure output and knowledge text are untrusted by destination. The contract block (worker a-excerpt-core) arrives fenced and sanitized inside the summary; acceptance output is printed indented under its own header. Every value you add is flattened to one line, indented, and sits below a fixed heading, so it cannot start a line that reads as the report's own (`Host job:`, `✗ <label>`, `Run limit:`). Knowledge: mistakes/untrusted-value-boundaries.md, "Enumerate Every PRODUCER of a Rendered Field" (the pointer, the summary and every excerpt line are fields).
- The lookup never fails a report: no `?` on retrieval, no `unwrap`, no panic path, a bound on time. `recorded_causes` returns a `String`, not a `Result`.
- Do not widen the query: no stage description, no log files. Retrieval cost grows with query length (worker_brief.rs about 108-113).
- Strong match means `Confidence::High` with an exact rung. A word match is never printed.
- The report runs inside the stage session sandbox, as the prompt hook does; do not read the knowledge directory yourself, call `retrieve_for_stage`.
- `finished_text` also renders the report for a result a later job returns unchanged (stage gate-autorun): keep the lookup inside it and keep it free of state.
- wait_report.rs must stay under 400 lines and each function under 50; keep a 10% margin after `cargo fmt`. Literal braces in `format!` are doubled; rustdoc links to private items fail `cargo doc -D warnings` (use code spans).
- Record a gotcha with `loom memory note` when the tree contradicts this brief.

## Report

Files changed with the line count of wait_report.rs; every command above and its result; the two timings of step 6 (knowledge only and all); how long the failing-report tests in `tests_wait.rs` take before and after if you could measure it; anything left undone.

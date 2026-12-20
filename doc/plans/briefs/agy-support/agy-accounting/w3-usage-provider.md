# agy-accounting w3: loom usage provider agy

Read doc/plans/briefs/agy-support/common.md first. This brief repeats nothing from it.

## Goal

loom usage reports agy as a third provider: loom usage --provider agy, and agy inside
--provider all, read from loom's own native-worker records of the project (the root
native_threads.rs already loads), one row per answered prompt with direct stage
attribution. Codex scope keeps Codex threads only. Receipts keep their two providers.
The README documents the provider.

## Files you own

loom/src/native_worker/index.rs (the re-export line and the Codex filter of threads_in
only), loom/src/native_worker/index_jobs.rs, loom/src/native_worker/index_tests_jobs.rs,
loom/src/commands/usage/mod.rs, args.rs, provider_types.rs, provider.rs,
provider_report.rs, native_threads.rs, native_threads_tests.rs, agy_provider.rs (new),
agy_provider_tests.rs (new), comparison_token.rs, comparison_validation.rs,
run_evidence.rs, usage_tests.rs, quota_history_tests.rs, sections/attribution/tests.rs,
comparison_rules_tests.rs, run_evidence_provenance_tests.rs (all under
loom/src/commands/usage/); loom/tests/usage_accounting_contracts.rs and
loom/tests/usage_accounting_contracts/support.rs; README.md.

Allowed test changes, each named here and nothing beyond it:
- Every ProviderEventInput struct literal gains `agy_rows: Vec::new()` and
  `agy_diagnostics: ProviderDiagnostics::default()`. There are five besides the production one
  in mod.rs: the test module of provider.rs (:198), usage_tests.rs (:265 and the
  provider_input builder at :278), quota_history_tests.rs (:31) and
  sections/attribution/tests.rs (:220). A filtered library test compiles all of them, so
  none may be left out.
- quota_history_tests.rs: the unavailable-history test asserts the three providers of
  `All` (Task 6).
- comparison_rules_tests.rs, run_evidence_provenance_tests.rs: the new tests of Task 5b.
- usage_accounting_contracts.rs and its support.rs: the dispatch-level test of Task 6b.
The existing assertions of every other test in these files stay as they are.

Read-only: everything else, including receipt_provider.rs (receipts stay Claude and
Codex). Frozen contract: loom/src/commands/usage/agy_contract_tests.rs (add
#[cfg(test)] mod agy_contract_tests; in usage/mod.rs beside attribution_contract_tests at
:348 if the contract session did not).

Other workers edit the crate at the same time (w1 tokens and status data, w2 statistics,
w4 TUI). A compile error in a file you do not own is theirs: rerun later and report it if
it outlasts your own work.

## Pinned interfaces

From agy-worker-lane: Provider { Codex, Agy } and NativeManifest.provider
(loom/src/native_worker/model.rs); NativeEvent::Usage { turn_id, model, effort, input,
cache_read, cache_write, output, thought }; EventRecord { seq: u64, at, event }.

You provide:
- index_jobs.rs: pub struct NativeUsage { pub unit_id: String, pub invocation_id:
  String, pub workspace_root: PathBuf, pub seq: u64, pub at: DateTime<Utc>, pub turn_id:
  String, pub model: String, pub effort: String, pub input: u64, pub cache_read: u64, pub
  cache_write: u64, pub output: u64, pub thought: u64 } and pub fn usage_in(records:
  &StageRecords) -> Vec<NativeUsage>: every Usage event of every unit whose manifest
  provider is Provider::Agy, ordered by at, then invocation_id, then seq. index.rs:311-313
  re-exports it: pub use jobs::{jobs_in, usage_in, NativeJob, NativeUsage}.
- index::threads_in (index.rs:256-276) yields Codex units only. If agy-worker-lane put the
  Codex filter in stage_threads instead, move it into threads_in (stage_threads calls
  threads_in at :251-253). w1 relies on this.
- provider_types.rs: Provider gains Agy (name() "agy"; serde kebab-case gives "agy");
  SourceKind gains AgyNative ("agy-native").
- args.rs: ProviderSelection gains Agy; includes() maps Agy to Provider::Agy; All includes
  it. includes() today matches only the Claude and Codex pairs, so the Agy arm is not
  compiler-flagged: the frozen contract agy-selection-includes-agy checks
  ProviderSelection::Agy.includes(Provider::Agy) and that Codex and Claude selections exclude
  Agy. The default stays Claude (:104-106). Update the --provider doc comment.
- native_threads.rs: pub(super) struct StageUsage { pub(super) stage_id: String,
  pub(super) row: crate::native_worker::index::NativeUsage }; NativeThreads gains
  pub(super) agy_usage: Vec<StageUsage>, filled in load() (:22-46) from
  index::usage_in(&records) beside threads_in. pub(super) fn root_absent(&self) -> bool
  if agy_provider needs it.
- agy_provider.rs (mod agy_provider in usage/mod.rs): pub(super) fn normalize(threads:
  &NativeThreads, range: &TimeRange, selected_stages: Option<&HashSet<String>>) ->
  (Vec<NormalizedEvent>, ProviderDiagnostics). Row per StageUsage with range.includes(at)
  and, when selected_stages is Some, the stage in it:
  provider Agy; event_timestamp at; source_kind AgyNative; request_id
  Some("<invocation_id>:<turn_id>"); source_ordinal seq as usize; model, or "unknown"
  when empty; project super::provider_normalization::project_basename(Some(&workspace_root));
  attribution { scope "main", role Some("agy"), stage_id Some(stage), loom_session_id None,
  stage_state Known }; provenance MeasuredCanonical, or ZeroUsage for an all-zero vector
  (as codex_provider.rs:270-278 decides); observation_count 1; changed_usage_fields 0;
  first_observed_in_range false; true_fresh_start None; tool_names empty;
  codex_thread_id None; codex_thread_conflict false.
  tokens (ProviderTokenVector, every sum saturating): input_tokens Some(input +
  cache_read + cache_write), fresh_input_tokens Some(input), cache_read_input_tokens
  Some(cache_read), cache_creation_input_tokens Some(cache_write), cache_write_5m and 1h
  None, output_tokens Some(output), thinking_output_tokens Some(thought) (None and
  diagnostics.invalid_thinking_rows += 1 when thought > output), resident_input_tokens
  Some(input_tokens), total_tokens Some(input_tokens + output).
  Diagnostics: files_seen = distinct invocations among the rows read; unreadable_files =
  threads.unreadable_files; missing_roots 1 when the root is absent (the --all case and
  a project with no .loom/work). normalize receives no unavailable flag (the frozen contract
  calls it with three arguments): an unresolved plan reaches it as Some(empty set), the same
  as a plan that resolves to an empty intersection, so only the caller can tell them apart.
  provider.rs sets agy_diagnostics.selection_unavailable (Task 4).
- provider.rs ProviderEventInput (:14-28) gains pub(crate) agy_rows: Vec<NormalizedEvent>
  and pub(crate) agy_diagnostics: ProviderDiagnostics, computed in mod.rs normalize_usage
  (:152-196) by agy_provider::normalize when the selection includes Agy (empty otherwise).
  Pass the rows and diagnostics rather than NativeThreads: NativeThreads is pub(super) and
  a pub(crate) field of that type trips the private_interfaces lint.

## Tasks

1. index_jobs.rs usage_in, the re-export, the threads_in check; tests in
   index_tests_jobs.rs: a Codex unit yields no usage; an agy unit with two Usage events
   yields two in order; an agy unit's ThreadStarted is not in threads_in. Seed invocations
   as loom/src/native_worker/testkit/seed.rs:8-33 does, with provider: Provider::Agy.
2. provider_types.rs, args.rs as pinned.
3. native_threads.rs and agy_provider.rs as pinned. Tests in native_threads_tests.rs (agy
   usage collected per stage; an agy thread never reaches threads) and agy_provider_tests.rs
   (range filter; stage selection; thought > output; zero usage; absent root gives
   missing_roots 1 and no rows).
4. provider.rs: rows.extend(input.agy_rows) when the selection includes Agy, and, beside the
   Claude line `claude_diagnostics.selection_unavailable = usize::from(input.selection_unavailable)`
   (:51), `agy_diagnostics.selection_unavailable = usize::from(input.selection_unavailable)`
   (completeness.rs:90 turns it into the reason "selection-unavailable"). mod.rs computes the
   rows with the `selected_stages` it already holds (session_stage_filter returns Some(empty)
   for both an unresolved plan, flag true, and a plan whose stage filter selects nothing,
   flag false). Tests: agy_provider_tests.rs `empty_stage_selection_reads_no_rows` (Some(empty
   set) over a root holding one usage row: no rows, selection_unavailable 0), and in
   usage_tests.rs `unresolved_plan_marks_agy_selection_unavailable` (normalize_provider_events
   with selection Agy, selection_unavailable true: the Agy report's diagnostics
   selection_unavailable is 1 and its completeness reasons hold "selection-unavailable") and
   `empty_intersection_does_not_mark_agy_unavailable` (same input with the flag false and
   selected_stages Some(empty): reasons lack it). Then:
   merge_receipts (:122-150) takes an agy diagnostics argument for its Agy arms (receipts
   never produce Agy, see receipt_provider.rs:222-227, but the match must be total);
   selected_reports (:152-170) pushes an Agy report built with provider_report::build.
5b. comparison_validation.rs validate_vectors (:226-235) rejects `vectors.len() > 2` besides
   the per-vector checks, so a run assigned to Claude, Codex and agy is marked
   "invalid-token-vector" even when every vector is valid. Delete the length clause: the map is
   keyed by Provider, and provider_evidence_matches (:196-215) already refuses keys outside the
   assigned set ("provider-evidence-mismatch", and equality when accounting_complete). Tests in
   comparison_rules_tests.rs, built like codex_fixture (:249-270) on the valid_improvement
   fixture, both sides:
   - `three_provider_run_has_no_invalid_token_vector`: three assignments (claude, codex, agy),
     provider_tokens with the fixture's claude vector, a valid Codex vector (codex_fixture's) and
     the agy vector { input_tokens 530, fresh_input_tokens 100, cache_creation_input_tokens 30,
     cache_read_input_tokens 400, cache_write_5m_input_tokens null,
     cache_write_1h_input_tokens null, output_tokens 50, thinking_output_tokens 20,
     resident_input_tokens 530, total_tokens 580 }, quota_observations null: reason_codes holds
     neither "invalid-token-vector" nor "provider-evidence-mismatch".
   - `malformed_agy_vector_is_still_invalid`: the same run with the agy total_tokens 581 (input
     plus output no longer matches), and a second case with agy thinking_output_tokens 51 over
     output 50: each reads "invalid-token-vector". This is the negative test the cap's removal
     must not lose; the tests before this change carry no assertion that the reason is present.
   - `vector_for_an_unassigned_provider_is_a_mismatch`: assignments claude and codex with an
     agy vector present: "provider-evidence-mismatch".
   In run_evidence_provenance_tests.rs (reuses row(), ledger() and codex_comparison_reasons'
   fixture pattern at :68-80): `three_provider_rows_sum_and_compare`: a ledger of one measured
   Claude, one Codex and one agy row (agy: input_tokens 530 and the vector above), assigned
   {Claude, Codex, Agy}; provider_tokens returns three vectors and the agy one has
   cache_creation_input_tokens Some(30) and fresh_input_tokens Some(100); the three vectors put
   into the fixture's provider_tokens give no "invalid-token-vector" (the round trip from the
   producer to the validator).
5. Arms the compiler flags: comparison_token.rs:68-85 and comparison_validation.rs:239-251
   and run_evidence.rs:175-187 treat Agy as Codex (Provider::Codex | Provider::Agy): its
   input already holds cache reads and writes.
6. Sites the compiler does not flag, each with a test: provider_report.rs:173-189
   tool_counts lists AgyNative with the sources that carry no tool names; mod.rs
   attach_quota_history (:297-312) adds Provider::Agy (agy-quota gives the "agy" quota
   history); args.rs includes() for Agy and All.
   attach_quota_history today emits one history per selected provider from a two-entry array,
   so `All` yields three entries once Agy is added in the order Claude, Codex, Agy.
   quota_history_tests.rs `unavailable_history_is_explicit_for_each_selected_provider` pins
   `providers.len() == 2` (:146): change it to assert the serialized provider names equal
   ["claude", "codex", "agy"] in that order and every entry Unavailable with no points. Add
   `agy_selection_has_only_the_agy_history` (selection Agy, no work root: exactly one
   entry, "agy", Unavailable) and `agy_history_is_read_from_the_agy_quota_file` (a temporary
   root holding quota/history/agy.jsonl written by the existing write_history helper with
   provider "agy": the entry's source is Read and carries the point). The Claude-only test
   `missing_history_remains_missing_without_zero_usage_claim` stays as it is.
6b. A dispatch-level test of `loom usage` over an agy worker journal, so integration-verify
   exercises more than the parser. Add to loom/tests/usage_accounting_contracts.rs
   `agy_worker_journal_reaches_loom_usage_json`, with a fixture helper in
   usage_accounting_contracts/support.rs: `write_agy_worker(project, stage, session, turns)`.
   It builds a NativeManifest as loom/tests/test_support/native_thread.rs does but with
   provider: loom::native_worker::model::Provider::Agy, model "gemini-helium", effort "high" and
   a unique unit_id, creates the invocation with create_invocation under
   project/.loom/work, then appends ThreadStarted { thread_id: session } and one
   NativeEvent::Usage { turn_id, model, effort, input, cache_read, cache_write, output,
   thought } per turn with EventLog::open(&dir).append. The test (temp HOME and LOOM_HOME of
   Scratch, so no operator state is read; no real agy is started) seeds one agy invocation of
   stage "alpha" with turns p1 { input 100, cache_read 400, cache_write 30, output 50, thought
   20 } and p2 { input 10, cache_read 0, cache_write 0, output 5, thought 0 } and a Codex native
   thread of stage "alpha" (write_native_thread), then runs scratch.usage(["--project", project,
   "--provider", "agy", "--since", <now minus one hour, RFC 3339>]) through the built binary
   (helpers::loom_cmd, the real dispatch path in cli/dispatch.rs). It asserts: the report's
   provider_ledger.providers holds exactly one entry, "agy", with output total 55 and
   completeness state "measured"; provider_ledger.rows holds two rows with
   provider "agy", source_kind "agy-native", request_id ending ":p1" and ":p2", stage_id
   "alpha", thinking_output_tokens 20 and 0, and input_tokens 530 and 10; no row has provider
   "codex"; a second run with --provider all lists providers claude, codex, agy in that order
   with the agy output total still 55 and the Codex entry unchanged; a third run with --stage
   other-stage has no row with provider "agy". A fourth run with --all asserts the agy entry's
   diagnostics.missing_roots is 1 (--all reads no project root) and no agy rows. Every run
   passes --claude-root and --codex-root pointing at empty Scratch directories, as codex_run
   does. Assertions use the helpers provider(), output_total(), state() and diagnostic() of
   support.rs. Wrong behaviour rejected: a provider that parses but never reaches the
   dispatcher's selection, an agy row attributed to the wrong stage, thought added to output,
   and a Codex thread read as agy.
7. README.md: line 556 (loom usage reports Claude, Codex and agy separately), the Token
   flow paragraph at :689 (agy workers are read from loom's own journal), the grammar at
   :819 (--provider claude|codex|agy|all), and :880 (project-scoped agy usage comes from
   the project's native worker records; --all reports agy as missing roots). Plain words,
   no new section.
8. rustfmt --edition 2021 <your edited .rs files>.

## Traps

- doc/loom/knowledge/architecture/token-accounting-and-receipts.md, "Provider Ledger
  (loom usage)": providers stay separate and unknown is not zero; agy vectors are never
  added to Codex ones.
- doc/loom/knowledge/mistakes/test-sweep-and-fixture-discipline.md, "Cross-surface test
  accessed private state": assert on NormalizedEvent and diagnostics, not on internals.
- doc/loom/knowledge/mistakes/retrieval-adoption-delivery.md, "Formatting Named Files With
  cargo fmt --manifest-path Is Blocked for a Subagent".
- A new enum variant is caught by the compiler only in a match; a list like [Claude, Codex]
  or a matches! is not. Run rg -n 'Provider::Codex|SourceKind::Codex|ProviderSelection::'
  loom/src and account for every hit in your report.

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
cargo test --manifest-path loom/Cargo.toml --lib commands::usage
cargo test --manifest-path loom/Cargo.toml --test usage_accounting_contracts
rustfmt --edition 2021 <your edited .rs files>
```

Never the full suite. Record mistakes and decisions with loom memory note / loom memory
decision; never edit doc/loom/knowledge.

## Report

Files changed; tests added, each with the wrong behaviour it rejects; each command's
result; whether threads_in needed the Codex filter; every Provider list or matches! site
you changed or left, with why.

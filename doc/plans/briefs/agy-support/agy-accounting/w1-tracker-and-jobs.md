# agy-accounting w1: tracker, plan totals, working column, dashboard job wire

Read doc/plans/briefs/agy-support/common.md first. This brief repeats nothing from it.

## Goal

The live token tracker counts agy workers: each agy invocation whose session id is
recorded becomes one tracker source that reads the invocation's own journal
(events.jsonl) and adds each Usage event as it is. agy shows as AgentKind::Agy, the lane
"agy", and a fourth working column. The dashboard job wire carries the provider.

## Files you own

loom/src/tokens/mod.rs, model.rs, model_tests.rs, agy_line.rs (new), agy_line_tests.rs
(new), discover.rs, discover_agy.rs (new), discover_agy_tests.rs (new), accumulate.rs,
accumulate_tests_models.rs, flow_build.rs, flow_build_tests.rs, plan_totals.rs,
plan_totals_tests.rs, working.rs, working_tests.rs, checkpoint.rs, checkpoint_tests.rs,
tests_fixture.rs (all under loom/src/tokens/), loom/src/status/data/codex_jobs.rs,
codex_jobs_tests.rs, sanitize_token_flow.rs, sanitize_token_flow_tests.rs, and
loom/tests/token_flow_contracts.rs (one literal: the working object of
collector_flattens_flow_strings, near :261, gains `"agy": [0]`; no assertion changes. The
working schema is strict, so the literal fails to parse without the key).

Read-only: everything else. Frozen contracts (never edit): loom/src/tokens/agy_line/contract_tests.rs,
loom/src/tokens/discover_agy/contract_tests.rs, and every other contract file of the stage.
Add the #[cfg(test)] mod contract_tests; line in agy_line.rs and discover_agy.rs if the
contract session did not.

Other workers edit the crate at the same time: w2 (plan and global statistics, the
fixture builders under loom/src/commands/status/web/), w3 (loom usage,
loom/src/native_worker/index_jobs.rs and index.rs), w4 (TUI tokens pane). The crate
compiles once each has added its arms and fields; a compile error in a file you do not own
is theirs: rerun a few minutes later and report it if it outlasts your own work.

## Pinned interfaces

From agy-worker-lane (in the tree when you start): Provider { Codex, Agy } and
NativeManifest.provider in loom/src/native_worker/model.rs; NativeEvent::Usage and
NativeEvent::ThreadStarted (agy session id); NativeJob.provider in
loom/src/native_worker/index_jobs.rs; index::threads_in yields Codex units only (w3
guarantees this; if you see agy threads in it, report to w3's owner, the stage's main
agent).

You provide (exact, others build on them):
- tokens/model.rs: AgentKind gains Agy (serde kebab-case "agy"); WorkingCounts gains
  pub agy: Vec<u32> after codex, same length as main.
- tokens/agy_line.rs, declared pub(crate) mod agy_line in tokens/mod.rs: pub(crate) enum
  AgyLine { Usage { timestamp: i64, model: String, effort: String, usage: TokenUsage },
  Other, Unreadable } and pub(crate) fn parse_line(line: &str) -> AgyLine. Parse the line
  as crate::native_worker::model::EventRecord. NativeEvent::Usage gives Usage with
  timestamp record.at.timestamp(), model and effort as written, and usage TokenUsage {
  input, cache_write, cache_read, output } taken field by field from the event; thought
  is not added (it is inside output). Any other record is Other. A line that fails to
  parse is Unreadable when it contains "kind":"usage", else Other.
- tokens/discover_agy.rs, declared mod discover_agy in tokens/mod.rs: pub(super) fn
  agy_source(stage_id: &str, job: &crate::native_worker::index::NativeJob, work_root:
  &Path) -> Option<Source>. Some only when job.provider is Provider::Agy and thread_id is
  Some(session) with crate::agent_state::is_safe_id(session). key "agy-<session>"
  (constant AGY_PREFIX = "agy-"), kind AgentKind::Agy, path
  crate::native_worker::store::invocation_dir(work_root, stage_id, &job.invocation_id)
  joined with "events.jsonl", agent_type None, parent None, unit Some(NativeUnit { unit_id,
  model, effort }) from the job.
- tokens/plan_totals.rs: pub const AGY_LANE: &str = "agy"; lane(AgentKind::Agy) returns it.
- tokens/checkpoint.rs: CHECKPOINT_VERSION 8.
- status/data/codex_jobs.rs: CodexJob gains pub provider: Provider as its first field,
  copied in From<NativeJob>; the field needs no flattening (an enum).

## Tasks

1. Types first, so the other workers can build: AgentKind::Agy (tokens/model.rs:106-112),
   WorkingCounts.agy (tokens/model.rs:157-162), CodexJob.provider
   (status/data/codex_jobs.rs:16 and the From impl at :31). Then fix every match and
   literal in your files the compiler names.
2. agy_line.rs as pinned, with loom/src/tokens/codex_line.rs:57-86 as the model for
   shape. Tests in agy_line_tests.rs (wire it with #[cfg(test)] #[path] like
   loom/src/tokens/flow_build.rs:287): usage line; ThreadStarted line; a Terminal line;
   a truncated usage line (Unreadable); a truncated non-usage line (Other); a model or
   effort with control characters is passed through and cleaned later by visible().
3. accumulate.rs: the ingest match at :117-122 gains AgentKind::Agy => self.ingest_agy(line).
   ingest_agy calls the parser as the qualified path `agy_line::parse_line(line)` (as the
   Codex arm writes `codex_line::parse_line(`; the stage's wiring check matches that text):
   on Usage set self.model = visible(&model), self.effort = visible(&effort),
   then self.add(timestamp, &usage) (add at :226 skips a zero usage); Unreadable calls
   count_unreadable; Other does nothing. No baseline and no codex_total use. The unit
   fallback in add_model_usage (:242-280) already covers an empty model. Keep the file
   under 400 lines. Tests in accumulate_tests_models.rs: two usage lines add up; a model
   in the event wins over the unit's; an empty model books under the unit's model.
4. discover.rs: change all_stage_threads (:183-199) so each stage's records are read
   once with crate::native_worker::index::load_stage(work_root, stage); Codex threads come
   from index::threads_in(&records) exactly as stage_threads gave them (the first-claim
   dedupe stays), and the agy sources from index::jobs_in(&records) through
   discover_agy::agy_source. Feed the agy sources into the same list discover() returns,
   so the existing dedupe by path and by (stage, key) covers them. discover.rs is at 343
   lines: put any new helper in discover_agy.rs. Tests in discover_agy_tests.rs (wired by
   #[cfg(test)] #[path] in discover_agy.rs): a started agy invocation gives one source
   with key agy-<session> and the events.jsonl path; one without ThreadStarted gives none;
   a session id that fails is_safe_id gives none; a Codex invocation gives no agy source.
   Build invocations as loom/src/native_worker/testkit/seed.rs:8-33 does, with provider:
   Provider::Agy; you may add a helper Fixture::add_agy_invocation(stage, session:
   Option<&str>) -> PathBuf to tests_fixture.rs (beside add_codex_thread at :164).
5. flow_build.rs: kind_rank (:156-162) gives Agy 3; short_id (:166-173) gives Agy the
   AGY_PREFIX with the Codex cut rule (SHORT_ID_CHARS). Tests in flow_build_tests.rs: an
   agy agent's id is agy-<8 chars> and it orders after Codex.
6. plan_totals.rs: AGY_LANE and the lane() arm (:74-79). Test: an agy agent's tokens land
   in a ModelUsage with lane "agy" and do not merge into the codex lane for the same model.
   The frozen contract agy-worker-tokens-reach-the-flow also reads the plan totals and the
   working series: the plan totals hold a model row with lane "agy" and the agy token sums, and
   the working series' agy column has a non-zero bucket. Make that so (your tests here prove
   each half separately).
7. working.rs: the agy column everywhere the codex one is: the is_sound column check
   (:64-77), record()'s found array (:108-112, now [u32; 4]), set() and its columns array
   (:139-164), extend_back (:182-186), halve (:222-227), working_counts' literal
   (:261-265) and the kind match (:270-274). is_sound and the arrays are not checked by
   the compiler: a column left out of is_sound drops or keeps a bad history silently, so
   add a test per site in working_tests.rs: a history whose agy column is shorter than
   main is unsound; an agy agent active in a bucket counts in agy only; halve and
   extend_back keep the agy column aligned.
8. checkpoint.rs: CHECKPOINT_VERSION 7 -> 8 (:16). checkpoint_tests.rs: literals gain agy;
   a version-7 checkpoint is discarded (the existing rule; assert it with 7).
9. status/data/sanitize_token_flow.rs: the array of columns aligned to the plan series
   length (:38-44) gains agy (not compiler-checked). Test in sanitize_token_flow_tests.rs:
   an agy column longer than the plan series comes back cut to the series length, as the
   codex column does.
10. tokens/model_tests.rs:70: the AgentKind wire list gains Agy -> "agy".
11. Format your files with rustfmt --edition 2021 <paths> after your last edit.

## Reading the journal while loom writes it

The journal is append-only, written with write_all and sync_all per event
(loom/src/native_worker/store.rs:258). Repair moves an unfinished last line aside and
truncates the file (loom/src/native_worker/store_repair.rs). The tracker's reader
(loom/src/tokens/source_read.rs) already restarts a source from offset 0 with fresh totals
when the inode changes or the length drops below the cursor, and never reads an unfinished
last line except as whole JSON in the final pass. Confirm this against source_read.rs and
accumulate.rs:103-114 and add one test in discover_agy_tests.rs: a journal truncated below
the cursor and rewritten with the same two usage events gives the same totals as before,
not double. If the reader does not behave this way, stop and report; do not change
source_read.rs.

## Traps

- doc/loom/knowledge/concerns/global-statistics-followups.md, "Proposed Checks for
  Repeated Mistakes": a new struct field breaks literals outside your files. Run
  rg -n 'WorkingCounts \{|CodexJob \{' loom/src and report every site you do not own;
  the known ones belong to w2 and w4.
- doc/loom/knowledge/concerns/token-accounting-and-proof-defects.md, "Token Flow Gaps":
  a source without a recorded thread is not discovered; agy keeps that rule (no source
  before ThreadStarted, so no empty row keyed by the invocation id).
- doc/loom/knowledge/mistakes/test-sweep-and-fixture-discipline.md, "Cargo commands from
  repository root" and "Concurrent test edits missed formatting".
- doc/loom/knowledge/mistakes/retrieval-adoption-delivery.md, "Formatting Named Files With
  cargo fmt --manifest-path Is Blocked for a Subagent": use rustfmt.

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib tokens::
cargo test --manifest-path loom/Cargo.toml --lib status::data
cargo test --manifest-path loom/Cargo.toml --test token_flow_contracts
rustfmt --edition 2021 <your edited .rs files>
```

Never the full suite. Record mistakes and decisions with loom memory note / loom memory
decision; never edit doc/loom/knowledge.

## Report

Files changed; the tests you added, each with the wrong behaviour it rejects; the
result of each command; every literal or match site outside your files that the new
variant or fields break; whether threads_in was Codex-only when you started.

# W4 CLI, wait and views: agy selectors end to end

Tier: sonnet, effort medium. Starts after W0 returned, in parallel with W1 to W3 and W5.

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

`loom subagents start --provider agy ...` builds a valid agy start, and `watch`, `status`,
`result`, `message` and `cancel` accept `agy:<unit-id>`. A selector whose provider does not
match the unit's record is refused with a message that names the right selector. Every
Codex output stays byte-identical (tests in this directory pin it).

## Files you own

loom/src/commands/subagents/: native_args.rs, native_start.rs, native_control.rs,
native_view.rs, render_native.rs, fix_lane.rs, fix_lane_tests.rs, mod.rs, and the
non-contract tests native_cli_tests.rs, native_cli_control_tests.rs,
native_cli_parse_tests.rs, native_cli_view_tests.rs, native_cli_release_tests.rs,
native_cli_e2e_tests.rs, render_native_tests.rs;
loom/src/commands/subagents/wait/: model.rs, native.rs, identity.rs, engine.rs, output.rs,
mod.rs, evidence.rs, stall.rs and their non-contract tests (native_tests.rs, tests.rs,
stall_tests.rs, identity_tests.rs, engine_tests.rs).

Also yours (new): loom/tests/integration/subagents_dispatch_e2e.rs, and one line
`pub mod subagents_dispatch_e2e;` in loom/tests/integration/mod.rs (task 9).

Read only: the frozen contract files in these directories
(native_cli_fix_lane_contract_tests.rs, wait/native_contract_tests.rs,
wait/progress_contract_tests.rs, native_provider_contract_tests.rs).

## Pinned interfaces

From W0 (already in the tree): `Provider` with `as_str`, `FromStr`, `parse_selector`, `selector`;
`NativeManifest::provider`; `Predecessor::provider`; `WorkerControlPayload::Start::provider`.
From W3 (in parallel): the start payload's `after` holds full selectors (`"codex:a"`,
`"agy:b"`) forwarded verbatim; admission refuses a selector naming the wrong provider.
From stage agy-boundary: `crate::agy::{resolve_agy_model, agy_efforts, AGY_MODELS}`.

You give: `WorkerKind::Agy` (wait/model.rs:19) and the selector rules below.

## Tasks

1. native_args.rs:7: `value_parser = ["codex", "agy"]`; :17-19 the `--after` help and
   value name say `<provider>:<unit-id>`. `parse_worker` (:102-108) returns
   `(Provider, String)` via `Provider::parse_selector` plus `validate_unit_id`; the
   refusal becomes "--worker must be codex:<unit-id> or agy:<unit-id>, got '<value>'"
   (check which tests pin the old text and update them; frozen ones must keep passing).
   Every caller keeps the parsed provider: it goes into the payload and the request, never
   dropped. native_start.rs:218 (Message payload), native_control.rs:125 (Cancel payload) and
   :149 (CancelRequestIn) carry `provider: Provider::Codex` from W0; replace each with the
   provider `parse_worker` returned, so `message --worker agy:u1` and `cancel --worker agy:u1`
   (session and operator) emit/pass `Provider::Agy`. Admission (W3) compares it with the
   record where the file is written; the CLI does no record lookup for message or cancel.
2. native_start.rs:69-119: `start_payload` validates by provider: Codex exactly as today;
   agy: `resolve_agy_model` (exact family, refuse "unknown agy model '<m>'; use one of
   gemini-helium, gemini-4-neon, gemini-4-carbon") and `agy_efforts(model)`. `provider` in
   the payload comes from the parsed flag. `predecessor_units` accepts both prefixes,
   forwards the selector verbatim, and refuses self and repeats as today. It does NOT look the
   predecessor up: the start runs in a stage session, which has no work directory to read
   records from (`start_in` has only `site.cwd`; `run_cancel` passes an empty work directory for the
   same reason), so a wrong-prefix `--after` is judged by the daemon in admission (W3's
   `resolve_one`, text "--after <selector> does not match the unit's provider; use
   <provider>:<unit>"). `start_in` passes the provider to fix_lane.
3. fix_lane.rs: `refusal(context, provider)`; the texts at :20-29 print the provider's
   name where they print "codex"; the Codex text stays byte-identical
   (native_cli_fix_lane_contract_tests.rs is frozen). Module doc: both providers write
   first implementations only.
4. Selector binding: every command that reads a record (native_view.rs:58-84
   `read_state`, native_control.rs cancel and release paths around :141, wait/native.rs:170
   `bind`) loads the unit by id and refuses when `manifest.provider` differs from the
   selector's provider, exit code `EXIT_REFUSED` (3) for the CLI views, with
   `crate::native_worker::model::provider_mismatch(selector_provider, manifest.provider, unit)`
   (W0 pinned the text: "<selector> does not match the unit's provider; use --worker
   <provider>:<unit>"; do not format it a second time). A missing record
   says "no native worker record for <selector> in stage <stage>".
5. Display: every place that prints `codex:{unit}` for a worker prints
   `manifest.provider.selector(unit)` (native_view.rs:127, :170, :275; render_native.rs:46,
   :113; wait/native.rs:128 uses `predecessor.provider`). render_native.rs:48 agent type is
   `"native-codex"` or `"native-agy"`. Codex output is unchanged.
6. wait/model.rs:19-45: `WorkerKind::Agy`; `WorkerSpec::from_str` accepts `agy:<id>` and its
   error lists claude, codex and agy. Every match on WorkerKind treats Agy as a native
   worker exactly like Codex: wait/identity.rs:50-51 (bind through `native::bind` with the
   expected provider), :67 message, :176 "every worker is a native worker";
   wait/evidence.rs:29; wait/engine.rs:201-207 (name "agy"); wait/output.rs:119-131;
   wait/mod.rs:117 help text names agy, :244 `matches!(kind, Codex | Agy)`. wait/native.rs:134-147
   `provider_progress_at` also counts `NativeEvent::Usage` as provider progress. The stall
   outcome (exit 6, wait/stall.rs) reaches an agy worker through the same native path: check
   that nothing in stall.rs or model.rs tests `WorkerKind::Codex` alone, and make the stall.rs
   doc (:9) say "a native worker". The fix-lane refusal (task 3) applies to both providers.
   Texts that name a Codex worker for both providers become "native worker": wait/identity.rs:176
   (its test identity_tests.rs:147 asserts `contains("native Codex worker")`; assert the new
   text), the doc comments at wait/model.rs:83 and wait/mod.rs:190 and :225. List in your report
   every "native Codex worker" hit left in loom/src/commands/subagents with its reason.
7. mod.rs:100-160 (it keeps the `#[cfg(test)] mod native_provider_contract_tests;` line the
   contract session's scaffold added; add it only if absent): help texts say "native worker" and name `agy:<unit-id>` beside
   `codex:<unit-id>`; the start help names `--provider codex|agy`.
8. Unit tests (names binding):
   - native_cli_tests.rs `agy_start_payload_carries_provider_model_and_effort`: valid agy starts
     for the documented pairs (gemini-helium/high, gemini-4-neon/medium) and for a non-default
     valid pair (gemini-4-carbon with effort low); the payload captured by the fake sink has
     `provider: Agy` and exactly the model and effort given. A start never substitutes a
     default: StartArgs requires both flags and the documented pairs are recommendations, not
     settings.
   - `agy_start_refuses_bad_pairs`: unknown model, carbon with xhigh, a Codex model under
     agy, an agy model under codex; each refusal exits 3 and the sink holds no request.
   - `cross_provider_after_is_forwarded_verbatim`: `--after codex:a --after agy:b` reach the
     payload as given; `--after agy:a` naming the unit itself and a repeated selector are
     refused. No record is read (the wrong-prefix `--after` case is W3's admission test
     `an_after_selector_is_judged_by_the_daemon_alone`).
   - native_cli_control_tests.rs `message_and_cancel_payloads_carry_the_selector_provider`:
     `--worker agy:u1` gives `Message` and `Cancel` payloads with `provider: Agy`, `codex:u1`
     gives Codex.
   - `operator_cancel_with_the_wrong_prefix_writes_no_cancel_file`: an agy record on disk
     (`testkit::agy_invocation()`), `cancel_in` operator path with `--worker codex:u1`: exit 3,
     the text names `use --worker agy:u1`, and `control/cancel.json` does not exist; with
     `agy:u1` the file is written. It fails if the provider is dropped before admission.
   - status, result and watch bind on an agy record with `agy:` and refuse `codex:` (exit 3,
     right selector named); render shows `agy:<unit>` and `native-agy`; WorkerSpec parsing.
   Fixtures: `testkit::agy_invocation()` (pattern
   loom/src/commands/subagents/native_cli_e2e_tests.rs:12-60) or the manifest helpers of
   native_cli_tests.rs:131-160 with `provider: Provider::Agy`.
9. Dispatch-level test (the unit tests above call `start_in` and `cancel_in` with injected
   sites; `EnvSnapshot::from_process_env` returns an empty snapshot under cfg(test)
   (relay/emit.rs:80), so only the real binary exercises `cli::dispatch` ->
   `subagents::execute` -> `run_start`). Add loom/tests/integration/subagents_dispatch_e2e.rs
   (declare it in loom/tests/integration/mod.rs beside `pub mod relay_control_e2e;`). Pattern:
   loom/tests/integration/relay_control_e2e.rs:93-140 (`helpers::init_test_repo`,
   `tempdir_outside_tmp`, `create_scratch_dir`, `helpers::loom_cmd()` with the LOOM_SESSION_ID,
   LOOM_STAGE_ID, LOOM_SESSION_TYPE=stage, LOOM_SCRATCH_DIR, LOOM_WORK_DIR, LOOM_WORKTREE_PATH,
   XDG_RUNTIME_DIR and HOME variables, cwd the worktree). `RelayContext::check` needs only that
   scratch directory, the worktree as cwd and a matching stage id; no session record, pid entry
   or hook is needed. A relay ticket is `<scratch>/<id>.req`: read it with
   `loom::relay::Ticket::decode` and decode `payload` as `loom::relay::WorkerControlPayload`.
   Tests (names binding; each runs the built binary with temp state only, no real login):
   - `start_with_provider_agy_emits_the_agy_pair`: `loom subagents start --provider agy --unit-id
     u1 --brief <abs brief> --model gemini-4-carbon --effort low --after codex:a --after agy:b`
     exits 0, prints a `subagents:control` relay line, and the ticket payload equals `Start {
     unit_id: u1, brief_path, brief_sha256: <sha256 of the brief>, model: gemini-4-carbon,
     effort: low, after: [codex:a, agy:b], provider: Agy }`. It fails for a CLI that drops
     `--provider`, rewrites the pair to the documented default, or strips the `after` prefixes.
   - `start_codex_ticket_is_unchanged`: the same command with `--provider codex --model
     gpt-6.1-terra --effort high` has provider Codex and no `after` key in the raw payload JSON.
   - `start_refuses_a_codex_model_under_agy`: exit 3, stderr contains "unknown agy model", and
     the scratch directory holds no `.req` file.
   - `message_and_cancel_tickets_carry_the_selector_provider`: `message --worker agy:u1
     --invocation inv-<32 hex> --delivery steer --message-id msg-<32 hex> --text hi` and
     `cancel --worker agy:u1 --invocation inv-<32 hex> --reason stop` emit payloads with
     provider Agy; the same with `codex:u1` give Codex.
   - `operator_cancel_and_status_refuse_the_wrong_prefix`: no session variables, cwd a repo
     whose `.loom/work` holds an agy record created with `loom::native_worker::store::
     create_invocation` (a `NativeManifest` literal with `provider: Provider::Agy`, phase
     Admitted); `cancel --stage s --worker codex:u1 --reason r` exits 3, names `agy:u1` and
     leaves no `control/cancel.json`; `--worker agy:u1` exits 0 and the file exists;
     `status --worker codex:u1 --stage s` exits 3 and `agy:u1` exits 0 with `worker: agy:u1`.

## Traps

- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "`loom subagents watch --worker
  codex:<unit>` Can Report "unknown" With Exit 0": binding must find the unit's current
  record; do not loosen the bind to "any unit with this id".
- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Counts and Display Text That
  Changed a Public Contract": list every changed text in your report.
- The dashboard job wire (loom/src/status/data/codex_jobs.rs) is stage agy-accounting's;
  do not touch it.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents
cargo test --manifest-path loom/Cargo.toml --test subagent_owned_wait
cargo test --manifest-path loom/Cargo.toml --test integration -- subagents_dispatch_e2e
cargo test --manifest-path loom/Cargo.toml --test queued_native_wait_contracts
```

## Report

Files changed, every user-visible text you changed (old and new), test results.

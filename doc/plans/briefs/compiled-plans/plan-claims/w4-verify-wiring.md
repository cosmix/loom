Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w4-verify-wiring: the claim checks inside `loom plan verify` (P6)

Stage `plan-claims`, worker `w4-verify-wiring`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (about 30 minutes). Builds decision P6 (design G6). Runs beside w1-git-tree, w2-paths and w3-symbols; you call their functions through the signatures pinned by stage `compiled-skeleton` (`resolve_claims`, `unowned_consumers`, `GitTree::at_head`), so you compile beside them. If your tests fail only because the code of w1, w2 or w3 is missing, finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Files you own

- `loom/src/plan_check/claims.rs` (new; the main agent created it holding `ClaimFindings` and `claim_findings` with an empty body)
- `loom/src/plan_check/claims_tests.rs` (new; add `#[cfg(test)] mod claims_tests;` to `mod.rs`)
- `loom/src/plan_check/mod.rs` (the module lines only)
- `loom/src/plan_check/report.rs` (the call in `validate()` and a private helper beside it)
- `web/src/plan/files/plan/validation-list.tsx`, `web/src/plan/editor/validation-panel.tsx` (the bucket lists)
- `web/src/plan/editor/validation-panel.test.tsx`, `web/src/plan/files/doc-heading-view.test.tsx` (their warnings literals and one new assertion)
- `web/src/plan/api/fixtures/files-doc-plan.json`, `files-validation.json`, `files-save-saved.json`, `files-save-invalid.json` (the `warnings` object; only when it lacks `consumers` at the stage base)

You own none of `loom/src/plan_check/checks.rs`, `loom/src/plan_server/files/validate.rs`, `web/src/plan/api/schema-files.ts`, `loom/src/commands/plan/verify/tests.rs` or `loom/tests/integration/plan_verify.rs`: stage `compiled-skeleton` (worker w5-seams) builds the bucket `consumers` at every site that lists the buckets (`VerifyWarnings.consumers`, `sections()` with five entries, `total()`, the literal in `checks.rs`, `ValidationWarnings`, the `schema-files.ts` type, the goldens). At the stage base confirm that with `rg -n "consumers" loom/src/plan_check/report.rs web/src/plan/api/schema-files.ts`; if a site is missing, report it and stop that part. The binary-level proof is the stage's contract file `loom/tests/plan_claims_contracts.rs` (a contract session writes it); you write none of it.

## Files you read only

- `loom/src/plan_check/inputs.rs` (`input_findings`, `file_findings`: the canonicalisation of the root and plan path, and how the plan text is passed), `loom/src/plan/inputs.rs` (`collect_inputs_with_text`, `Inputs.files`), `loom/src/models/dispute.rs` (`strip_control`), `loom/src/plan/claims/mod.rs`, `loom/src/plan/schema/types.rs` (`LoomConfig`, `StageDefinition`: the `units` and `waive` fields come from stage compiled-skeleton; read their exact names).

## Code map (read at 62beb743c; the claims module and the unit fields do not exist at that commit)

| File | Symbol | Today |
| --- | --- | --- |
| loom/src/plan_check/mod.rs | `mod checks; mod inputs; pub mod report; #[cfg(test)] mod report_tests;` | module list; the foundation added `mod claims;`; you add the tests module line |
| loom/src/plan_check/report.rs | `validate(repo_root, plan_path, text, metadata, plan) -> VerifyReport` | runs `schema::validate` (errors on `Err`, `checks::soft_checks` on `Ok`), then `inputs::input_findings` when a root exists, then `base_tree::check_base_tree`; about 40 lines |
| loom/src/plan_check/report.rs | `VerifyWarnings`, `VerifyError { stage_id: Option<String>, message }` | the buckets; the plan's errors |
| loom/src/plan_check/inputs.rs | `input_findings` | canonicalises root and plan, calls `collect_inputs_with_text(&root, &plan, Some(text))`; its uncommitted-input note comes from `uncommitted_reasons` |
| loom/src/models/dispute.rs | `pub(crate) fn strip_control(s: &str, kept: &[char]) -> String` | the control-character strip; also find with `loom map --find-all strip_control` and report the name if it moved |
| loom/src/plan_check/report_tests.rs | tests of `verify_text` | 50 lines; the plan_check test files are `report_tests.rs` and `inputs/tests.rs` |
| web/src/plan/files/plan/validation-list.tsx | `BUCKETS` (`["structural","knowledge","sandbox","baseline"]`), `warningCount`, `ValidationWarnings` | lists the four buckets by name |
| web/src/plan/editor/validation-panel.tsx | `BUCKETS` (pairs key and title: Structure, Knowledge, Sandbox, Baseline), `hasFindings` | same |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved.

## Pinned signature

```rust
// loom/src/plan_check/claims.rs
#[derive(Debug, Default)]
pub(crate) struct ClaimFindings { pub errors: Vec<VerifyError>, pub consumers: Vec<String>, pub notes: Vec<String> }
pub(crate) fn claim_findings(root: Option<&Path>, plan_path: &Path, plan_text: &str, config: &LoomConfig) -> ClaimFindings;
```

The design pinned three parameters; you add `plan_text: &str` because `validate()` checks proposed text that is not yet on disk (`input_findings` takes `Some(text)` for the same reason). Report the change.

## Steps

1. `claims.rs`, `claim_findings`, in this order:
   1. `root == None`: return a note `claim checks skipped: no repository root` and nothing else. A plan with no unit in any stage returns `ClaimFindings::default()` before any git call (no note).
   2. `GitTree::at_head(root)`; call `tracked_files()` once. On `Err(e)` return the note `claim checks skipped: <e:#>` (no HEAD commit, not a repository).
   3. Build `Vec<StageUnits>` from `config.stages`: `stage_id` the stage id, `units` and `waive` the stage's fields, and `exempt_paths` a slice of the paths no unit writes: that stage's contract files and harness globs (from `contracts[].file` and `harness`, each joined with the stage's `working_dir` when that is not `.`) followed by every glob of the plan's `regenerated[].paths` (build one `Vec<String>` per stage first and keep the vectors alive beside the `StageUnits`; a path claim under one of them resolves) (skip no stage; an empty `units` slice is fine).
   4. Build `Vec<ClaimText>` mirroring `input_findings`: canonicalise the root, make the plan path absolute and canonical through its parent, call `crate::plan::inputs::collect_inputs_with_text(&root, &plan, Some(plan_text))`. The plan text is a `ClaimText` whose source is the plan's repository-relative path (`/` separated). Every key of `inputs.files` that ends in `.md`, is not the plan, and is a file in the checkout (`root.join(path).is_file()`) becomes a `ClaimText` read with `std::fs::read_to_string`; a file over `MAX_CLAIM_TEXT_BYTES` (private const, 1 MiB, same bound as `MAX_FILE_BYTES` in `report.rs`) or unreadable is left out and draws the note `claim text <path> skipped: over 1 MiB` or `claim text <path> skipped: unreadable`. A discovery error returns the note `claim checks skipped: <e:#>`. A brief missing from the checkout stays out of the texts, so `resolve_claims` reports it as not a plan input; a brief that exists but is uncommitted is a note, which `input_findings` already prints (`uncommitted_reasons`): print none of your own.
   5. `excluded`: the plan's relative path and every `ClaimText` source.
   6. `resolve_claims(&tree, &stages, None, &texts)`: each `ClaimFailure` becomes `VerifyError { stage_id: None when the stage is empty, else Some(stage), message }` with message `unit '<unit>': <kind> claim '<claim>' does not resolve: <reason>`; with an empty unit: `plan text <source>: path claim '<claim>' does not resolve: <reason>`, where `<source>` is the plan or brief path the claim was read from (the failure does not carry it: use the plan's relative path and say so in the report; a claim read from a brief no unit names is the only other case and is rare). Kind words: `path`, `brief`, `changes`, `creates`. An `Err` becomes the note `claim checks skipped: <e:#>`.
   7. `unowned_consumers(&tree, &stages, None, &excluded)`: each warning becomes the line `Stage '<stage>' unit '<unit>': <reason>` in `consumers`; its `notes` extend `notes`. An `Err` becomes the same skip note.
   8. Every claim, path, source and reason printed passes through `strip_control(s, &[])` at the point the message is formatted.
   Split into helpers so each function stays under 50 lines; the file stays under 400.
2. `mod.rs`: add `#[cfg(test)] mod claims_tests;`.
3. `report.rs`: keep `validate()` under 50 lines by adding a private `fn add_claim_findings(root, plan_path, text, metadata, errors, warnings, notes)`. Call it after the `inputs::input_findings` block and before the `base_tree` evaluation, only when `crate::plan::schema::validate(metadata)` returned `Ok` (record that in a local bool). It pushes `findings.errors` into `errors`, assigns `warnings.consumers`, extends `notes`. `warnings` is reassigned by `soft_checks` earlier, so assign `consumers` after that. `valid` stays `errors.is_empty()`; `--strict` fails through `total()` unchanged.
4. Web, each file one edit:
   - `web/src/plan/files/plan/validation-list.tsx`: add `"consumers"` to `BUCKETS` (last). The list heading `Warnings, consumers` follows from the existing template. Test command: the vitest line below.
   - `web/src/plan/editor/validation-panel.tsx`: add `["consumers", "Consumers"]` to `BUCKETS` (last).
   - `web/src/plan/editor/validation-panel.test.tsx`: the two `warnings` literals (the shared fixture near the top and the empty case) gain `consumers: []`; add one test that a validation with `consumers: ["Stage 's' unit 'u': src/a.py holds load_store; no unit owns it and no waive lists it"]` renders the group `Warnings: Consumers` and the message.
   - `web/src/plan/files/doc-heading-view.test.tsx`: the two literals gain `consumers` (`["e"]` in the one holding `structural: ["a"]`, and that test's expected warning count grows by one: read the assertion and update it; `[]` in the empty one).
   - The four fixture JSON files: add `"consumers": []` after `"baseline": []` in each `warnings` object, only where absent.
   Confirm no other file lists the buckets: `rg -n "baseline: \[|\"baseline\"" web/src` and report any hit beyond the files above.

## Tests (`claims_tests.rs`; call `verify_text(root, plan_path, text)` with temporary git repositories: init, set a local identity, add, commit; `tempfile` is a dev-dependency, check `Cargo.toml`)

Copy the plan skeleton with units from the tests of stage compiled-skeleton (find with `rg -n "units:" loom/src/plan/schema loom/tests`). The repositories are Python (`src/store/load.py`), Go (`internal/store/load.go`) and Rust (`loom/src/lib.rs`); each test below that reads a project uses at least two of them.

- `claims_skip_with_a_note_without_a_root`: `verify_text(None, ..)` on a plan with a unit: no error from claims, the notes hold `claim checks skipped: no repository root`. Rejects a skip that is an error.
- `a_plan_without_units_draws_no_claim_note`: a plan with no `units` and a root: no note starting `claim checks skipped`, no `consumers` entry. Rejects a check that runs for every plan.
- `a_repository_without_a_commit_is_a_note`: `git init` only: one note starting `claim checks skipped:`, no error. Rejects an error on a fresh repository.
- `a_failed_claim_is_an_error_under_its_stage`: Python unit changing `load_stor`, Go unit changing `LoadStoreV9`: errors with `stage_id: Some(..)` and a message holding `unit 'u1': changes claim 'load_stor' does not resolve: no tracked file holds load_stor as a whole word`; `valid` false.
- `an_unowned_consumer_is_a_warning_in_its_own_bucket`: a unit changing `load_store` and owning only `src/store/load.py`, a second Python file holding it: `warnings.consumers` has one line starting `Stage 's1' unit 'u1': src/app/main.py holds load_store`, `errors` is empty, `valid` true, `warnings.total()` is 1. Rejects a bucket outside `total()` and a warning raised as an error.
- `claim_text_is_stripped_of_control_characters`: a changes symbol `"bad\x07name"` (YAML escape): the error message holds no control character.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan_check/claims.rs loom/src/plan_check/claims_tests.rs loom/src/plan_check/mod.rs loom/src/plan_check/report.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_check
cd web && bun x vitest run src/plan/editor/validation-panel.test.tsx src/plan/files/doc-heading-view.test.tsx
cd web && bun run typecheck
cd web && bun run lint
```

## Traps

- Most existing tests call `verify_text(None, ..)`: the skip note is a note, never an error (the pattern of `base_tree`).
- Soft checks skip when the schema fails; the claims need parsed units, so they run only on schema success.
- `validate()` sits near 40 lines; inline code pushes it over 50.
- `loom/src/commands/plan/verify/tests.rs` sits at 400 lines: you do not touch it.
- Claims never read the filesystem (`claims/` only gets texts); this file is the one that does.
- An empty stage id in a failure means a claim read from the plan file or a brief no unit names: `stage_id: None`.

## Report back

Files changed, compile and test tails (Rust and web), names that moved, the added `plan_text` parameter, any site missing from compiled-skeleton, anything unresolved. Nothing for plan 5.

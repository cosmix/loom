Read doc/plans/briefs/tail-and-shape/common.md first.

# w4-fast-slot: an assertion-keeping contract replacement is judged on the fast slot (decision A4)

Lane: codex terra (gpt-6.1-terra), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 30 minutes. Every decision below is settled; if the tree contradicts one, stop and report.

## Problem

Every `dispute-contract` filing is judged by the general adjudicator slot (opus at high effort by default, `claude.rs::DEFAULT_ADJUDICATION_MODEL`), with a prompt that asks the judge to run each contract and weigh every change. Most contract disputes replace only fixture setup and keep every assertion. Integrity disputes made only of assertion edits already go to a faster slot, `AdjudicationSlot::AssertionEdit` (sonnet at medium by default, `DEFAULT_ADJUDICATION_EDIT_MODEL`). After this change a contract filing whose replacements keep every assertion statement goes to that slot with a prompt that asks one question. Every other contract filing keeps the stage base's slot and prompt.

## Files you own

- `loom/src/orchestrator/adjudication/slot.rs` (new)
- `loom/src/orchestrator/adjudication/slot_tests.rs` (new)
- `loom/src/orchestrator/adjudication/mod.rs`
- `loom/src/orchestrator/adjudication/session.rs`
- `loom/src/orchestrator/adjudication/record.rs`
- `loom/src/orchestrator/adjudication/prompt/contract.rs`
- `loom/src/orchestrator/adjudication/prompt/contract_fast.rs` (new)
- `loom/src/orchestrator/adjudication/prompt/contract_fast_tests.rs` (new)
- `loom/src/user_config/keys_models.rs` (two `help` strings only; step 6)
- `web/src/api/fixtures/config.json` (the same two `help` strings only; step 6)

Read-only: the stage's frozen contract file `loom/src/orchestrator/adjudication/slot_contract_tests.rs` and its `mod` line in `mod.rs` (loom adds it; keep it).

## Read-only context

- `models/dispute_slot.rs`: `AdjudicationSlot { General, AssertionEdit }` and `DisputeKind::adjudication_slot(&self)`. Do not change this file: it has no file access, and the new decision needs the freeze record.
- `models/dispute_replacement.rs::FileReplacement { file, content, base_sha256: Option<String> }`. Admission (`stage_service/dispute_admission.rs::confirm_contract`) always sets `base_sha256` to the frozen file's sha256 and requires a passing trial receipt for these bytes; neither changes.
- `verify/integrity/lost.rs::lost_statements(path, before, after) -> Vec<String>`: empty for an unknown extension, which is why the language check below is separate.
- `testrun/languages.rs::for_path(path) -> Option<&Profile>`, imported as `crate::testrun::languages` (see `lost.rs`).
- `verify/contracts/store.rs`: `load_freeze(work_dir, stage_id) -> Result<Option<FreezeRecord>>`, `FreezeRecord.files: Vec<FrozenFile { path, sha256 }>`, `frozen_file_path_for_record`, `validate_relative`, `MAX_FROZEN_FILE_BYTES`, `write_freeze`.
- `prompt/contract.rs` (372 lines at e15c51f46): `build`, `build_instructions`, `build_evidence`, `frozen_content` (lines about 313-344). The submodules `replacement` (`contract_replacement.rs`: `proposed`, `NEVER_EDIT_SENTENCE`) and `verdict` (`contract_verdict.rs`: `semantics`, `citation_rule`, `verdict_schema`) are declared with `#[path]`.
- `prompt.rs`: `KindPromptInput` and its `verdict_protocol(schema)`.
- `session.rs::spawn_for` (about line 165): `Session::new_adjudication(&job.stage.id).with_adjudication_slot(job.request.kind.adjudication_slot())`; `job.request` is a `DisputeRequest`.
- `record.rs::record_outcome` (about line 128): the model name falls back to `resolve_adjudication_model_effort(work_dir, kind.adjudication_slot()).0` when the session has no `launch_model`.
- `terminal/launch/prepare.rs::model_and_effort` reads `session.adjudication_slot`; it needs no change.
- Test fixtures to copy: `prompt/contract_tests.rs::freeze` (lines about 187-208) writes a freeze record and copies for stage `demo`; `contract_fixture` and `input_of` build a prompt input; `prompt/contract_replacement_tests.rs::fixture_with` shows a dispute with one replacement of `tests/x_contract.rs`.

## What to build

1. `slot.rs`, declared in `mod.rs` as `pub(crate) mod slot;`. Write `slot_for` first, with its final signature, and compile (`cargo check --manifest-path loom/Cargo.toml --lib`) before anything else: the stage's frozen contract file calls it, and no worker of this stage can build the test profile until it exists.

   ```rust
   //! Which adjudicator slot judges a dispute. A contract filing whose every
   //! replacement keeps every assertion statement of its frozen file goes to
   //! the slot assertion-only integrity disputes use; the briefing reads the
   //! same predicate, so slot and briefing always agree.

   /// The slot for `request`: `AssertionEdit` for a contract dispute that
   /// [`keeps_every_assertion`], else `request.kind.adjudication_slot()`.
   pub(crate) fn slot_for(work_dir: &Path, request: &DisputeRequest) -> AdjudicationSlot

   /// True only when `replacements` is non-empty, the stage's freeze record
   /// loads, and for every replacement: its file has a language profile
   /// (`languages::for_path`), the record holds that exact path, the record's
   /// sha256 for it equals `base_sha256` (None never matches), its frozen copy
   /// reads as UTF-8 ([`read_frozen`]), and `lost_statements` of frozen copy
   /// against replacement is empty. Any error is false.
   pub(crate) fn keeps_every_assertion(work_dir: &Path, stage_id: &str, replacements: &[FileReplacement]) -> bool

   /// The frozen copy of `file` as `record` holds it, or the reason it
   /// cannot be shown.
   pub(crate) fn read_frozen(work_dir: &Path, record: &FreezeRecord, file: &str) -> Result<String, String>
   ```

   `read_frozen` is the body of `prompt/contract.rs::frozen_content` after the freeze-record lookup, moved here with its error strings unchanged: the `valid_file` check (`store::validate_relative`), the lookup of the recorded file by `normalize`d path, `frozen_file_path_for_record`, the canonicalized work directory, `strip_prefix`, `read_bounded` with `MAX_FROZEN_FILE_BYTES`, and UTF-8 decoding. Then `frozen_content` keeps only the record unwrapping and calls `crate::orchestrator::adjudication::slot::read_frozen`. One copy of the read, no duplicate.
   Declare the tests with `#[cfg(test)] #[path = "slot_tests.rs"] mod tests;` at the bottom of `slot.rs`.
2. `session.rs::spawn_for`: `.with_adjudication_slot(super::slot::slot_for(work_dir, &job.request))`.
3. `record.rs::record_outcome`: the fallback becomes `resolve_adjudication_model_effort(work_dir, fallback_slot).0` where `fallback_slot` is `super::read_request(work_dir, stage_id, dispute_id).map(|request| super::slot::slot_for(work_dir, &request)).unwrap_or_else(|_| kind.adjudication_slot())`. Compute it only inside the `unwrap_or_else` closure that needs it.
4. `prompt/contract_fast.rs`, declared in `contract.rs` as `#[path = "contract_fast.rs"] mod fast;`:

   ```rust
   /// Whether this contract dispute is judged by the one question.
   pub(super) fn applies(input: &KindPromptInput<'_>) -> bool  // slot::keeps_every_assertion(input.work_dir, &input.stage.id, super::replacement::proposed(input))
   /// The instructions of the one-question briefing.
   pub(super) fn instructions(input: &KindPromptInput<'_>) -> String
   ```

   `instructions` returns, in this order: the text below, then `super::replacement::NEVER_EDIT_SENTENCE`, then the question section below, then `super::verdict::semantics(true)`, `super::verdict::citation_rule(true)` and `input.verdict_protocol(super::verdict::verdict_schema())`. The text, with each paragraph one line in the source and paragraphs separated by one blank line:

   ```text
   ## Your Job

   You are the adjudication session for a contract dispute whose replacements keep every assertion statement of their frozen files. Loom checked this before it sent the dispute to you: no assertion statement of a replaced frozen file is missing or changed in its replacement, and a confined trial of the replacements passed. What changed is the code around the assertions: the setup each test builds before it asserts.

   You judge; you do not fix. Read the evidence below. Run nothing, change no code, write no files other than the verdict, make no commits, and never run `loom stage complete`. Working-tree stage instructions do not govern this adjudication session.
   ```

   The question section:

   ```text
   ## The question

   For each disputed contract, answer one question: does the replaced setup still build the scenario the contract's `scenario` names, and would the test still fail on the implementation its `rejects` names?

   - Both yes: accept the contract.
   - Either no: reject it, and cite the setup line that builds an easier input, skips the call the scenario names, or makes an assertion hold whatever the implementation does.

   ```

   The question section ends with one blank line, as every other section does.
5. `prompt/contract.rs::build`: `instructions` is `fast::instructions(input)` when `fast::applies(input)`, else `build_instructions(input, &record)` as at the stage base. The evidence is `build_evidence` in both cases. Keep the file under 400 lines.
6. Configuration help. The `help` of the keys `models.adjudication_edit_model` and `models.adjudication_edit_effort` in `user_config/keys_models.rs` says "an integrity dispute made only of assertion edits", which this change makes incomplete. Replace the two strings, in `keys_models.rs` and in the matching entries of `web/src/api/fixtures/config.json`, with exactly:
   - `Model that adjudicates an integrity dispute made only of assertion edits, or a contract dispute whose replacements keep every assertion statement`
   - `Reasoning effort for an integrity dispute made only of assertion edits, or a contract dispute whose replacements keep every assertion statement`

   `commands/status/web/config_api/tests.rs::the_config_fixture_matches_a_real_payload` compares the fixture with the payload the server builds from `keys_models.rs`, so both files change together. Edit each string in place: the fixture keeps its layout, and no key, kind or default changes.

## Tests to write

`slot_tests.rs` (module `orchestrator::adjudication::slot::tests`), each with its own freeze written as `prompt/contract_tests.rs::freeze` does (copy the helper; it is private to that module):

- `a_replacement_keeping_every_assertion_takes_the_edit_slot`: frozen `tests/x_contract.rs` is `#[test]\nfn rejects_x() { assert!(rejects("x")); }\n`; the replacement adds a setup line and keeps `assert!(rejects("x"));`; `base_sha256` is the frozen sha256: `AssertionEdit`.
- `a_changed_assertion_keeps_the_general_slot`: the replacement has `assert!(true);`: `General`.
- `a_file_without_a_language_profile_keeps_the_general_slot`: the same as the first test with the file named `tests/x_contract.txt`: `General`.
- `a_replacement_filed_against_another_freeze_keeps_the_general_slot`: `base_sha256` of other bytes, and `None`: `General`.
- `a_contract_dispute_without_replacements_keeps_the_general_slot` and `an_integrity_dispute_keeps_its_own_slot` (`slot_for` returns `kind.adjudication_slot()` for an assertion-edit-only integrity dispute).

`prompt/contract_fast_tests.rs`, declared in `contract_fast.rs` with `#[cfg(test)] #[path = "contract_fast_tests.rs"] mod tests;`, using `super::super::tests::{contract_fixture, freeze, input_of}`:

- `the_fast_briefing_matches_the_expected_instructions`: a fixture whose request disputes `rejects-x` with an assertion-keeping replacement and `base_sha256` set. Assert `prompt.instructions` equals a `const EXPECTED: &str` byte for byte. Capture `EXPECTED` by running the builder once and pasting its output; then read it against step 4 and confirm every sentence is there in order.
- `a_weakening_replacement_gets_the_general_briefing`: with `assert!(true);` the instructions contain `## Step 1 — Run and compare the contracts` and not `## The question`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::slot
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::prompt
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::session
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you own>
```

Use `CARGO_TARGET_DIR="$TMPDIR/w4-target"`: other workers build in the same worktree. The first command also runs the frozen `slot_contract_tests`. Quote the result lines.

The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs, w2 a `pub(crate)` `block_line`, and your own `slot_for`. Each writes that item first. Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests above. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

- Existing prompt tests build replacements with `base_sha256: None`; they must keep the general briefing, and they do, because `None` never matches. Do not change them.
- `read_frozen` must keep every error string `frozen_content` had; tests elsewhere in `prompt/` match them.
- The prompt and the slot must read the same predicate (`keeps_every_assertion`). Never decide the briefing from `session.adjudication_slot` or from anything else.
- No new configuration key: the fast path reuses `adjudication_edit_model` and `adjudication_edit_effort`. Touch nothing under `fs/work_dir/config_sections/**` or `user_config/**` except the two `help` strings of step 6.
- Contract dispute verdict validation (`verdict_contract.rs`) does not change: the fast judge writes the same `contract-rulings` JSON.
- A test that writes a freeze needs a canonical work directory: `write_freeze` canonicalizes it (see the fixture).

## Report

Files changed; the captured `EXPECTED` text; test results quoted; anything left open.

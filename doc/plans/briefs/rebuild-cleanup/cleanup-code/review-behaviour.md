Read doc/plans/briefs/rebuild-cleanup/common.md first: its rules 5, 9, 13 and 15 and the section on stage `cleanup-code`.

# cleanup-code / review-behaviour

Lane: haiku. Every decision is settled below. Estimate: 20 minutes. All line numbers were read at a70818d95; find each place by its symbol.

## Task

Delete the behaviour map of a review round. `behaviour_digest` hashes each changed file, `ChangeFingerprint.behaviour` and `ReviewRound.behaviour` store the result, and nothing compares it: the review gate decides by `files`. Delete the function, the two fields, the copy between them, and every struct literal line that fills them.

Search first: `rg -n -w -e behaviour_digest -e behaviour loom/src loom/tests -g '*.rs'`. When a file outside the list below reads the field or calls the function outside a test, change nothing and report it. The word also stands in prose and in message strings, which stay.

## Files you own

Production:

```text
loom/src/verify/review/prose.rs
loom/src/verify/review/fingerprint.rs
loom/src/verify/review/store.rs
loom/src/commands/hook/review_harvest.rs
```

Tests that change by more than one deleted line:

```text
loom/src/verify/review/prose_tests.rs
loom/src/verify/review/fingerprint_tests.rs
loom/src/verify/review/gate_tests.rs
```

Files where only a struct literal changes. In `gate.rs`, `edits.rs` and `reviewer_model.rs` the literal sits in a `#[cfg(test)]` module; the other code of those files stays:

```text
loom/src/commands/hook/reviewer_model.rs
loom/src/commands/hook/review_harvest_scope_tests.rs
loom/src/commands/stage/review_status_tests.rs
loom/src/commands/usage/run_evidence_tests.rs
loom/src/commands/verify_timing_iv_tests.rs
loom/src/commands/verify_timing_tests.rs
loom/src/daemon/server/dispute_kinds_tests.rs
loom/src/daemon/server/observer_tests.rs
loom/src/host_verify/tests_complete_support.rs
loom/src/orchestrator/adjudication/apply_kinds_tests.rs
loom/src/orchestrator/core/inbox_drain/tests_merge_handback.rs
loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs
loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs
loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs
loom/src/orchestrator/monitor/no_progress_scan_tests.rs
loom/src/plan_stats/build/contract_tests.rs
loom/src/plan_stats/tests_files.rs
loom/src/verify/integrity/edits.rs
loom/src/verify/review/churn_tests.rs
loom/src/verify/review/coverage_contract_tests.rs
loom/src/verify/review/coverage_tests.rs
loom/src/verify/review/gate_base_move_tests.rs
loom/src/verify/review/gate_hint_tests.rs
loom/src/verify/review/gate.rs
loom/src/verify/review/gate_scoped_contract_tests.rs
loom/src/verify/review/store_tests.rs
loom/tests/adjudication_e2e/kinds.rs
loom/tests/check_timing_gate_contracts.rs
loom/tests/host_verification_e2e.rs
loom/tests/retry_bounds_contracts.rs
loom/tests/review_cap_agreement_contracts.rs
loom/tests/review_severity_contracts.rs
loom/tests/usage_evidence_contracts/support.rs
```

The contract file `loom/tests/unread_code_contracts.rs` is off limits from the start.

## Edits

1. `prose.rs`: delete `behaviour_digest` (lines 6 to 15) and `use crate::utils::sha256_hex;`. Replace the module doc comment with `//! Which changed files the review gate does not judge by content.` Keep `is_prose` with its doc comment and its visibility: `coverage.rs` calls it.
2. `fingerprint.rs`: in `ChangeFingerprint` delete the field `behaviour` with its `#[serde(default)]`; in `fingerprint_from` delete the initializer `behaviour: entries...collect(),` (lines 51 to 57). The imports of `sha256_hex` and `BTreeMap` stay.
3. `store.rs`: in `ReviewRound` delete the field `behaviour` with the `#[serde(default)]` line right above it. The `#[serde(default)]` above `base` stays. `RECORD_VERSION` stays 1. Add no alias, no `serde` attribute and no reader for a record that still has the key.
4. `review_harvest.rs`: in `build_round` delete the line `behaviour: current.behaviour,`.
5. Each file of the third list: delete every line of the form `behaviour: ...,` in a `ReviewRound` or `ChangeFingerprint` literal (two literals in `coverage_contract_tests.rs`). Change nothing else. Delete an import the compiler then reports as unused.
6. `prose_tests.rs`: keep one test, `only_unprotected_markdown_is_prose`, and rewrite it against `is_prose`: `assert!(is_prose("doc/x.md"))`; for each path of its present list `assert!(!is_prose(path), "{path}")`; and `assert!(!is_prose("a.rs"))`. Delete the helper `digest` and the tests `comments_and_blank_lines_are_hashed`, `pragmas_and_attributes_are_behaviour`, `other_formats_and_invalid_utf8_keep_the_plain_hash` and `digest_of_a_fixed_input_is_pinned`: they test the deleted function only.
7. `fingerprint_tests.rs`:
   - rename `behaviour_is_additive_and_does_not_change_the_content_fingerprint` to `a_prose_edit_changes_the_fingerprint_which_round_trips`; replace its two assertions on `behaviour` with `assert_eq!(before.files["a.rs"], after.files["a.rs"]);`; keep the rest;
   - delete `behaviour_tracks_code_additions_deletions_and_directives`;
   - rename `daemon_response_preserves_behaviour_hashes` to `daemon_response_preserves_the_fingerprint` and delete its assertion on `observed.behaviour`; keep `assert_eq!(observed, fingerprint);`.
8. `gate_tests.rs`: delete the two `behaviour: BTreeMap::new(),` lines; in `baseless_records_deserialize_and_cover_nothing` delete the line that removes the key `behaviour` from the JSON and the assertion on `legacy.behaviour`.

No other test changes. No assertion that does not name the field or the function changes.

## Check

```bash
rustfmt --edition 2021 <each file you edited>
cargo check --manifest-path loom/Cargo.toml --all-targets
loom test -- cargo test --manifest-path loom/Cargo.toml --lib verify::review::
rg -n -w -e behaviour_digest -e 'behaviour:' loom/src loom/tests -g '*.rs' -g '!unread_code_contracts.rs'
```

The last search prints only prose and message strings. Three other units edit the same crate: a compile error in a file you do not own is theirs. Finish your edits, wait for nothing, and name the error in your report.

## Traps

- `ReviewRound` has `#[serde(deny_unknown_fields)]`. It stays. An older record with the key is refused on purpose (common.md, section on this stage).
- `fingerprint_value` hashes `base` and `files` only. Its result does not change; if a test on a fixed value fails, you changed more than the brief says.

## Report

Files changed, tests deleted and renamed, assertions removed, and any reader the first search found.

# Brief: harvest-and-cap-tests

Stage `minor-findings-and-check-timing` of `doc/plans/PLAN-loom-priority-fixes.md` (item 14). `loom-software-engineer` (sonnet): the tests need the harvest transcript fixture and a git-worktree gate fixture, which a Codex unit cannot run. Every decision below is settled; do not redesign.

## Files you own (write)

- `loom/src/commands/hook/review_harvest_tests.rs`
- `loom/src/verify/review/gate_tests.rs`

## Read-only

- `loom/src/verify/review/report.rs` and `report_tests.rs` (the `minor` demotion, already in when you start), `loom/src/commands/hook/review_harvest.rs` (`build_round`, `suggestion_entry`), `review_harvest_dedupe_tests.rs`, `review_harvest_scope_tests.rs` (they use the `REVIEW` and `REVIEW_ALT` consts of your test file).
- `loom/src/verify/review/churn.rs`, created by the `retry-bounds` stage (already merged): `pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4`, `pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> }`, `exhausted()` (`counted >= 4 && open > 0`), `pub fn load_review_churn(work_dir: &Path, stage_id: &str, released_at: Option<DateTime<Utc>>) -> Result<ReviewChurn>`. Never edit it. Open it to confirm the signatures before you write the cap tests; if they differ from this brief, use the file's and report the difference.
- Frozen contract files `loom/tests/review_severity_contracts.rs` and `loom/tests/review_cap_agreement_contracts.rs`. Never edit them; they cover the same ground end to end.

## The rule

A finding whose severity, trimmed and lowercased, is exactly `minor` becomes a reviewer suggestion `[minor] <claim>` at parse time, so it never enters a round's findings, never reaches `store::open_among`, and never counts as an open finding for the gate, the integration-verify refusal, dispute admission, `review status` or the review-round cap. A round whose only items were `[minor]` suggestions still counts as a round (`counts_for_gate()`: well-formed and unscoped) but leaves `open == 0`, so it never parks.

## Steps

1. `review_harvest_tests.rs`: in `REVIEW_ALT` change the finding's severity literal from `minor` to `major` (nothing else), so `the_same_agent_with_different_findings_records_a_new_round` (asserts `F-2-1` claim `b() ignores errors`) and `harvest_prefers_the_handback_over_a_disagreeing_final_text` keep passing. Add `a_minor_finding_is_journaled_as_a_minor_suggestion`: a transcript whose block holds one valid `major` finding (`a.rs` line 1) and one valid `minor` finding (`b.rs` line 9, claim `b() ignores errors`, with a scenario); after `harvest`, the round holds the major finding only (`F-1-1`), and the journal holds exactly one suggestion whose content is `b.rs:9 [minor] b() ignores errors` with evidence `review round 1`. Copy the fixture and journal-reading pattern of `harvest_writes_round_and_suggestions`. The new test also proves the `[minor]` brackets pass memory content validation.
2. `gate_tests.rs`: add two tests, using the file's `fixture()` and `current(fx)` helpers and `write_round`:
   - `four_minor_only_rounds_never_exhaust_the_review_cap_and_the_gate_passes`: for rounds 1 to 4, parse a `loom-review` block whose only finding is a valid `minor` one (vary the spelling: `minor`, `Minor`, ` minor `, `MINOR`) with `report::parse_review`, build a well-formed unscoped `ReviewRound` at the fixture's current fingerprint from the parsed findings (ids from `store::finding_id(round, k)`), `resolved` and `unresolved`, and `write_round` it. Then `churn::load_review_churn(&fx.work_dir, STAGE, None)` gives `counted == 4`, `open == 0`, `exhausted() == false`; `store::open_findings` is empty; `gate(&fx)` is `Ok`.
   - `one_open_major_exhausts_the_cap_after_four_rounds`: the same four rounds, but round 2's block also holds a valid `major` finding that no later round resolves: `counted == 4`, `open == 1`, `exhausted() == true`, and `gate(&fx)` is `Err` whose message names `F-2-1`.

## Patterns

- `review_harvest_tests.rs` `harvest_writes_round_and_suggestions`: how suggestion journal entries are read back.
- `gate_tests.rs` `gate_fails_without_review_at_current_fingerprint` and the `round(..)` helper from `test_support`: how a round at the current fingerprint is built.

## Traps

- Mistake "A plan changed behaviour that unlisted frozen tests pin" (`doc/loom/knowledge/mistakes/plan-authoring.md`): before finishing run `rg -n '"severity\\\\?":\\\\?"minor' loom/src loom/tests` and report every hit that parses a review block. Fixtures that write a round record directly with severity `minor` (`gate_tests.rs` `carried_json`, `run_evidence_tests.rs`) model old records and still block: leave them.
- Do not compute the cap's open count yourself in a test: assert on what `load_review_churn` and `gate` return.
- Test files have no length cap, but each test function stays under 50 lines: share setup in a helper.

## Check commands

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- commands::hook::review_harvest verify::review::gate verify::review::report
cargo test --manifest-path loom/Cargo.toml --test review_cap_agreement_contracts --test review_severity_contracts
rustfmt --edition 2021 loom/src/commands/hook/review_harvest_tests.rs loom/src/verify/review/gate_tests.rs
```

## Report

Files changed; check results (command, pass and fail counts); the pinned tests you edited and why; any fixture elsewhere that broke; any difference between this brief's `churn.rs` signatures and the file; surprises; anything unresolved.

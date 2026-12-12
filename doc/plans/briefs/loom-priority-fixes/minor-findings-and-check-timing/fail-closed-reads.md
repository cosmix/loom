# Brief: fail-closed-reads

Stage `minor-findings-and-check-timing` of `doc/plans/PLAN-loom-priority-fixes.md` (item 14). Codex astra, algorithmically hard (effort xhigh). Every decision below is settled; do not redesign. Finish inside 1500 seconds.

## Rules you must follow (you cannot open CLAUDE.md or skills)

- Touch only the files under "Files you own". No git commands, no `.loom/` paths, no knowledge files.
- No placeholders, stubs, `todo!()`, empty bodies or pseudocode. Complete code only.
- Production files stay under 400 lines (`verify_timing.rs` is 335 lines today), functions under 50 lines.
- No backwards-compatibility code. Comments only for non-obvious constraints; plain declarative prose; never mention an AI system.
- Added `///` or `//!` lines must pass `RUSTDOCFLAGS="-D warnings" cargo doc`; keep doc comments plain and run only the commands under "Check commands". Never the whole test suite.

## Stage invariant you implement

A full `loom check` from a standard stage's lead session is refused while a non-reviewer worker it started is out (every selection but `--at-base`) or, for a full check, once a well-formed unscoped review round is recorded. An integration-verify full check is refused while a worker or reviewer is out, before an unscoped round (when the review gate covers the stage), or while a finding is open. Every refusal that reads the round store fails closed: an unreadable store refuses a full check with the read error and `--force`, and that read takes no lock and creates nothing. Nothing else refuses: `--static`, `--force` and a call that joins its own pending request never are. A review finding whose severity was `minor` is a suggestion and never open, so it never refuses.

## Files you own (write)

- `loom/src/commands/verify_timing.rs`
- `loom/src/commands/verify_timing_tests.rs`
- `loom/src/commands/verify_timing_iv_tests.rs`

## Read-only

- Frozen contract file `loom/tests/check_timing_rule_contracts.rs` (contract `full-check-timing-fails-closed`; may not exist yet). Never edit it.
- `loom/tests/check_timing_contracts.rs` (an earlier plan's contract file): its cases must still pass unchanged.
- `loom/src/commands/verify_relay.rs` (calls `timing::refusal` and `timing::next_step`; their signatures do not change).
- `loom/src/verify/review/store.rs` (`has_unscoped_round`, `open_findings`, `load_rounds`) and `loom/src/fs/safe_read.rs` `read_bounded`: the read you rely on. `load_rounds` is `canonicalize` + `read_dir` (NotFound gives no rounds) + `O_RDONLY` bounded reads: no lock, nothing created. `reviews` is in `sandbox/settings.rs` `STATE_READ_DIRS`, so it works inside a stage session, as the existing integration-verify refusal already does. Add no new reader and no lock.
- `loom/src/verify/review/report.rs` (`parse_review`): another worker adds the demotion of `minor` findings to suggestions in parallel with you; it is finished when you test the integration-verify minor case.

## Interfaces pinned

`refusal`, `next_step`, `unreturned_workers`, `REFUSED_EXIT` keep their signatures and visibility. `refusal`'s control flow stays as at HEAD (including the integration-verify early branch, the `--at-base` exemption from the worker refusal in a standard stage, and the standard `CheckSelection::All` round check). New private functions:

```rust
fn rounds_refusal(work_dir: &Path, stage_id: &str) -> Option<String>
fn unreadable_text(stage_id: &str, error: &anyhow::Error) -> String
```

## Steps

1. `rounds_refusal` replaces `round_recorded` (delete it) and is called exactly where `round_recorded` was called (the `matches!(selection, CheckSelection::All)` branch of a standard stage). `match store::has_unscoped_round(work_dir, stage_id)`: `Ok(false)` gives `None`; `Ok(true)` gives `Some` of the existing "loom check refused: a review round is recorded for stage ..." text, byte for byte; `Err(error)` gives `Some(unreadable_text(stage_id, &error))`.
2. `unreadable_text` returns exactly: `loom check refused: the review rounds of stage '{stage_id}' cannot be read ({reason}), so loom cannot tell whether this tree already had its one full gate. loom stage review status {stage_id} shows the same error; if the record is damaged, rerun with --force.` where `reason` is `crate::utils::text::single_line(&format!("{error:#}"))`.
3. `iv_review_refusal`: keep the `gate::covers(stage)` early return. Replace `matches!(store::has_unscoped_round(..), Ok(false))` with a `match`: `Ok(false)` keeps the existing no-round text, `Err(error)` returns `Some(unreadable_text(id, &error))`, `Ok(true)` continues. Replace `store::open_findings(work_dir, id).unwrap_or_default()` with a `match` whose `Err(error)` returns `Some(unreadable_text(id, &error))`. The other texts and the 10-id list are unchanged.
4. Module doc (the `//!` block at the top): state the rule above in present tense, keep the worker-evidence paragraph, say why the read is safe inside a session (no lock, creates nothing, `reviews` is a state read directory), and name `--force` as the way out. Delete the sentence "An unreadable round store refuses nothing, as `round_recorded` does." from the `iv_review_refusal` doc comment.
5. `verify_timing_tests.rs`: keep every existing test unchanged (including `a_worker_out_refuses_every_selection_but_at_base`). Add `an_unreadable_round_store_refuses_a_full_check_only`: write `reviews/<stage>/round-1.json` holding `{` under the temp work dir (create the directory with `fs::create_dir_all`); `All` is refused and the text contains `cannot be read` and `--force`; `Criteria(vec![0])` and `AtBase(vec![0])` are not refused; `force = true` is not refused. Keep `#[serial]` wherever neighbouring tests have it.
6. `verify_timing_iv_tests.rs`: keep every case. Add `a_round_whose_only_item_was_a_minor_suggestion_does_not_refuse` (build the `ReviewRound` from `crate::verify::review::report::parse_review` over a `loom-review` block whose only finding has severity `minor`, copy the file's `round` helper for the other fields, `findings` taken from the parsed result, then `store::write_round`; a covered integration-verify stage is not refused) and `an_unreadable_round_store_refuses` (an invalid `round-1.json` holding `{`: refused with `cannot be read`; and a `reviews/<stage>` path that is a regular file instead of a directory, so the listing fails: refused with `cannot be read`).

## Patterns

- `worker_refusal` and `outstanding_workers` stay as they are.
- `loom/src/commands/subagents/fix_lane.rs` `refusal`: an unreadable round store is not guessed at; copy the attitude, not the `Result` return (`refusal` here returns `Option<String>`).

## Traps

- `loom/tests/check_timing_contracts.rs` still pins that a recorded round refuses a full check and not a criterion: do not weaken the standard round refusal. `rg -n "a review round is recorded for stage" loom/src loom/tests` must still find the standard text.
- Do not change which selections a worker out refuses and do not touch `next_step`.
- A missing `reviews/<stage>` directory is "no round", not an error; do not turn it into a refusal.
- Tests use `serial_test`; keep `#[serial]` on every test that had it.
- The integration-verify minor test passes only after the severity demotion (another worker) is in; if it fails because `parse_review` still returns a finding, report that and do not change the test.

## Check commands

```bash
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- commands::verify::timing
rustfmt --edition 2021 loom/src/commands/verify_timing.rs loom/src/commands/verify_timing_tests.rs loom/src/commands/verify_timing_iv_tests.rs
```

## Report

Files changed; check results (command, pass and fail counts); every test added; surprises; anything unresolved.

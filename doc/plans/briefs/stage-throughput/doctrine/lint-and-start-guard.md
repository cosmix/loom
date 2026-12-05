# Brief: lint-and-start-guard

Worker for stage `doctrine`. Tier: `loom-software-engineer` (sonnet). Decisions D10 and D9 of
`doc/plans/briefs/stage-throughput/common.md`; read it first.

## Goal

1. D10: `loom plan verify` warns on a `standard` stage with more than 16 contracts. The warning names the stage and the count and says to split the stage at a seam.
2. D9: `loom subagents start --provider codex` is refused (exit 3) once the stage has a well-formed review round that covers the whole change. A scoped round, a malformed round or no round admits the start. The refusal happens on the CLI side, before the relay ticket is written.

## Files owned (write)

- `loom/src/plan/schema/validation/v2_lints/oversized_stage.rs` (new)
- `loom/src/plan/schema/validation/v2_lints/oversized_stage_tests.rs` (new)
- `loom/src/plan/schema/validation/v2_lints/mod.rs` (one `mod` line, one call in `run`)
- `loom/src/commands/subagents/fix_lane.rs` (new)
- `loom/src/commands/subagents/fix_lane_tests.rs` (new)
- `loom/src/commands/subagents/native_start.rs` (one call in `start_in`)
- `loom/src/commands/subagents/mod.rs` (one `mod fix_lane;` line; the contract session adds its own plain `mod native_cli_fix_lane_contract_tests;` line there)

## Files read-only

- `loom/src/verify/review/store.rs`: the `early-gates` stage adds the helper this brief calls (pinned in
  `doc/plans/briefs/stage-throughput/early-gates/scoped-rounds.md`):
  `crate::verify::review::store::has_unscoped_round(work_dir: &Path, stage_id: &str) -> anyhow::Result<bool>`, true when a recorded
  round of the stage is well-formed (`malformed == None`) and has no `scope`; it returns the `Err` of `load_rounds` unchanged. When the
  symbol is missing, record `loom memory note "plan-conflict: D9 helper has_unscoped_round absent"` and report; do not add it.
- `loom/src/commands/verify_timing.rs` (`refusal`, `REFUSED_EXIT`, `round_recorded`): the pattern for part 2.
- `loom/src/commands/subagents/native_args.rs` (`refuse`, `EXIT_REFUSED`), `loom/src/relay/emit.rs` (`RelayContext`).
- `loom/src/plan/schema/validation/v2_lints/knowledge_check.rs`: the pattern for part 1.
- Frozen contract files, written by the contract session with their plain `mod` lines
  (`doc/plans/briefs/stage-throughput/doctrine/contract-surface.md` lists what each asserts):
  `loom/src/plan/schema/tests/v2_oversized_stage_contract_tests.rs` (`mod` line in `loom/src/plan/schema/tests/mod.rs`) and
  `loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs` (`mod` line in `loom/src/commands/subagents/mod.rs`).
  Never edit them; they must pass. The second calls `native_start::start_in` from a sibling module (it is `pub(super)`, so keep it)
  and reads the exit code 3 and the stderr text `review round` that `refuse` prints.

## Part 1: the lint (D10)

Pattern: `v2_lints/knowledge_check.rs::check` (lines 12-35) iterates `ctx.metadata.loom.stages` and pushes
`LintFinding::in_stage(stage, message, error_in_v2)`. Registration: `v2_lints/mod.rs::run` (about lines 64-77) calls each lint in turn.
Property NOT to copy: `knowledge_check` passes `error_in_v2 = true`. This lint is a warning on every plan version: pass `false`. It also needs no
`repo_root`, so it reads nothing from disk.

1. Create `oversized_stage.rs`:

   ```rust
   //! A `standard` stage with more contracts than one contract session, one freeze and one completion run
   //! handle quickly. Measured on 160 past stages of this repository: median 7 contracts, 90th percentile 17.

   use super::{LintContext, LintFinding};
   use crate::plan::schema::{detect_stage_type, StageType};

   /// A stage with more contracts than this draws the warning. Revisit when the measured 90th percentile moves.
   const MAX_CONTRACTS: usize = 16;

   pub(super) fn check(ctx: &LintContext<'_>, out: &mut Vec<LintFinding>) {
       for stage in &ctx.metadata.loom.stages {
           let count = stage.contracts.len();
           if count > MAX_CONTRACTS && detect_stage_type(stage) == StageType::Standard {
               let message = format!(
                   "Stage '{}' has {count} contracts, more than {MAX_CONTRACTS}: split it at a seam so each \
                    stage's contract session, freeze and completion run stay short",
                   stage.id
               );
               out.push(LintFinding::in_stage(stage, message, false));
           }
       }
   }

   #[cfg(test)]
   #[path = "oversized_stage_tests.rs"]
   mod tests;
   ```

   Check: the file compiles once step 2 declares the module.
2. In `mod.rs` add `mod oversized_stage;` in the alphabetical `mod` list (between `network_probe` and `regex_patterns`) and
   `oversized_stage::check(ctx, &mut out);` in `run` after `bookends::check(ctx, &mut out);`.
3. Create `oversized_stage_tests.rs`. Build stages as `v2_contract_lint_tests.rs` does (`StageDefinition { id, name, working_dir: ".".into(), stage_type: Some(StageType::Standard), contracts, ..Default::default() }`, a `LoomMetadata` with `version: 2`). Call `super::check` with `LintContext { metadata: &metadata, repo_root: None }`.

   | Test | Setup | Assertion | Wrong implementation it fails on |
   | --- | --- | --- | --- |
   | `names_the_stage_and_the_count` | one `standard` stage `big` with 17 contracts | one finding, `stage_id == Some("big")`, `!error_in_v2`, message contains `'big'`, `17 contracts` and `split it at a seam` | a lint that omits the count or the stage, or reports an error in v2 |
   | `sixteen_contracts_draw_nothing` | stage with exactly 16 contracts | no finding | `>= 16` |
   | `other_stage_types_are_not_counted` | `IntegrationVerify` and `Knowledge` stages with 17 contracts each | no finding | a lint that ignores the stage type |
   | `each_oversized_stage_is_reported_once` | two `standard` stages with 17 and 20 contracts and one with 3 | two findings, naming the two ids and `20 contracts` | a lint that stops at the first stage or counts the plan total |

   Contract ids only need to be unique within a stage; use `format!("c{i}")`.

   Expected: `cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation::v2_lints::oversized_stage` and
   `plan::schema::tests::v2_oversized_stage_contract_tests` pass.

## Part 2: the codex start refusal (D9)

Pattern: `commands/verify_timing.rs::refusal` returns `Option<String>`; its caller (`verify_relay.rs` about line 198) prints it and returns
`REFUSED_EXIT` (3) before any ticket is written. Here the caller is `native_start.rs::start_in`, and the exit code comes from
`native_args::refuse(err, "start", &reason)` (it returns `EXIT_REFUSED`, which is 3). Property NOT to copy: `verify_timing::refusal` honours
`--force` and applies only to a standard stage's lead session. This refusal has no override and needs no stage-type test: a stage that has no
review round never reaches it.

1. Create `fix_lane.rs`:

   ```rust
   //! Codex writes first implementations only. Once a review round covering the whole change is recorded, a codex start would be a fix,
   //! and fixes for codex-written code go to a Claude worker.

   use anyhow::{Context, Result};

   use crate::relay::emit::RelayContext;
   use crate::verify::review::store;

   /// The refusal text for `loom subagents start --provider codex`, or `None` when the start may proceed. A context without a stage or a
   /// work directory is left to the later guards. An unreadable round store is an error: the start is neither admitted nor refused
   /// without knowing whether a full round exists.
   pub(super) fn refusal(context: &RelayContext) -> Result<Option<String>> {
       let (Some(stage_id), Some(work_dir)) = (context.stage_id.as_deref(), context.work_dir.as_deref()) else {
           return Ok(None);
       };
       let full_round = store::has_unscoped_round(work_dir, stage_id).with_context(|| {
           format!("cannot read the review rounds of stage '{stage_id}' to decide whether a codex start would be a fix")
       })?;
       Ok(full_round.then(|| {
           format!(
               "a review round covering the whole change is recorded for stage '{stage_id}', so a codex unit would be a fix: a failing test, \
                failed criterion or review finding in code codex wrote goes to a Claude fix worker (`loom-software-engineer`, then the \
                escalation ladder), never back to codex"
           )
       }))
   }

   #[cfg(test)]
   #[path = "fix_lane_tests.rs"]
   mod tests;
   ```

2. In `subagents/mod.rs` add `mod fix_lane;` next to `mod native_start;`.
3. In `native_start.rs::start_in`, directly after the `relay_context` match and before `start_payload`, add:

   ```rust
       if let Some(reason) = super::fix_lane::refusal(context)? {
           return Ok(refuse(err, "start", &reason));
       }
   ```

   `context` is the `&RelayContext` the match binds; an `Err` leaves `start_in` with its context text, so the command fails visibly and
   writes no ticket. Check: the existing `native_cli_tests.rs` tests still pass (their fixture has no round).
4. `fix_lane_tests.rs`: build a `RelayContext` like `verify_timing_tests.rs::context` (scratch dir unused) with `work_dir: Some(tempdir)`; write rounds with
   `store::write_round` using the `record_round` literal of `verify_timing_tests.rs` plus the `scope` field. Every case calls
   `refusal(&context).unwrap()` except the unreadable store.

   | Test | Setup | Assertion | Wrong implementation it fails on |
   | --- | --- | --- | --- |
   | `no_round_admits` | empty store | `refusal` is `None` | a guard that refuses always |
   | `a_full_round_refuses_and_names_the_ladder` | one round, `scope: None`, `malformed: None` | `Some(text)` containing `loom-software-engineer` and the stage id | a guard that ignores the round |
   | `a_scoped_round_admits` | one round with `scope: Some(vec!["src/a.rs".into()])` | `None` | a guard that closes the codex lane on an early unit review |
   | `a_malformed_round_admits` | one round with `malformed: Some("no block".into())` | `None` | a guard that counts any recorded round |
   | `a_context_without_a_work_dir_admits` | `work_dir: None` | `None` | a guard that panics or refuses without evidence |
   | `an_unreadable_round_store_is_an_error` | write one valid round with `write_round`, then overwrite the single file under `work_dir.join("reviews").join(stage_id)` with `not json` | `refusal(..)` is `Err`, its text names the stage | a guard that reads an unreadable store as no round (silent admit) or as a full round (silent refusal) |

Expected: `cargo test --manifest-path loom/Cargo.toml --lib commands::subagents` passes, including the frozen
`native_cli_fix_lane_contract_tests.rs` (`a_codex_start_after_a_full_round_is_refused`: exit 3 with a full round and an empty scratch directory;
`a_codex_start_after_a_scoped_round_is_admitted`: admitted with one ticket after a scoped round, then refused after an unscoped one) and
`plan::schema::tests::v2_oversized_stage_contract_tests`.

## Traps

- `start_in` runs under the `Harness` of `native_cli_tests.rs`, whose `RelayContext.work_dir` is `.loom/work` of a temp project and whose stage id is `stage-a`.
  The rounds live in `<work_dir>/reviews/<stage-id>/`: pass the same `work_dir` the harness `root()` returns.
- The `codex-lane` stage has added `after: Vec<String>` to `StartArgs`; your edit does not build a `StartArgs`, so keep it independent of it.
- The legacy backend (`codex.backend = legacy`) starts units through the forwarder and never reaches `start_in`'s payload step, so it is not covered by this
  refusal; D9 names `loom subagents start` only. Add no code for it.
- Limits: 400 lines a file, 50 lines a function. `native_start.rs` is 231 lines.
- Run `cargo fmt --manifest-path loom/Cargo.toml`. Run only the filters named above.

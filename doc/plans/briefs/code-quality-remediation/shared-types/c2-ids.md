# shared-types / C2: one stage-id rule and lower_hex

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`, no test that needs a git fixture, tmux, network or a confined child. Keep production files under 360 lines and functions under 45.

## Goal

A stage id starts with an ASCII letter or digit: a new `crate::validation::validate_stage_id`, the plan validator (which calls it in place of `validate_id` for stage and dependency ids), `native_worker::ids::validate_stage_id` and `loom_find_stage_file` now agree with the lease and authorization code. `validate_id` itself keeps its exact accept set: it also checks session ids, request keys, contract choice keys and worktree ids, and `clap_id_validator` parses a stage id and a session id in the same command (`cli/types_stage_complete.rs` `stage_id` and `--session`; `cli/types_ops.rs` `sessions kill` ids and `--stage`), so tightening it would refuse an existing session argument such as `_fixture` at parse time. The activity patterns of other shell hooks (`^[A-Za-z0-9_-]+$` in `loom-hooks/_common.sh` and `loom-relay-stop.sh`) and the ported guards keep accepting a leading `-` or `_`; every id they pass on goes through `loom_find_stage_file` or the CLI parser, so leave them. One `crate::validation::lower_hex` replaces `host_verify::submit::is_lower_hex`, and the codex invocation nonce check uses it. No id newtypes are added: `agent_state::is_safe_id` stays the one owner of the session, agent and tool-use rule. Every other id kind keeps its exact accept set. Wave 2 (unit C5) converts the other lowercase hex checks onto your `lower_hex`.

## Files owned

- `loom/src/validation.rs` and `loom/src/validation/**` (the contract file `ids_contract_tests.rs` lives there and is frozen)
- `loom/src/native_worker/ids.rs` and `loom/src/native_worker/ids_tests.rs`
- Three tests of other native_worker test files that pin the old rule, edited as step 4 says and nothing else in those files: `loom/src/native_worker/index_tests.rs`, `loom/src/native_worker/index_tests_damage.rs`, `loom/src/native_worker/admission_tests.rs`.
- `loom/src/codex_lifecycle/authorization.rs`
- `loom/src/plan/schema/validation.rs`: the two `validate_id` calls on `stage.id` and on each `dep` (lines near 308 and 370) and its `use` line only.
- `loom/src/host_verify/submit.rs`
- `loom-hooks/_stage_lookup.sh`
- Lines only (the import and the calls that name `is_lower_hex`), in files no row owns and no other brief lists: `loom/src/host_verify/child_base.rs`, `loom/src/orchestrator/core/inbox_drain/check.rs`. Repeat this list in your report.
- Left unchanged on purpose (their accept sets differ and Decision 6 keeps them): `loom/src/agent_state/**`, `loom/src/handoff/schema/**`, `loom/src/fs/session_files/**`, `loom/src/context/delivery.rs`, `loom/src/planning/summary/store.rs`, `loom-hooks/_identity.sh`.

## Read only

`loom/src/validation/ids_contract_tests.rs` (contracts `stage-id-rule-is-one-rule` and `lower-hex-refuses-uppercase`; frozen; the contract writer also adds `#[cfg(test)] mod ids_contract_tests;` to `validation.rs`: keep it). `loom/src/agent_state/safe_id.rs` (`is_safe_id`).

## Start from

`validation::{validate_id, valid_stage_path_component}` (`validation.rs` lines 24-102); `native_worker::ids::{validate_unit_id, validate_stage_id, validate_invocation_id}`; `codex_lifecycle::authorization::validate_invocation_id` (line 129); `host_verify::submit::is_lower_hex` (line 146); `loom_find_stage_file` in `loom-hooks/_stage_lookup.sh` (the `case "$stage_id"` at line 18).

## Steps

1. `validation.rs` (302 lines now, tests from line 179): `validate_id`, `valid_stage_path_component` and `clap_id_validator` stay exactly as they are (`valid_stage_path_component` also checks session ids in `orchestrator/signals/helpers.rs`). Add, after `validate_id`, `pub fn validate_stage_id(id: &str) -> Result<()>` with a doc comment (a stage id passes `validate_id` and starts with an ASCII letter or digit): it runs `validate_id(id)?` first, so an id with a bad character or a bad length keeps today's message, then `bail!("stage ID '{id}' must start with a letter or digit")` when the first byte is not an ASCII letter or digit. Do not edit any existing test in this file (the integrity gate tracks them). Add one new test, `validate_stage_id_requires_a_letter_or_digit_first`, in the `tests` module: `-x`, `_x`, `-` and `_` are refused by `validate_stage_id` with a message containing `must start with a letter or digit`; `x-1`, `9a` and `a_` are accepted; `validate_id("_x")`, `validate_id("-x")` and `clap_id_validator("_fixture")` are still `Ok`.
1a. `plan/schema/validation.rs`: the stage-id check and the dependency-id check call `crate::validation::validate_stage_id` instead of `validate_id`; the message prefixes (`Invalid stage ID: `, `Invalid dependency ID '<dep>': `) stay. Change nothing else in the file.
2. Do this step first, before step 1: the frozen contract file `ids_contract_tests.rs` calls `crate::validation::lower_hex`, so the lib test target compiles only after it exists. Same file as step 1, in the production part above the tests: `pub fn lower_hex(text: &str, lengths: &[usize]) -> bool`, with a doc comment: true when `text` is made only of `0-9` and `a-f` and its length is one of `lengths`. Body from `host_verify::submit::is_lower_hex` (length in `lengths`, every byte `0-9` or `a-f`); `lower_hex("", &[0])` is true. Keep it in `validation.rs`: the file ends near 330 lines, so no child file is needed. If it passes 360 lines, trim your added tests, not the code.
3. `host_verify/submit.rs`: delete `is_lower_hex`; its two uses call `crate::validation::lower_hex`. In `child_base.rs` remove `use super::submit::is_lower_hex;` and call `crate::validation::lower_hex` at the one call (line 60). In `inbox_drain/check.rs` remove the name from the `submit::{..}` import list (line 13) and call `crate::validation::lower_hex` at lines 109 and 112.
4. `native_worker/ids.rs`: `validate_stage_id` keeps its pre-scan (it names the offending character in `IdError::BadCharacter`) and its final call, which becomes `crate::validation::validate_stage_id(value)`; rewrite its doc comment (it says a leading `-` or `_` is allowed). Keep `validate_unit_id` and `validate_invocation_id` bodies. In `ids_tests.rs`, `stage_id_follows_loom_stage_rule` accepts `_x` and `-x`; remove those two from the accepted list and assert `Err(IdError::BadShape)` for both. Three more tests pinned the old rule; change each to match it and nothing else (the main agent files all four as expected integrity events):
   - `index_tests.rs::stages_lists_only_safe_directories_in_sorted_order` creates the same directories as today (`_leading` included) and now expects `["a-stage", "z-stage"]`, because `index::stages` skips a directory whose name `validate_stage_id` refuses.
   - `index_tests_damage.rs::disposition_none_for_loom_stage_ids_without_records` loops over `["s".repeat(70)]` only (`_x` and `-x` now yield `Unverified`, because `load_all` refuses the id).
   - `admission_tests.rs::admission_accepts_every_loom_stage_id_shape` loops over `["s".repeat(70), "x_1".to_string()]`.
5. `codex_lifecycle/authorization.rs`: the private `validate_invocation_id` replaces its `suffix.len() == 32 && suffix.bytes().all(is_ascii_hexdigit && !is_ascii_uppercase)` with `crate::validation::lower_hex(suffix, &[32])` and keeps its two error messages. `validate_ids` stays as it is.
6. `loom-hooks/_stage_lookup.sh`, `loom_find_stage_file`: extend the unsafe-id `case` pattern to `*[!A-Za-z0-9_-]* | "" | [-_]*)` so a leading `-` or `_` returns 2 like any other unsafe id. Change nothing else in the file.

## Traps

- `planning::summary::store::validate_id` is a separate grammar (`loom/tests/planning_summary_cli_contracts.rs` pins `summary_id_rejects_traversal`): do not touch it. `orchestrator/tick.rs::parse_busy`, the git worktree and cleanup checks and the `stage_service` handlers call `validate_id` on stage ids and keep the wider rule: every stage id they see came through the plan validator. Do not move them onto `validate_stage_id`.
- `native_worker::ids::validate_invocation_id` loops over characters to report `BadCharacter(c)`; keep the loop. `handoff/schema/completion_validate.rs::is_lower_hex(byte)` is a byte predicate with its own length and error messages; keep it.
- `validate_id` has about 220 occurrences in `loom/src` (calls and tests) feeding stage, session, request-key, choice and memory ids; its accept set does not change. After the change run `rg -n '"[-_][A-Za-z0-9]' loom/src --glob '*tests*'` once and list in your report any test other than the four of step 4 that fed such an id to `validate_stage_id`, the plan validator or `native_worker::ids::validate_stage_id`.
- The `validate_id` doc comment holds a doctest; keep it passing.
- `is_safe_id` callers (about 60 uses) stay as they are.

## Done when

`stage-id-rule-is-one-rule` and `lower-hex-refuses-uppercase` pass once the wave is complete. `bash -c 'source loom-hooks/_stage_lookup.sh; loom_debug() { :; }; loom_find_stage_file /nonexistent -x; echo $?'` prints 2. `rg -n 'is_lower_hex' loom/src/host_verify loom/src/orchestrator` finds nothing.

## Proof

The three frozen contract files reference items that the wave-1 units create (`ClaudeUsage::resident`, `validation::lower_hex`, `FrontmatterError`), so the lib test target and `--all-targets` do not compile until all three units have landed theirs. Prove your code with:

```bash
cargo check --manifest-path loom/Cargo.toml --lib
```

The test filters below run once the main agent says the wave is complete; do not run them before:

```bash
cargo test --manifest-path loom/Cargo.toml --lib validation::
cargo test --manifest-path loom/Cargo.toml --lib native_worker::
cargo test --manifest-path loom/Cargo.toml --lib codex_lifecycle::
cargo test --manifest-path loom/Cargo.toml --lib plan::schema::
```

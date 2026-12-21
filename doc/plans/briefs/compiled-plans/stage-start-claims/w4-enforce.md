Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

In the test fixtures below, `<p>` inside a brief path stands for the letter `p`: write `p` in the test. The placeholder keeps this brief from naming a brief path that does not exist.

# w4-enforce: refuse held units (daemon) and deny a spawn naming one (hook)

Stage `stage-start-claims`, worker `w4-enforce`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you, wave 1 beside w1, w2, w5, w6. Builds decision C4. About 20 minutes. Tree facts read at 62beb743c; the foundation (main agent) ran before you.

## Files you own

- `loom/src/native_worker/admission.rs` (one call in `admit_start`, the new function, one `mod` line)
- `loom/src/native_worker/admission_held_tests.rs` (new)
- `loom-hooks/_unit_claims.sh` (new)
- `loom-hooks/spawn-guard.sh` (two lines and one call)
- `loom-hooks/tests/spawn-guard-held-unit.sh` (new)
- `loom-hooks/tests/run-all.sh` (one `run_test` line)
- `loom/src/fs/permissions/constants.rs` (one const, one `LOOM_HOOKS` row)
- The Rust hook harnesses that install `spawn-guard.sh` with its sourced files (step 9): `loom/tests/spawn_guard_model_contracts.rs`, `loom/tests/spawn_compaction_contracts.rs`, `loom/tests/reviewer_brief_guard_contracts.rs`, `loom/tests/integration/hooks_spawn_guard.rs`, `loom/tests/integration/hooks_spawn_guard_gate.rs`, and any other file `rg -l '"_spawn_policy.sh"' loom/tests` lists that also copies `spawn-guard.sh`.

Read only: `loom/src/unit_claims/mod.rs` (the pinned types; `load`), `loom/src/native_worker/admission_tests.rs` (fixture pattern), `loom/src/native_worker/model.rs` (`Provider::parse_selector`), `loom-hooks/_spawn_policy.sh` (`loom_native_lane_spawn` at about line 275, the model of the new hook function), `loom-hooks/tests/spawn-guard-reviewer-model.sh` (the model of the shell test), `loom/src/models/stage/units.rs` (`UnitSpec`).

## Code map (read at 62beb743c)

| File | Symbols | Today |
| --- | --- | --- |
| `native_worker/admission.rs` | `admit_start(work_dir, stage, owner_session_id, payload: &StartRequest) -> Result<AdmissionOutcome, String>`; `check_lane`; `StartRequest { unit_id, brief_path: PathBuf (absolute, inside the stage worktree), brief_sha256, model, effort, after: Vec<String> (selectors `codex:<unit>` or `agy:<unit>`), provider }`; submodules by `#[path]` (`admission_brief.rs` and others); tests `#[cfg(test)] #[path = "admission_tests.rs"] mod tests;` | `admit_start` runs `check_request`, `chain::check_after_shape`, `check_lane`, then `brief::read_brief`. 262 lines. |
| `fs/permissions/constants.rs` | `HOOK_SPAWN_POLICY` (line 12), `LOOM_HOOKS` (line 162; row `("_spawn_policy.sh", HOOK_SPAWN_POLICY)` at 175) | embeds hook sources; the installer writes every row. |
| `loom-hooks/spawn-guard.sh` | sources `_common.sh`, `_spawn_policy.sh`, `_read_discipline.sh` (lines 51-53); `GATE_PASSED` computed at lines 112-115; `if loom_native_lane_spawn "$AGENT_TYPE_REQ" "$GATE_PASSED"; then exit 2; fi` at line 117; `TOOL_INPUT` is the compact JSON of `.tool_input` (line 68) | 299 lines. |
| `loom-hooks/_spawn_policy.sh` | `loom_native_lane_refusal`, `loom_native_lane_spawn ARG GATE` (prints a refusal to stderr, returns 0 to deny, 1 to allow) | 399 lines: add nothing here. |

Read this map again at the stage base before the first edit, anchor by symbol or sentinel text and never by line number, and report a name that moved. The names of stage compiled-skeleton (`Stage.unit_record.units: Vec<UnitSpec>`, `UnitSpec { id, brief, .. }`) and of this stage's foundation (`unit_claims::{load, UnitClaims, ClaimState}`, `UnitClaims::is_held`) must exist at your base: if a name is missing, report it and stop.

## Pinned signatures

```rust
// loom/src/native_worker/admission.rs
pub(crate) fn refuse_held_unit(
    work_dir: &Path,
    stage: &Stage,
    unit_id: &str,
    brief_path: &Path,
    after: &[String],
) -> Result<(), String>;
// consumed (foundation, w1):
// crate::unit_claims::load(work_dir: &Path, stage_id: &str) -> anyhow::Result<Option<UnitClaims>>
// UnitClaims { stage_id, units: BTreeMap<String, UnitClaim>, notes }, UnitClaim { state, failures: Vec<String>, amended, brief: String } (brief: repository-relative, as the plan gives it)
// UnitClaims::is_held(&self, unit_id: &str) -> bool
```

```bash
# loom-hooks/_unit_claims.sh
# loom_held_unit_spawn TOOL_INPUT_JSON GATE_PASSED
#   return 0 (deny; refusal text already printed to stderr) or 1 (allow)
```

## Steps

1. `admission.rs`, below `check_lane` add `refuse_held_unit`:
   - `if stage.unit_record.units.is_empty() { return Ok(()); }`.
   - `let claims = match crate::unit_claims::load(work_dir, &stage.id) { Ok(Some(claims)) => claims, Ok(None) => return Ok(()), Err(error) => { eprintln!("loom: unit claims unreadable for stage '{}': {error:#}; admitting", stage.id); return Ok(()); } };` (fail open: a record that cannot be read never blocks a start).
   - A held unit is one with `claims.is_held(&unit.id)`. The start is refused for the first such unit of `stage.unit_record.units` (in order) for which any of these is true: `unit.id == unit_id`; `brief_path.ends_with(&claim.brief)` where `claim = &claims.units[&unit.id]` and the brief is the one the record holds, not `unit.brief`, skipped when `claim.brief` is empty (`Path::ends_with`, component wise: a start under any other unit id that carries the brief path of a held unit is refused too); `after` holds a selector whose `Provider::parse_selector(selector)` unit part equals `unit.id`.
   - The text, with `first` the first entry of `claims.units[&unit.id].failures` passed through `crate::utils::text::single_line` (or `"no reason recorded"` when there is none): `format!("unit {id} is held: {first}; run loom stage units amend {stage} {id} --owns ... and start it again", id = unit.id, stage = stage.id)`. `id` and `stage` are plan strings: pass each through `single_line` too.
   - Keep the function under 50 lines; a private helper `first_failure(claims, id) -> String` is allowed.
2. `admit_start`: directly after `check_lane(stage, payload.provider)?;` add `refuse_held_unit(work_dir, stage, &payload.unit_id, &payload.brief_path, &payload.after)?;`.
3. Declare the tests below the existing `mod tests;` declaration: `#[cfg(test)] #[path = "admission_held_tests.rs"] mod admission_held_tests;` (the module name carries the filter text `admission_held`).
4. `loom-hooks/_unit_claims.sh`: source-guard like the other sourced hook files (copy the first lines of `_spawn_policy.sh`: header comment and guard). Define `loom_held_unit_spawn`:
   - `[[ "${2:-0}" -eq 1 ]] || return 1` (only under the live-stage gate).
   - `local work_dir="${LOOM_WORK_DIR:-}" stage_id="${LOOM_STAGE_ID:-}"`; return 1 when either is empty, or when `stage_id` matches `*[!A-Za-z0-9_-]*`.
   - `local state="${work_dir}/unit-claims/${stage_id}/state.json"`; return 1 unless `[[ -f "$state" && ! -L "$state" ]]` and the file is at most 1048576 bytes (`[[ $(wc -c <"$state") -le 1048576 ]]`).
   - `local prompt`; `prompt=$(printf '%s' "$1" | jq -r '.prompt // empty' 2>/dev/null)` or return 1; return 1 when empty.
   - Read the held units with `jq`, the tool spawn-guard.sh already uses everywhere, extracting for each held unit its id, its brief path from the record and its first failure: `jq -r '.units // {} | to_entries[] | select(.value.state == "held" and ((.value.brief // "") != "")) | [.key, (.value.brief | gsub("[[:cntrl:]]"; " ")), ((.value.failures[0] // "no reason recorded") | gsub("[[:cntrl:]]"; " "))] | @tsv' "$state" 2>/dev/null`. A jq failure returns 1 (allow).
   - Loop `while IFS=$'\t' read -r unit brief reason; do`: the match is the brief path read from the record, with no file name convention: `[[ "$prompt" == *"$brief"* ]]` (the arm is advisory). On a match print to stderr, with `printf '%s\n' ... >&2 || true`, the text `BLOCKED: unit <unit> is held: <reason>; run loom stage units amend <stage_id> <unit> --owns ... and spawn it again.`, then `return 0`. After the loop `return 1`.
5. `spawn-guard.sh`: after the line that sources `_read_discipline.sh` add `source "$(dirname "$0")/_unit_claims.sh"`; directly after the `loom_native_lane_spawn` line add `if loom_held_unit_spawn "$TOOL_INPUT" "$GATE_PASSED"; then exit 2; fi # held unit (C4)`. Nothing else in the file changes. The file stays under 400 lines.
6. `constants.rs`: beside `HOOK_SPAWN_POLICY` add `pub const HOOK_UNIT_CLAIMS: &str = include_str!("../../../../loom-hooks/_unit_claims.sh");` and the row `("_unit_claims.sh", HOOK_UNIT_CLAIMS),` after the `_spawn_policy.sh` row. It is a sourced helper: it is NOT registered as an event hook (the `HookEvent` list and the hook configuration builder stay untouched). The inventory tests (`fs/permissions/tests/hooks_tests.rs`, `assets/tests/hooks.rs`, `tests/dead_hooks_install_contracts.rs`) compare against `LOOM_HOOKS.len()` and need no edit; run `rg -n 'LOOM_HOOKS' loom/src loom/tests` and report any test that hardcodes a number.
7. `loom-hooks/tests/spawn-guard-held-unit.sh` (new, executable, `bash`, `set -euo pipefail`), modelled on `spawn-guard-reviewer-model.sh`: a temp dir with `$d/work/unit-claims/stage-x/state.json` holding `{"stage_id":"stage-x","units":{"u-py":{"state":"held","failures":["symbol parse_args not found"],"amended":null,"brief":"doc/plans/briefs/<p>/s/w2-py.md"},"u-rust":{"state":"resolved","failures":[],"amended":null,"brief":"doc/plans/briefs/<p>/s/w1-rust.md"}},"notes":[]}`; payload `{tool_name:"Task",tool_input:{subagent_type:"loom-software-developer",model:"haiku",description:"d",prompt:"Read doc/plans/briefs/<p>/s/w2-py.md and implement it" (the brief file name differs from the unit id on purpose)}}`. Run the hook in a subshell with `env -i PATH HOME LOOM_WORK_DIR="$d/work" LOOM_STAGE_ID=stage-x LOOM_MAIN_AGENT_PID=$$` (the gate needs a live ancestor pid: the subshell is a child of this script). Cases: (a) the prompt above under the gate exits 2 and stderr contains `is held:` and `loom stage units amend stage-x u-py`; (b) the same payload without `LOOM_STAGE_ID` and `LOOM_MAIN_AGENT_PID` does not exit 2; (c) a prompt naming `doc/plans/briefs/<p>/s/w1-rust.md` under the gate does not exit 2; (d) with `state.json` replaced by a symlink to a copy of it the hook does not exit 2. Copy the `HOOK=`, `fail()` and temp-dir pattern of the reviewer-model test, and the `$HOME/.claude/agents` setup it uses so the hook reaches the gate with a typed agent.
8. `run-all.sh`: after the `spawn-guard: the spawn ledger records the effort` line add `run_test "spawn-guard: a spawn naming a held unit's brief is denied" "$SCRIPT_DIR/spawn-guard-held-unit.sh"`.
9. Every Rust harness that copies hook files into a temp directory and runs `spawn-guard.sh` lists `("_spawn_policy.sh", hooks::HOOK_SPAWN_POLICY)` (or `HOOK_SPAWN_POLICY`). Because `spawn-guard.sh` now sources `_unit_claims.sh`, add the pair `("_unit_claims.sh", <same path prefix>HOOK_UNIT_CLAIMS)` next to it in each such file (the five named above and any other that `rg -l 'spawn-guard.sh' <file>` confirms). A harness that does not run `spawn-guard.sh` is left alone. Report the list you edited.

## Tests

`admission_held_tests.rs`: a small fixture: temp dir as work dir; a `Stage` (`Stage { id: "held-stage".into(), units: vec![..], ..Stage::default() }`) with two `UnitSpec` built the way the tests of compiled-skeleton build them: `u-py` (brief `briefs/u-py.md`, a Python unit) and `u-rust` (brief `briefs/u-rust.md`, a Rust unit); a record saved with `crate::unit_claims::save` (u-py `Held` with failure `symbol parse_args not found` and `brief: "briefs/u-py.md"`, u-rust `Resolved` with `brief: "briefs/u-rust.md"`; the record's `brief` is what the start request is compared with).
- `a_held_unit_is_refused_with_the_amend_command`: `refuse_held_unit(work, &stage, "u-py", &worktree.join("briefs/u-py.md"), &[])` is `Err` containing `unit u-py is held: symbol parse_args not found` and `loom stage units amend held-stage u-py`; the same call with unit id `other` and the brief path of `u-py` is also `Err` (the brief path match against the record). A third case: a unit `UnitSpec` whose `brief` differs from the record's (stage unit brief `other/u-py.md`) still refuses a start carrying `briefs/u-py.md`. Rejects a check on the unit id alone, and a match on `stage.unit_record.units` instead of the record.
- `a_released_unit_is_admitted`: with u-py saved `Resolved`, the same call is `Ok(())`; with no record at all it is `Ok(())`; for `u-rust` while u-py is held it is `Ok(())`. Rejects refusing every unit of a stage with one held unit.
- `a_start_after_a_held_unit_is_refused`: `refuse_held_unit(work, &stage, "u-rust", &worktree.join("briefs/u-rust.md"), &["codex:u-py".to_string()])` is `Err` containing `unit u-py is held`, and with `agy:u-py` also `Err`. Rejects ignoring `--after`.
The function reads no project files, so the Python-named and Rust-named units above are the whole fixture set.

## Checks to run

```bash
cargo build 2>&1 | tail -20
cargo test --lib admission_held
bash loom-hooks/tests/spawn-guard-held-unit.sh
bash loom-hooks/tests/spawn-guard-reviewer-model.sh
cargo test --test spawn_guard_model_contracts
```

## Traps

- A harness that omits `_unit_claims.sh` fails at `source` with an exit that names no hook file; step 9 is the fix (a new hook registration has a site beyond the documented ones: `doc/loom/knowledge/mistakes/refactor-stragglers.md`).
- `_spawn_policy.sh` is 399 lines and `spawn-guard.sh` 299: no new function goes into either.
- An `Err` from `unit_claims::load` admits and logs; only a held unit refuses.
- The hook is advisory (a prompt that omits the path, the main agent doing the work itself, and teammates pass). The brief match reads the path stored in the record, so file naming does not matter; a prompt that gives the brief by a different spelling of the path (absolute, or with `./`) passes.
- A symlinked `state.json` or one over 1 MiB is never read by the hook.

## Report back

Files changed; the harness files edited in step 9; any test that hardcodes the hook count; a missing foundation or compiled-skeleton name; anything for plan 5.

Read doc/plans/briefs/rebuild-cleanup/common.md first.

# cleanup-doctrine / ceilings

| Field | Value |
| --- | --- |
| Plan | `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` |
| Stage | `cleanup-doctrine` |
| Worker | `ceilings` |
| Lane | agy helium; common.md rule 15 binds you |
| Runs | after `template`, `orchestration-skill`, `surfaces` and `signal-text` have returned; `pins` runs after you |
| Estimate | about 10 minutes |

Files owned:

```text
loom/src/orchestrator/signals/tests_size.rs
loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs
doc/evidence/execution-rebuild/cleanup/ceilings.md
```

Read only: every other file. The procedures are in `doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/pins.md`; read this section of it in full and do it. Every constant name and value there was read at a70818d95: read each file again before you edit it.

1. **"Ceilings", steps 1 to 8.** You set the constants in your two files: `CLAUDE_MD_TEMPLATE_MAX_BYTES`, `ORCHESTRATION_SKILL_MAX_BYTES`, and the prefix constants only as step 6 allows. The duplicates `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP` sit in `delegation_doctrine_contract_tests.rs`, which `pins` owns: `pins` sets them from the same `wc -c` measurement. Change constants and the doc comments that state a budget. Leave every `assert!` statement and message as it is.

A template that is not smaller than at the stage base, or a sum of the template and the directory `skills/loom-orchestration/` that is not smaller than at the stage base, is no ceiling to set: stop and report the sizes to the stage's main agent. No other bound exists: the template's size is whatever its content needs.

## Evidence

`doc/evidence/execution-rebuild/cleanup/ceilings.md`: a table of each constant with its value at the stage base and its new value, the four measured sizes (`wc -c` of the template, the skill, and both at the stage base), and the commands you ran.

## Check

Run only your own tests, by name, and read the failures from a log:

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs
```

A compile error in a file you do not own is a text worker's edit that a pin has not followed yet: `pins` runs after you and follows it. When the test binary does not build for that reason, set the constants from the `wc -c` measurements, say so in your evidence file, and leave the test run to `pins`. The check the daemon runs for this unit needs no build: it compares the two constants of `tests_size.rs` with the measured sizes.

## Traps

- The ceilings carry no headroom. You run once. A later fix that changes the template or the skill sets the four size constants itself, as its last step; the stage's main agent says so in the fix brief.
- `worker_core_contract_tests.rs` reads the four constants by name out of the two test files. Keep the names and the form `const NAME: usize = N;`.
- A ceiling equals the measured size of its file. The skill ceiling may pass its value at the stage base only by the sentences `orchestration-skill.md` in the evidence directory lists as received.

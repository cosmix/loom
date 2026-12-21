Read doc/plans/briefs/rebuild-cleanup/common.md first.

# cleanup-doctrine / ceilings

| Field | Value |
| --- | --- |
| Plan | `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` |
| Stage | `cleanup-doctrine` |
| Worker | `ceilings` |
| Lane | agy helium, effort high; common.md rule 15 binds you |
| Runs | after `template`, `orchestration-skill`, `surfaces` and `signal-text` have returned; `pins` runs after you |
| Estimate | about 12 minutes |

Files owned:

```text
loom/src/orchestrator/signals/tests_size.rs
loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs
loom/src/orchestrator/signals/tests_doctrine_commands.rs
doc/evidence/execution-rebuild/cleanup/start-sizes.txt
doc/evidence/execution-rebuild/cleanup/ceilings.md
```

Read only: every other file. The procedures are in `doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/pins.md`; read these three sections of it in full and do them in this order. Every constant name and value there was read at 3d7d3271f: read each file again before you edit it.

1. **"Start sizes".** Write `start-sizes.txt` from the tree of the stage base before any other edit. `HEAD` is the stage base, because no worker commits.
2. **"Ceilings", steps 1 to 8.** You set the constants in your two files: `CLAUDE_MD_TEMPLATE_MAX_BYTES`, `ORCHESTRATION_SKILL_MAX_BYTES`, and the prefix constants only as step 6 allows. The duplicates `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP` sit in `delegation_doctrine_contract_tests.rs`, which `pins` owns: `pins` sets them from the same `wc -c` measurement. Change constants and the doc comments that state a budget. Leave every `assert!` statement and message as it is.
3. **"Command minimums".** Set the three minimums to the measured counts; leave the hook minimum.

A template that is not smaller than at the stage base, or a sum of the template and the directory `skills/loom-orchestration/` that is not smaller than at the stage base, is no ceiling to set: stop and report the sizes to the stage's main agent. No other bound exists: the template's size is whatever its content needs.

## Evidence

`doc/evidence/execution-rebuild/cleanup/ceilings.md`: a table of each constant with its value at the stage base and its new value, the four measured sizes (`wc -c` of the template, the skill, and both at the stage base), the three command counts, and the commands you ran.

## Check

Run only your own tests, by name, and read the failures from a log:

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs loom/src/orchestrator/signals/tests_doctrine_commands.rs
```

A compile error in a file you do not own is a text worker's edit that a pin has not followed yet: `pins` runs after you and follows it. When the test binary does not build for that reason, set the constants from the `wc -c` measurements, say so in your evidence file, and leave the test run to `pins`.

## Traps

- The ceilings carry no headroom. After a review fix round changes the template, the skill or a signal text, the stage's main agent sends this brief again: measure and set again.
- `worker_core_contract_tests.rs` reads the four constants by name out of the two test files. Keep the names and the form `const NAME: usize = N;`.
- A ceiling equals the measured size of its file. The skill ceiling may pass its value at the stage base only by the sentences `orchestration-skill.md` in the evidence directory lists as received.

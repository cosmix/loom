# Evidence: worker `ceilings`

## Measured sizes

Stage-base sizes come from `doc/evidence/execution-rebuild/cleanup/template.md` and `doc/evidence/execution-rebuild/cleanup/orchestration-skill.md` (matching `a70818d95`). Current sizes come from `wc -c`.

| Surface | Stage base (B) | Measured now (B) | Delta (B) |
| --- | ---: | ---: | ---: |
| `CLAUDE.md.template` | 21,493 | 13,379 | -8,114 |
| `skills/loom-orchestration/SKILL.md` | 32,124 | 34,051 | +1,927 |
| `skills/loom-orchestration/references/logic-probe.md` | 7,459 | 7,118 | -341 |
| `skills/loom-orchestration/` total | 39,583 | 41,169 | +1,586 |
| `CLAUDE.md.template` + `skills/loom-orchestration/` | 61,076 | 54,548 | -6,528 |
| `generate_stable_prefix()` | 8,346 | 8,222 | -124 |

Checks against T5 and the Ceilings procedure:

- `CLAUDE.md.template` shrank from 21,493 B to 13,379 B (-8,114 B).
- `CLAUDE.md.template` + `skills/loom-orchestration/` shrank from 61,076 B to 54,548 B (-6,528 B).
- `skills/loom-orchestration/` grew by 1,586 B (within the 2,600 B allowance in `common.md` T5).
- In `orchestration-skill.md`, the `Added B` column of `## Received` sums to 1,607 B. Its `End` table accounts for `SKILL.md` as 32,124 B start, -387 B deletion/reconciliation pass (31,737 B), +521 B daemon/manual heading split (32,258 B), and +1,595 B received template clauses (33,853 B), then +198 B net of review fixes (34,051 B).
- `generate_stable_prefix()` shrank from 8,346 B to 8,222 B (-124 B), matching `signal-text.md`.
- integration-verify later set `SKILL.md` to 34,818 B and the directory to 42,001 B; both skill constants follow.

## Constants

| Constant | File | Stage base | New value | Status |
| --- | --- | ---: | ---: | --- |
| `CLAUDE_MD_TEMPLATE_MAX_BYTES` | `loom/src/orchestrator/signals/tests_size.rs` | `21_542` | `13_379` | Updated to measured size |
| `ORCHESTRATION_SKILL_MAX_BYTES` | `loom/src/orchestrator/signals/tests_size.rs` | `32_134` | `34_051` | Updated to measured size |
| `STABLE_PREFIX_MAX_BYTES` | `loom/src/orchestrator/signals/tests_size.rs` | `8_346` | `8_222` | Tightened to measured size (`signal-text.md`) |
| `STANDARD_PREFIX_CEILING` | `loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs` | `8_346` | `8_222` | Tightened to measured size (`signal-text.md`) |
| `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` | `loom/src/orchestrator/signals/tests_size.rs` | `9_830` | `9_830` | Unchanged (test passes) |
| `AGENTS_MD_TEMPLATE_MAX_BYTES` | `loom/src/assets/mod.rs` | `12_288` | `12_288` | Read-only, unchanged |
| `CLAUDE_MD_TEMPLATE_CAP` | `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` | `21_542` | `13_379` | Updated by `pins` |
| `ORCHESTRATION_SKILL_CAP` | `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` | `32_134` | `34_051` | Updated by `pins` |

Every `assert!` statement, assertion message, and constant declaration form (`const NAME: usize = N;`) stayed untouched. Existing doc comments in both files already state that ceilings equal measured sizes rather than budgets with headroom, so no doc comment required editing.

## Commands run

```bash
rg --files skills/loom-orchestration | sort && wc -c CLAUDE.md.template $(rg --files skills/loom-orchestration | sort)
```

Output:

```text
skills/loom-orchestration/SKILL.md
skills/loom-orchestration/references/logic-probe.md
13379 CLAUDE.md.template
34051 skills/loom-orchestration/SKILL.md
 7118 skills/loom-orchestration/references/logic-probe.md
54548 total
```

Baseline test run (before edits):

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
```

Result: `tests_size` exited 101 (7 passed, 1 failed: `orchestration_skill_stays_under_its_size_ceiling` reported `33853 bytes (ceiling 32134)`); `exit_doctrine_contract_tests` exited 0 (1 passed).

Prefix measurement run (after setting `STABLE_PREFIX_MAX_BYTES` and `STANDARD_PREFIX_CEILING` to `1`):

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
```

Result: `generate_stable_prefix() regrew to 8222 bytes (ceiling 1).` Both constants were then set to `8_222`.

Final check (after all edits):

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
rustfmt --edition 2021 --check loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs
```

Result:

- `tests_size`: exit 0 (`8 passed; 0 failed`)
- `exit_doctrine_contract_tests`: exit 0 (`1 passed; 0 failed`)
- `rustfmt --edition 2021 --check`: exit 0 (no output)

## Outside my files

- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`: `CLAUDE_MD_TEMPLATE_CAP` (set to `13_379`) and `ORCHESTRATION_SKILL_CAP` (set to `34_051`) are owned by `pins`.

## Kept

- `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES = 9_830` (`tests_size.rs`): test passes; step 6 leaves it unchanged unless failing.
- `PLAN_OVERVIEW_MAX_BYTES = 4_096` (`tests_size.rs`): unrelated truncation cap.
- `AGENTS_MD_TEMPLATE_MAX_BYTES = 12_288` (`assets/mod.rs`): read-only, unchanged.
- All `assert!` statements and failure messages in both edited test files.

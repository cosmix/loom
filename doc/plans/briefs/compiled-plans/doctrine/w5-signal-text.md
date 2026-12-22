Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `doctrine`, worker `w5-signal-text`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. Builds decision D2 (the contract writer works beside the implementers) in the contract and stage signal text, with the one new branch the stage signal needs for a stage that is not frozen yet, D4's one merge-signal sentence, and the two skill sentences of D5 and D2.

## Files you own

- `loom/src/orchestrator/signals/contract/rules.rs`
- `loom/src/orchestrator/signals/contract.rs`
- `loom/src/orchestrator/signals/v2_section.rs`
- `loom/src/orchestrator/signals/merge.rs`
- `skills/loom-dead-code-check/SKILL.md`
- `skills/loom-swift/SKILL.md`

Read only: `loom/src/orchestrator/signals/v2_section_review.rs` (no edit, see Row 6), `loom/src/orchestrator/signals/contract_tests.rs`, `v2_section_tests.rs`, `tests_merge.rs`, `tests_size.rs` (same directory). Tests are not yours (see Tests).

## Code map (read at 3d7d3271f; sentinels are searched again at the stage base)

| File | Symbol | Today |
| --- | --- | --- |
| `contract/rules.rs` | `WRITING_RULES` (const) | Rules 1 to 7 of the contract writer's `## Your Job`. Rule 3 ends "A compile or collection failure counts as failing." Rule 4 ends "the stage belongs to the implementation session after you." |
| `contract.rs` | `append_stage_context` | Pushes `## Stage Context` with "The implementation session after you builds this." |
| `v2_section.rs` | `append_frozen_contracts` | Doc comment "before any implementation session starts"; pushes "A contract session wrote these tests and froze them before you started. They fail now; your implementation makes them pass." once the freeze record loads |
| `merge.rs` | `format_merge_context` | `## Merge Context` text; first line "You are resolving a **merge conflict** between ..." |
| `v2_section_review.rs` | review bullet | "a build failure stays a failure": about impact tests at completion, still true |

Read the map again at the stage base, anchor by sentinel and symbol never by line, and report a sentinel that moved or vanished. Plan 1 and the earlier contract stages of this plan (the freeze and the companion stages) may have reworded neighbours: keep their edits.

## Steps

Keep the Rust string style of each file: lines end in `\` inside a literal, at most 100 columns, a literal `\n` where the old text had one.

### Row 1. contract/rules.rs, rule 3

Sentinel: `A compile \` / `or collection failure counts as failing.` (the sentence spans two source lines). Replace the whole rule 3 (from `3. Every contract test must fail now` through `counts as failing.\n\`) with:

```rust
     3. Each contract test must fail now, at the stage's base, while the implementers work \
     beside you. In a stage that depends on a standard stage, a test builds against what \
     those stages merged and fails there: a build failure is refused. A stage with no \
     standard dependency counts a build failure as failing.\n\
```

The literal "must fail now" stays (pinned by `contract_tests.rs`). "Every contract test must fail now" does not: an acceptance criterion of this stage searches for it and expects no hit.

### Row 2. contract/rules.rs, rule 4

Sentinel: `implementation session after you.`. Replace the whole rule 4 (from `4. Do not commit` through `after you.\n\`) with:

```rust
     4. Do not commit and do not run `loom stage complete`: the stage belongs to the stage \
     session working beside you. Its implementers are already working and never edit \
     contract or harness files. A question you put to the operator leaves the stage \
     running. When a freeze is cancelled because the stage session was replaced, run the \
     freeze again.\n\
```

(In the file the backticks around `loom stage complete` are literal backticks.)

### Row 2b. contract/rules.rs, rule 8

Sentinel (read at d1f0d20c6, in `freeze_rule`): `The freeze checks that you changed only contract files,` / `harness files and the scaffold edits, then asks the daemon to run every contract on` / `the host and freeze them.` (three source lines). The freeze no longer reads any other change of the shared worktree. Replace the sentence with:

```rust
         your note and decides. The freeze reads your contract files, harness files and \
         scaffold edits, ignores every other change in the worktree, and has the daemon run \
         each contract in a checkout of the stage's base and freeze it. A file you change \
         while it runs voids it.\n"
```

(the first words, `your note and decides.`, end the sentence before and stay as they are; `freeze_rule` is a `format!`, so write no braces.)

### Row 3. contract.rs, stage context

Sentinel: `The implementation session after you builds this.`. Replace the two source lines of that literal with:

```rust
        "The stage session working beside you builds this; its implementers are already \
         working. It is context for your contracts; build none of it.\n\n",
```

### Row 4. v2_section.rs

Two edits.

Doc comment, sentinel `before any implementation`: replace the three comment lines from `/// contract session has frozen them` through `/// session starts.` with:

```rust
/// freeze record exists, while the contract writer works beside the stage
/// session until then.
```

(the first line of the comment above them, ending "Rendered once the", stays; check the sentence still reads "Rendered once the freeze record exists, ...").

Literal, sentinel `A contract session wrote`: replace the two source lines of the literal with:

```rust
        "A contract writer works beside you. These tests are frozen: you never edit a \
         contract file or a path under the harness globs. They fail now; your \
         implementation makes them pass. The units section of this signal lists your \
         workers.\n\n",
```

Code, the unfrozen branch. A stage session now starts before the freeze, and `append_frozen_contracts` renders nothing without a freeze record, so the session would be told nothing about its contracts. Replace the `let Ok(Some(record)) = load_freeze(..) else { return; };` of `append_frozen_contracts` with a `match`: `Ok(Some(record)) => record`, `Ok(None) => { append_unfrozen_contracts(content, stage); return; }`, `Err(_) => return`, and add:

```rust
/// What a stage session started before the freeze is told: the tests its
/// contract writer is writing beside it, and what holds until they freeze.
fn append_unfrozen_contracts(content: &mut String, stage: &Stage) {
    content.push_str(
        "\n## Contracts\n\nA contract writer, a second loom session, works beside you in this \
         worktree and writes these tests. They are not frozen yet.\n\n\
         | Contract | File | Scenario |\n| --- | --- | --- |\n",
    );
    for contract in &stage.contracts {
        content.push_str(&format!(
            "| `{}` | `{}` | {} |\n",
            table_cell(&contract.id),
            table_cell(&contract.file),
            table_cell(&contract.scenario),
        ));
    }
    let id = &stage.id;
    content.push_str(&format!(
        "\n- Start your units now; do not wait for the writer.\n\
         - Never write a contract file or a path under the stage's harness globs: a commit \
         that touches one is refused.\n\
         - Until the freeze `loom check {id}` names the contract writer and starts nothing, \
         and `loom stage complete {id}` is refused. Do not pass `--force`: keep working, then \
         repeat the command.\n\
         - `loom stage contracts show {id}` prints the freeze record once it exists; from then \
         on the rules below hold.\n",
    ));
    append_frozen_contract_commands(content, id);
}
```

`contract.scenario` is a `String` of `ContractSpec`; `table_cell` strips what would break the table. The heading `Contracts` is in the `EXPECTED_SECTIONS` list of `parse.rs` already. `v2_section.rs` stays far under 400 lines (106 at d1f0d20c6 plus the units call).

Restore bullet, sentinel `copies the frozen content back into the` in `append_frozen_contract_commands`: after `(\`--contract <id>\` for one contract).` add to the same bullet:

```text
When it says that this session may not write the file, stage the file and run `loom stage commit`: loom refuses that commit and puts the frozen copy back; then stage it again.
```

### Row 5. merge.rs

Sentinel: `You are resolving a **merge conflict** between`. After that source line (which ends `.\n\n\`) insert this source line, and change the blank-line pair so exactly one blank line separates the paragraphs:

```rust
         A path the plan lists as regenerated comes back from its declared command: take \
         either side of it and hand-merge only the other conflicted files.\n\n\
```

So the literal reads: heading, blank line, the "You are resolving" sentence ending `.\n\n\` replaced by `.\n\`, the new line ending `.\n\n\`, then the bullets. Keep every placeholder (`{source_branch}`, `{target_branch}`, `{}`) and the trailing `stage.id` argument unchanged.

### Row 6. v2_section_review.rs

Sentinel `a build failure stays a failure`: no edit. The sentence is about completion-time impact tests and stays true. Report that you left it.

### Row 7. skills/loom-dead-code-check/SKILL.md

Sentinel `from every implementation`. Replace `primary home; catches orphans from every implementation stage.` with:

```text
primary home for a plan with two or more standard stages; catches orphans from all its implementation stages. A plan with exactly one standard stage has no integration-verify: put the check in that stage's acceptance.
```

The words `from every implementation` must not come back: an acceptance criterion searches for them.

### Row 8. skills/loom-swift/SKILL.md

Sentinel `contract session changes`. Replace `the contract session changes` with `the contract writer changes`. Nothing else in that bullet.

### Row 9. Phrases to search and report

Run `rg -n -i -e 'implementation session' -e 'before the implementation' -e 'implementation exists' loom/src/orchestrator/signals/contract loom/src/orchestrator/signals/contract.rs loom/src/orchestrator/signals/v2_section.rs skills/loom-swift/SKILL.md skills/loom-dead-code-check/SKILL.md`. Report every hit that your rows did not rewrite; edit none.

## Tests

None written by you; w6-pins writes the test of the unfrozen branch. Byte ceilings (`tests_size.rs`): none of these constants counts toward `STABLE_PREFIX_MAX_BYTES` or `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES`. The contract signal is not a standard-stage signal, and `v2_section.rs` and `merge.rs` text is dynamic text, which the floor test excludes (`tests_size.rs` comment above the floor constant). The replacements need no length cap; none is longer than needed.

Tests that pin these constants, searched with `rg -F` over `loom/src` and `loom/tests` at 3d7d3271f:

| Phrase | Hit | Verdict |
| --- | --- | --- |
| "must fail now" | `contract_tests.rs` (asserts the contract signal contains it) | Kept in Row 1; no change |
| "## Frozen Contracts" | `v2_section_tests.rs`, `tests_signal_publication.rs` | Heading unchanged; no change |
| "A contract session wrote", "The implementation session", "implementation session after", "or collection failure", "before any implementation" | none in any test file | No test change |
| "You are resolving a **merge conflict**" | `tests_merge.rs` and `monitor/tests/merge_sessions.rs` hold it only inside parse fixtures that differ from the production text | No test change |

No test beside these constants must change, and no test that reads several surfaces. Worker w6-pins owns the contract-file needles of this stage (`contract-writer-works-beside`: the rules constant lacks "implementation session after", `v2_section.rs` lacks "A contract session wrote"); if its needles read your files, they match Rows 1, 2 and 4.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 --check loom/src/orchestrator/signals/contract/rules.rs loom/src/orchestrator/signals/contract.rs loom/src/orchestrator/signals/v2_section.rs loom/src/orchestrator/signals/merge.rs
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::contract::tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::v2_section::tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests::tests_merge
rg -F -e 'A contract session wrote' -e 'implementation session after' -e 'compile or collection' -e 'before any implementation' loom/src/orchestrator/signals/contract loom/src/orchestrator/signals/contract.rs loom/src/orchestrator/signals/v2_section.rs
```

The last command prints nothing. Run the three tests only when `cargo check` passes.

## Traps

- A Rust string continuation (`\` at the end of a line) eats the next line's leading spaces: keep exactly one trailing space inside the literal before the `\` where the words need it, as in the replacements above.
- `rules.rs` is a plain literal, not `format!`: write no braces in it. `merge.rs` is a `format!`: the new sentence holds no braces.
- Rule 3's "must fail now" and rule 1's "Implement nothing" are pinned by `contract_tests.rs`: keep both.
- The merge sentence in Row 5 depends on the regenerated-paths merge stage of this plan: it states the declared command's role and promises no more. If that stage's code is absent at your base, the sentence stays.
- Generic text: Rows 1 to 5 name no tool, path or language; keep it so.

## Report back

Files changed. Sentences made false elsewhere: the contract-phase text in `skills/loom-plan-writer/references/v2-contracts.md` and the README (owners w2-refs-plan and w4-runtime-doc), and any hit of Row 9. `v2_section_review.rs` left unchanged. Sentinels that moved. Output of the checks. Anything for plan 5.

Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# Stage doctrine, worker w6-pins (lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you, wave 2: starts after w1-skill, w2-refs-plan, w3-refs-rest, w4-runtime-doc and w5-signal-text returned)

Builds: the pins of D1 to D5. Brief written at 62beb743c; every statement about the tree names that commit.

why (above the floor): the worker iterates on failing pins that read surfaces five other workers wrote, and sets byte ceilings from measured sizes.

## Files you own

- `loom/tests/routing_guidance_contracts.rs`
- `loom/tests/planning_guidance_contracts.rs`
- `loom/src/orchestrator/signals/tests_size.rs`
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/tests_doctrine_prefixes.rs`
- `loom/src/orchestrator/signals/tests_doctrine_v2.rs`
- `loom/src/orchestrator/signals/contract_tests.rs`
- `loom/src/orchestrator/signals/tests_merge.rs`
- `loom/src/orchestrator/signals/v2_section_tests.rs`
- plan 1's `loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs` (exists at d1f0d20c6)

Files you read only: every file of w1 to w5, `doc/plans/briefs/compiled-plans/doctrine/w1-skill.md` to `w5-signal-text.md` (their "Report back" sections), `loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs` (the frozen contract file of this stage), `loom/src/orchestrator/signals/mod.rs`, `loom/src/orchestrator/signals/test_prose.rs`, `loom/tests/planning_guidance_contracts/support.rs`.

Frozen contract file: `compiled_plans_doctrine_contract_tests.rs` holds only contract tests and was written by the contract session before you. You write nothing in it and edit no contract. If one of its tests fails after w1 to w5, the text is wrong: name the surface, the test and the needle in your report, so the main agent sends the fix to the surface's owner. Do not edit a surface text yourself.

## Code map (read at 62beb743c)

| File | Symbol | Today |
| --- | --- | --- |
| `loom/tests/routing_guidance_contracts.rs` | consts `PARALLELIZATION`, `AUTHORING_DETAIL`, `STAGE_SIZING`, `PLAN_WRITER`, `CODEX_IMPLEMENTERS` (include_str of the skill files) | read the surfaces |
| same | `table_cells`, `is_separator`, `tier_columns`, `assert_tables_carry_haiku` | parse markdown tables with a `Tier` header and demand a `haiku` cell in each |
| same | `worked_examples_carry_haiku_rows` | calls `assert_tables_carry_haiku` with minimums 1 (parallelization.md) and 2 (authoring-detail.md), then checks the stage-sizing GOOD `Spawn ONE` line names `loom-software-developer` |
| same | `plan_writer_states_the_routing_rules` | needle list: `"Tier every row downward."`, `"Bundle within a tier, split across tiers."`, `"A haiku brief settles four things."`, `"gpt-6.3-astra"` on PLAN_WRITER, then two needles on CODEX_IMPLEMENTERS |
| `loom/tests/planning_guidance_contracts.rs` | `template_skeleton_carries_implements_and_verifies` | reads `skills/loom-plan-writer/references/plan-template.md` through `repo_file`, takes the lines of the four-backtick markdown block, asserts the second non-empty line starts with `Implements:`, runs `git init -q` in a `tempfile::tempdir()`, writes the block with `put(temp.path(), "doc/plans/PLAN-tpl.md", ...)`, runs the `CARGO_BIN_EXE_loom` binary `plan verify doc/plans/PLAN-tpl.md` with `LOOM_*` variables removed and `LOOM_HOME` set to `temp/home`, asserts success |
| `loom/tests/planning_guidance_contracts/support.rs` | `put(root, rel, content)`, `repo_file(rel)` | `put` creates the parent directories and writes; imported by the test file already |
| `loom/src/orchestrator/signals/tests_size.rs` | `CLAUDE_MD_TEMPLATE_MAX_BYTES` (21_750), `ORCHESTRATION_SKILL_MAX_BYTES` (28_966), `STABLE_PREFIX_MAX_BYTES` (8_418), `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` (9_902), all read at d1f0d20c6 | the first two are compared with `CLAUDE_MD_TEMPLATE.len()` and `ORCHESTRATION_SKILL.len()`; measured at d1f0d20c6: 21_746 and 28_966 |
| `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` | `CLAUDE_MD_TEMPLATE_CAP` (21_750), `ORCHESTRATION_SKILL_CAP` (28_966) | mirrors of the two constants above |
| `loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs` | `STANDARD_PREFIX_CEILING` (8418) | mirror of `STABLE_PREFIX_MAX_BYTES`; stays |

Read the code map again at the stage base before the first edit. Plan 1's doctrine stage changes the ceilings, the Tier cell rule and the pinned sentence before this stage runs, so the numbers above move. Anchor by symbol or sentinel phrase, never by line number, and report a name that moved.

## Pinned signatures

None cross workers. The needle you assert is the sentence w1-skill reports for its Tier paragraph: `Start every unit on the floor lane.` (read w1-skill's "Report back" and `skills/loom-plan-writer/SKILL.md` to confirm it is spelled exactly so; use the spelling in the file).

## Steps

1. Run the retired-phrase search over the tests (command in the Sweep section, first block). Every test file it prints that asserts one of the phrases is yours to edit; a file outside the owned list goes in your report with its line, and you edit it only if it is a test file (file name contains `tests` or `_test`, or path under `loom/tests/`). At 62beb743c the search shows only: `routing_guidance_contracts.rs` ("Tier every row downward."); production text in `contract/rules.rs`, `contract.rs`, `v2_section.rs` (w5-signal-text) and `format/native_doctrine.rs` (the line "file-ownership table as any Claude subagents", owner of `format/`: report it, plan 1 reworks that file); and two doc comments in `retrieval.rs` and `tests_brief_e2e.rs` that name `EXECUTION PLAN` blocks as text of old stage descriptions (leave them).
2. `routing_guidance_contracts.rs`, `worked_examples_carry_haiku_rows`. Replace `tier_columns`, `assert_tables_carry_haiku`, `table_cells` and `is_separator` (delete all four once nothing else calls them: `rg -n 'table_cells|is_separator' loom/tests/routing_guidance_contracts.rs`) with one helper:

```rust
/// Number of `units:` blocks in fenced yaml whose unit entries carry `lane: haiku`.
fn haiku_unit_blocks(doc: &str) -> usize {
    let mut count = 0;
    let mut in_yaml = false;
    let mut block = String::new();
    for line in doc.lines() {
        let fence = line.trim_start().strip_prefix("```");
        match (in_yaml, fence) {
            (false, Some(info)) if info.trim() == "yaml" => {
                in_yaml = true;
                block.clear();
            }
            (true, Some(_)) => {
                in_yaml = false;
                if block.contains("units:") && block.contains("lane: haiku") {
                    count += 1;
                }
            }
            (true, None) => {
                block.push_str(line);
                block.push('\n');
            }
            _ => {}
        }
    }
    count
}
```

   Replace the two `assert_tables_carry_haiku` calls with:

```rust
    assert_eq!(haiku_unit_blocks(PARALLELIZATION), P, "parallelization.md units blocks with lane haiku");
    assert_eq!(haiku_unit_blocks(AUTHORING_DETAIL), A, "authoring-detail.md units blocks with lane haiku");
```

   P and A are the counts w3-refs-rest reports (expected P = 1 and A = 2). Use `assert_eq` with exactly the reported numbers, so a file that keeps tables beside units or drops a block fails. Keep the `Spawn ONE` assertion untouched. Run `rg -c 'lane: haiku' <file>` yourself on both files; if it disagrees with the report, the report is wrong: use the measured number and say so.
3. `routing_guidance_contracts.rs`, `plan_writer_states_the_routing_rules`: in the first needle array replace `"Tier every row downward."` with `"Start every unit on the floor lane."`. Nothing else changes in that array.
4. `planning_guidance_contracts.rs`, `template_skeleton_carries_implements_and_verifies`. The test already builds its temporary project: `tempfile::tempdir()` plus `git init -q`, the plan at `doc/plans/PLAN-tpl.md`. The new template names two brief files and the plan's name is part of the briefs bundle path (w2-refs-plan reports them; at design time two brief files of a bundle named feature-a, one per unit w1-core and w2-tests). Change:
   - the plan path `doc/plans/PLAN-tpl.md` becomes `doc/plans/PLAN-feature-a.md` in the `put` call and in the `plan verify` argument;
   - before the `put` of the plan, for every line of `block` whose trimmed text starts with `brief:` (or `- brief:`) take the value (strip the key and surrounding quotes and spaces) and `put(temp.path(), value, "")`; use the `regex` crate already in Cargo.toml: `Regex::new(r"(?m)^\s*(?:-\s*)?brief:\s*\"?([^\s\"]+)\"?\s*$")` over `block.join("\n")`, `captures_iter`, group 1. Assert at least two paths were found (`assert!(briefs.len() >= 2, ...)`) so a template without briefs fails here and not by accident;
   - leave the `Implements:` assertion, the `LOOM_*` removal and the success assertion as they are;
   - the verify run in the temp repository sees untracked files; if verify needs the briefs committed, add `git add -A` and `git -c user.name=t -c user.email=t@t commit -qm init` through `Command::new("git")` in the same directory after the puts, and say so in your report. Try without first.
   The brief files hold empty text, so the test reads no ecosystem. The fixture is the template itself (a Python service in its examples, a unit set of three ecosystems elsewhere); no Rust project is needed.
5. Ceilings. After w4-runtime-doc returned, run `wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md`. Set `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `CLAUDE_MD_TEMPLATE_CAP` to the first size, `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` to the second, with underscore grouping as the files write them (`21_750`). The ceiling equals the measured size: headroom 0. Expected: the orchestration skill from 28,966 to 29,797 (a raise the plan states and the operator accepts by running it), the template from 21,750 to 21,745. A size above 29,797 or 21,750 is not covered: set nothing, report both numbers, and the stage's main agent has w4-runtime-doc's text shortened. A smaller size is set as measured. Report the old and new numbers. `STABLE_PREFIX_MAX_BYTES`, `STANDARD_PREFIX_CEILING` and `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` stay. Their tests run in the scoped command; if one fails, a worker edited stable or semi-stable text: report the file and the difference, set nothing.
6. Plan 1's contract file (`tail_shape_doctrine_contract_tests.rs`). If `fd tail_shape_doctrine_contract_tests loom/src` finds nothing, report "absent" and skip. Otherwise open it. Plan 1's eight contracts (plan 1, stage doctrine, `contracts:` list) are: plan_writer_surfaces_state_the_shape_and_worker_rules, delegation_surfaces_state_one_worker_per_piece, floor_lanes_name_luna_and_helium_with_a_stated_reason, gate_doctrine_agrees_on_every_surface, dispute_doctrine_waits_once_for_filing_and_verdict, contract_replacement_lists_no_ids, acceptance_doctrine_scopes_standard_stages_and_gives_three_ecosystems, logic_probe_runs_beside_the_first_review_round. Those that assert a worker-table, Tier-cell or contract-session needle:
   - floor_lanes_name_luna_and_helium_with_a_stated_reason: asserts the `(why: <reason>)` form on the plan-writer skill, the orchestration skill, the template and codex-implementers.md. The plan-writer Tier paragraph is now the unit paragraph of w1 (`why` field, "above the floor"). Edit only the plan-writer skill part of the needle: accept `above the floor` with a non-empty `why` on `skills/loom-plan-writer/SKILL.md`; the orchestration skill, template and codex-implementers.md needles stay unless w3 or w4 reported removing the literal (read their reports). Floor words `codex luna` and `agy helium` and "mechanical work only" stay asserted.
   - plan_writer_surfaces_state_the_shape_and_worker_rules: its needles on SKILL.md, authoring-detail.md, grounding-protocols.md, stage-sizing.md (the shape banner, `ONE WORKER PER INDEPENDENT PIECE`, the skeleton-stage stub rule, `dependency_why`, "a stage owns one checkout") stay. Read each file: if w1 or w3 reported removing a sentence one of these needles reads, rewrite that needle to the unit wording the file now holds; a needle that survives is not edited.
   - delegation_surfaces_state_one_worker_per_piece, gate_doctrine_agrees_on_every_surface, dispute_doctrine_waits_once_for_filing_and_verdict, contract_replacement_lists_no_ids, acceptance_doctrine_scopes_standard_stages_and_gives_three_ecosystems, logic_probe_runs_beside_the_first_review_round: assert no worker-table, Tier-cell or contract-session needle. Leave them; run the file and report any failure with the needle.
   Run `cargo test --manifest-path loom/Cargo.toml --lib tail_shape_doctrine_contract_tests` before and after. A failure caused by text outside this list goes in the report with the surface owner.
Plan 2 added `verification_core_doctrine_contract_tests.rs` (same directory), which reads the orchestration skill, the template, the preamble, README, the plan-writer skill and v2-contracts.md. It is not in your owned list and needs no edit: at d1f0d20c6 none of its pinned phrases stands in a sentence a row of w1 to w5 replaces, and none of its retired phrases is in a replacement text. The nearest pairs, to look at first when it fails: plan-writer `SKILL.md` lines 301 and 307 (row 18 edits line 300), `v2-contracts.md` lines 133 and 143, `sandbox.md` lines 132 and 133, README lines 1235, 1272 and 1546. The module-scope run covers it; report a failure with the needle.
6b. `v2_section_tests.rs`: add `an_unfrozen_stage_is_told_its_writer_works_beside_it` in the manner of its neighbours: a version 2 standard stage with two contracts and no freeze record renders `## Contracts`, both contract ids with their files and scenarios, `works beside you`, `do not wait for the writer`, `loom stage contracts show` and no `## Frozen Contracts`; the same stage with a freeze record renders `## Frozen Contracts` and no `## Contracts` heading line; a version 1 stage and a stage without contracts render neither. `unfrozen_stage_renders_no_frozen_contracts_block` stays as it is. Rejects a stage session that starts before the freeze and is told nothing about its contracts.
7. Other tests named by the text workers' reports (w1 to w5 "Sentences made false elsewhere"): edit each owned test file whose needle the report names, to the new wording. A test file outside your list goes in your report.
8. Sweep (below), then the scoped commands.

## Sweep (final, before the report)

Two checks that guard plan 1's text, before the retired-phrase sweep of this stage:

- Plan 1's first doctrine contract (the test `plan_writer_surfaces_state_the_shape_and_worker_rules` in plan 1's doctrine contract file under `loom/src/orchestrator/signals/`, if that file exists at the stage base) lists phrases it retired from the plan-writer surfaces. Read the list from the test, and search each phrase with `rg -F` over `skills/loom-plan-writer/SKILL.md` and its `references/` after w1-skill, w2-refs-plan and w3-refs-rest returned. A hit is a text of this stage that brought a retired phrase back: report the file, the phrase and the worker that owns the file; edit no surface text yourself.
- `loom/src/orchestrator/signals/tests_doctrine_blocks.rs` pins blocks that several surfaces copy byte for byte (the Rule 7 block of the orchestration skill among them). No row of this stage edits inside such a block, and you do not own that file: run its tests (`cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine`) and report a failure with the surface and the block's name.

Retired phrases of the design. Run from the repository root; every command prints nothing outside test files (the `-g` exclusions drop test files and the frozen contract file):

```bash
rg -nF \
  -e 'Every row of a worker table' \
  -e 'keeps the table clear of' \
  -e 'TABLE naming every worker' \
  -e 'Files owned | Shared context' \
  -e 'Worker-table example:' \
  -e 'Hierarchical worker table' \
  -e 'Include a file-ownership' \
  -e 'wave tables say' \
  -e 'Every row starts at haiku' \
  -e 'scan for `EXECUTION PLAN`' \
  -e 'With an `EXECUTION PLAN`' \
  -e 'is a FOUNDATION STEP' \
  -e 'assign it to a FOUNDATION' \
  -e 'beside the foundation worker' \
  -e 'FOUNDATION worker that finishes' \
  -e 'a foundation step for the' \
  -e 'a foundation step within' \
  -e 'A compile-order dependency' \
  -e 'exclusively owns every pre-existing' \
  -e 'goes to a foundation member' \
  -e 'before any implementation' \
  -e 'implementation session after' \
  -e 'The implementation session' \
  -e 'A contract session wrote' \
  -e 'contract session writes them' \
  -e 'The contract session writes' \
  -e 'starts the implementation' \
  -e 'one costs contract-session' \
  -e 'frozen before implementation' \
  -e 'separate contract session' \
  -e 'Contract session: write the' \
  -e 'merges it by regenerating' \
  -e 'conflict gets a dedicated' \
  -e 'conflict spawns a dedicated' \
  -e 'no stage owns a ledger on' \
  -e 'integration-verify   (ALWAYS' \
  -e 'after all feature stages' \
  -e 'Bookends ordered' \
  -e 'IV runs the full suite' \
  -e 'Integration-verify lists' \
  -e '### Integration Verification' \
  -e 'from every implementation' \
  skills agents CLAUDE.md.template AGENTS.md.template loom-hooks README.md loom/src/orchestrator/signals \
  -g '!*tests*' -g '!*_tests.rs'
```

A hit is a text a worker left: report file, line and phrase; the owner is the worker whose territory holds the file (skills/loom-plan-writer/SKILL.md w1; references/v2-contracts.md, plan-template.md, bookend-stages.md, verification-rules.md w2; the other references w3; the orchestration skill, template, lead-engineer agent, preamble, README w4; `loom/src/orchestrator/signals/*.rs` text constants and the two other skills w5). Do not edit them. Two phrases may stay by design and are reported when they hit, not fixed: "Every codex unit names an" (kept) and the sentences marked kept in the design (preamble exemption, BLOCK_A/D, cache.rs and blocks.rs) when they do not say every plan has integration-verify.

Also run the pinned-literal check, expecting at least one hit per phrase on the stated surface: `rg -cF 'Bundle within a tier, split across tiers.' skills/loom-plan-writer/SKILL.md`; `'A haiku brief settles four things.'`, `'gpt-6.3-astra'`, `'Route a review round'`, `'Start every unit on the floor lane.'` on the same file; `'share a design decision'` on the template, the orchestration skill, the plan-writer SKILL.md, authoring-detail.md, agents/loom-lead-engineer.md and README.md; `'waves of at most three'` on parallelization.md; `'lets the daemon complete a passing tree'` on the orchestration skill. A missing one goes in the report with its surface.

## Tests

You add no test. You change these existing tests; each keeps rejecting the wrong text:

- `worked_examples_carry_haiku_rows` rejects a parallelization.md or authoring-detail.md that keeps its worker tables beside, or instead of, the unit examples (the counts are exact).
- `plan_writer_states_the_routing_rules` rejects a SKILL.md that keeps the retired sentence and lacks the unit floor sentence.
- `template_skeleton_carries_implements_and_verifies` rejects a template whose briefs bundle or unit blocks fail `loom plan verify` in a fresh repository (a brief missing, an owner twice, a lane above the floor with no `why`).

## Checks to run

```bash
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts template_skeleton
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::exit_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::compiled_plans_doctrine_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::
rustfmt --edition 2021 --check loom/tests/routing_guidance_contracts.rs loom/tests/planning_guidance_contracts.rs loom/src/orchestrator/signals/tests_size.rs loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs loom/src/orchestrator/signals/tests_doctrine_prefixes.rs loom/src/orchestrator/signals/tests_doctrine_v2.rs loom/src/orchestrator/signals/contract_tests.rs loom/src/orchestrator/signals/tests_merge.rs loom/src/orchestrator/signals/v2_section_tests.rs
```

The module-scope run (`orchestrator::signals::`) is the widest command you run. The contract file's tests must pass; a failure there is a surface text, reported by test name and needle.

## Traps

- `rg` over `loom/src/orchestrator/signals/` matches the contract file's own absence needles: the `-g` exclusions drop it. Source: design file section 8.
- The two ceilings in `tests_size.rs` and their mirrors in `delegation_doctrine_contract_tests.rs` change together; a ceiling above the measured size is a defect (design invariants).
- The knowledge note on cross-surface doctrine (`doc/loom/knowledge/patterns/doctrine-cross-surface.md`, read at d2c60544e) states no byte figure and points at the constants in `tests_size.rs`: take every size from `wc -c` and every ceiling from the tests.
- `FROZEN_LINES` and `RELOCATIONS` in `tests_guidance_manifest.rs` pin 40 template lines. You do not own that file; a failure there means w4 edited a frozen template line: report it.
- `tests_doctrine_gate.rs` asserts `plan-template.md` never names the retired agent; w2 owns the template.
- `loom/src/orchestrator/signals/format/native_doctrine.rs` (production text) still says "file-ownership table as any Claude subagents"; it is in no worker's territory of this stage: report it for plan 5.
- A test file needs no length cap; a production file stays under 400 lines.
- No path of another plan's brief or settled-decisions file goes into any file you edit.

## Planned edits of existing tests

| Test | File | Change |
| --- | --- | --- |
| `worked_examples_carry_haiku_rows` | `loom/tests/routing_guidance_contracts.rs` | replace the two `assert_tables_carry_haiku` calls (Tier table parser deleted with `tier_columns`, `table_cells`, `is_separator`) by `assert_eq!` on `haiku_unit_blocks` for parallelization.md (P, expected 1) and authoring-detail.md (A, expected 2), numbers from w3-refs-rest; the `Spawn ONE` part stays |
| `plan_writer_states_the_routing_rules` | `loom/tests/routing_guidance_contracts.rs` | needle `"Tier every row downward."` becomes `"Start every unit on the floor lane."` |
| `template_skeleton_carries_implements_and_verifies` | `loom/tests/planning_guidance_contracts.rs` | plan path `PLAN-tpl.md` becomes `PLAN-feature-a.md`; an empty file is written at every `brief:` path of the block before verify; at least two brief paths asserted |
| `claude_md_template_stays_within_its_ceiling` (the test that compares `CLAUDE_MD_TEMPLATE.len()`; find its name with `rg -n 'CLAUDE_MD_TEMPLATE_MAX_BYTES' loom/src/orchestrator/signals/tests_size.rs`) | `loom/src/orchestrator/signals/tests_size.rs` | `CLAUDE_MD_TEMPLATE_MAX_BYTES` set to the measured `wc -c CLAUDE.md.template` |
| orchestration skill size test (same search, `ORCHESTRATION_SKILL_MAX_BYTES`) | `loom/src/orchestrator/signals/tests_size.rs` | `ORCHESTRATION_SKILL_MAX_BYTES` set to the measured `wc -c skills/loom-orchestration/SKILL.md` |
| the template and orchestration cap assertions (`CLAUDE_MD_TEMPLATE_CAP`, `ORCHESTRATION_SKILL_CAP` users) | `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` | both caps set to the same two measured sizes |
| `floor_lanes_name_luna_and_helium_with_a_stated_reason` (only if the file exists) | `loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs` | the `(why: <reason>)` needle on the plan-writer skill becomes `above the floor` with a non-empty `why`; other surfaces unchanged |
| `plan_writer_surfaces_state_the_shape_and_worker_rules` (only if the file exists) | same | needles that read a sentence w1 or w3 removed become the unit wording; surviving needles untouched |
| the six other plan 1 contracts | same | no worker-table, Tier-cell or contract-session needle: unchanged unless a run fails on text the text workers reported |
| any test found by the Step 1 search or reported by w1 to w5 | its file, if owned | the needle becomes the new wording; the phrase search over tests prints nothing at the end |

Unchanged on purpose (they read pinned text that survives): `the_lead_rule_agrees_on_every_surface` (`share a design decision`), the `waves of at most three` assertion, `tests_doctrine_v2.rs` (daemon completion sentence on the orchestration skill, `loom project detect`, heading `5. What completion enforces in v2`, bookend dimensions), `tests_doctrine_prefixes.rs` (integration-verify override literals; they break only if w4 or w5 reworded them, then edit to the new wording), `contract_tests.rs` (`Implement nothing`, `must fail now`, rules 6 to 8), `tests_merge.rs` and `v2_section_tests.rs` (edit only a needle that quotes a sentence w5 reworded).

## Report back

Files changed; the two haiku counts measured and reported by w3; the three measured sizes and old ceilings; whether the template test needed the commit; whether the plan 1 contract file exists and which of its needles changed; sweep output (empty, or each hit with its owner); pinned literals missing; each failing test of the frozen contract file with surface and needle; the `native_doctrine.rs` sentence for plan 5; every name that moved against the code map.

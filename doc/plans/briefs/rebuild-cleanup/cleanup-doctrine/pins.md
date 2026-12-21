Read doc/plans/briefs/rebuild-cleanup/common.md first.

# cleanup-doctrine / pins

## Header

| Field | Value |
| --- | --- |
| Plan | `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` |
| Stage | `cleanup-doctrine` |
| Worker | `pins` |
| Lane | codex sol, effort high; common.md rule 15 binds you (why: it converges failing pins against four evidence files and decides the rows marked "read at stage time") |
| Runs | last: after `template`, `orchestration-skill`, `surfaces`, `signal-text` and then `ceilings` have returned |
| Estimate | about 30 minutes; worker `ceilings` takes the start sizes, the size constants of `tests_size.rs` and `exit_doctrine_contract_tests.rs`, and the command minimums |

Files owned. Every row of the pin map names its file; edit a file only when a row or a failing test requires it.

```text
loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
loom/src/orchestrator/signals/allocation_contract_tests.rs
loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
loom/src/orchestrator/signals/tests_commit_timing.rs
loom/src/orchestrator/signals/tests_guidance_manifest.rs
loom/src/orchestrator/signals/tests_doctrine_prefixes.rs
loom/src/orchestrator/signals/tests_doctrine_blocks.rs
loom/src/orchestrator/signals/tests_doctrine_waiting.rs
loom/src/orchestrator/signals/tests_doctrine_v2.rs
loom/src/orchestrator/signals/tests_doctrine_gate.rs
loom/src/orchestrator/signals/tests_doctrine.rs
loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs
loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs
loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs
loom/src/orchestrator/signals/routing_signal_contract_tests.rs
loom/src/orchestrator/signals/test_prose.rs
loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs
loom/src/orchestrator/signals/logic_review_contract_tests.rs
loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs
loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs
loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
loom/src/codex/limits_contract_tests.rs
loom/src/planning/guidance/exploration_contract_tests.rs
loom/tests/routing_guidance_contracts.rs
loom/tests/software_developer_contracts.rs
loom/tests/token_optimization_contracts.rs
doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt
doc/evidence/execution-rebuild/cleanup/pins.md
```

The rule behind the list: you own the doctrine pin tests, the test files that read a template, a skill, an agent body or the preamble (at the stage base: `rg -l 'test_prose|include_str!' loom/src/orchestrator/signals`, test files only), the retired-phrase ledger and `tests_doctrine/`, except the three files of `ceilings` and the frozen contract file. Every other file under `loom/src/orchestrator/signals/`, the tests of signal code included, is `signal-text`'s: a "Pins to follow" line of `signal-text.md` names what you change, and a failing test in a file of `signal-text` goes under "Outside my files".

Read only: `loom/src/orchestrator/signals/tests_size.rs`, `exit_doctrine_contract_tests.rs` and `tests_doctrine_commands.rs` (worker `ceilings`), `loom/src/orchestrator/signals/worker_core_contract_tests.rs` (the stage's frozen contracts; they must pass when you finish, and you never edit them), `loom/src/assets/mod.rs`, `loom/src/assets/tests.rs`, `loom/src/assets/tests/doctrine.rs`, `loom/tests/signal_replay/report.rs`, the hook shell tests under `loom-hooks/tests/`, and every non-test file. A pin on a file outside this list that fails goes under "Outside my files" in your evidence file.

Plan 1's file `tail_shape_doctrine_contract_tests.rs` and the contract files of plans 2 to 4 do not exist at 3d7d3271f. Find them at the stage base: `rg -l 'CLAUDE_MD_TEMPLATE|ORCHESTRATION_SKILL' loom/src/orchestrator/signals`.

## Start

1. Read the evidence files `template.md`, `orchestration-skill.md`, `surfaces.md` and `signal-text.md` in `doc/evidence/execution-rebuild/cleanup/`. A missing file means that worker has not returned: stop and report.
2. Read each test file of the pin map again at the stage base. Line numbers and wording here were read at 3d7d3271f; plans 1 to 4 and the four text workers change them. Anchor on the test function name, the constant name and the needle.
3. Build the failing list: `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals:: > "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/pins-start.log" 2>&1; echo "exit=$?"`, then `rg -n -m 40 -M 300 '^test .* FAILED|panicked at' <log>`. Every failure is a pin that follows moved or deleted text, a ceiling, or a bug in a text worker's edit. A failure you cannot place under one of those three goes under "Outside my files".

## Rule for every pin row

| The sentence the needle sits in | Instruction |
| --- | --- |
| stays in the template | the assertion stays |
| leaves to a home named in common.md T2 | assert the needle in the home file; delete the assertion on the template |
| is deleted | delete the assertion; add the sentence's sentinel to the retired strings |

Two limits on the rule:

- A sentence that also stays in a kept surface (a stable prefix, a hook) is not deleted. Its assertion on the template goes; its sentinel never enters the retired list, because "no string that a kept sentence also contains" (common.md, Evidence files).
- A needle asserted in a home must be a string the home file carries on one line. Run `rg -n -F '<needle>' <home file>` before you write the assertion. Prose wrapped across lines is matched only after `collapse_whitespace`; a test that uses a raw `contains` needs a one-line needle.

Mark in your evidence file each row you decided: its test, the needle, the home or "deleted", the evidence-file line that decided it.

## Pin map: `CLAUDE.md.template`

Sections are the headings of the template at 3d7d3271f. "certain" means common.md T1 or T2 decides the row. "read at stage time" means the answer is in the `template` worker's evidence file (`Moved` or `Deleted` rows).

| # | Test file :: function | Needle or constant | Template section | Instruction after the move | Mark |
| --- | --- | --- | --- | --- | --- |
| 1 | tests_size.rs :: claude_md_template_stays_under_its_size_ceiling | `CLAUDE_MD_TEMPLATE_MAX_BYTES` | whole file | set to the measured size ("Ceilings") | certain |
| 2 | delegation_doctrine_contract_tests.rs :: byte_caps_hold | `CLAUDE_MD_TEMPLATE_CAP` | whole file | same value as row 1 | certain |
| 3 | delegation_doctrine_contract_tests.rs :: byte_caps_hold | "never sweeps the codebase itself" | Rule 7, Explore row | delete the template assertion; the skill's Session start carries it (`session_start_doctrine_contract_tests.rs` pins it) | certain |
| 4 | delegation_doctrine_contract_tests.rs :: the_lead_rule_agrees_on_every_surface | "share a design decision" | Rule 7, lead row | remove the `CLAUDE.md.template` tuple from `surfaces`; the skill tuple stays | certain |
| 5 | allocation_contract_tests.rs :: routing_surfaces_name_the_lead_engineer | `loom-lead-engineer`; the lead table row | Rule 7 | remove the template tuple; delete the row assertion, or point it at the skill's row if `orchestration-skill.md` says the skill carries a table row | certain (tuple), read at stage time (row) |
| 6 | agy_doctrine_contract_tests.rs :: doctrine_names_the_agy_lane | the three `AGY_MODEL_*` values; `loom subagents start --provider codex\|agy` | Rule 7, native worker row | delete both template assertions; the skill assertions beside them stay; remove the `CLAUDE_MD_TEMPLATE` import if nothing else uses it | certain |
| 7 | tests_commit_timing.rs :: commit_timing_doctrine_present_in_all_stable_prefixes | "Exception: commit before filing a block or dispute…" | Rule 4 | assert it on `ORCHESTRATION_SKILL` (collapsed) when the skill carries the sentence; otherwise delete the line, the prefix assertion in the same loop covers it | read at stage time |
| 8 | tests_commit_timing.rs :: commit_timing_sentinels_agree_with_claude_md_template | "ONLY as the final step of the stage"; "never mid-stage"; "When to commit"; exactly-once count of "commits happen ONLY as the final step" | Rule 4 | rename the test to name the skill; assert each needle on the skill as the skill words it, with the count equal to 1 on the skill | read at stage time |
| 9 | tests_commit_timing.rs :: commit_command_doctrine_is_on_every_surface | "loom stage commit", "--wait 90" | Rule 4 | drop the `surfaces.push` of the template; prefixes and skill stay | certain |
| 10 | tests_commit_timing.rs :: retired_session_commit_wording_is_gone | three retired commit phrases | every rule | stays (absence) | certain |
| 11 | tests_doctrine_gate.rs :: no_gate_surface_names_the_retired_agent | retired agent name (absence) | every rule | stays | certain |
| 12 | tests_doctrine.rs :: guidance_surfaces, tests_doctrine/verify_guidance.rs :: no_guidance_surface_still_tells_a_subagent_to_verify | `RETIRED_PHRASES` (absence on the template, skill, plan-writer, preamble, every agent, four prefixes) | every rule | stays; the stage's retired phrases join the ledger ("Retired-phrase ledger") | certain |
| 13 | tests_doctrine_prefixes.rs :: knowledge_consumption_contract_agrees_with_claude_md_template | byte equality of KNOWLEDGE-FIRST with `KNOWLEDGE_CONSUMPTION_CONTRACT` | KNOWLEDGE-FIRST | stays, unedited: T1 keeps the section byte for byte ("Knowledge-first pin") | certain |
| 14 | retrieval_guidance_contract_tests.rs :: knowledge_first_says_what_each_lookup_stands_in_for | "`--find-all` for a repository-wide search for a definition" | KNOWLEDGE-FIRST | stays: the section is unchanged | certain |
| 15 | retrieval_guidance_contract_tests.rs :: rule_8_routes_definition_searches_to_the_graph | row with "for a definition or its callers" and `loom map --find-all` | Rule 8 table | stays: Rule 8 is unchanged under its heading `### 8. NATIVE TOOLS AND CODE FORMATTING` | certain |
| 16 | codex/limits_contract_tests.rs :: codex_deadline_has_one_source | the Rule 7 table row containing `--model <tier>` with "1500 s deadline" | Rule 7, native worker row | delete the template half (`template`, `row`, its assertion); the skill half stays | certain |
| 17 | assets/mod.rs :: templates_have_expected_contents_and_size (read only) | `starts_with("# CLAUDE.md - BINDING RULES")` | line 1 | stays; T1 keeps the first line. `assets/tests.rs::first_distinctive_line` takes the first line over 15 characters | certain |
| 18 | tests_doctrine_commands.rs :: template_commands_resolve | minimum 20 over both templates | whole file | set to the measured count ("Command minimums") | certain |
| 19 | tests_guidance_manifest.rs :: every_frozen_template_line_survives_or_is_relocated and the RELOCATIONS homed on `TEMPLATE_HOME` | see "Frozen-line manifest" | various | per line | certain / read at stage time |
| 20 | tail_shape_doctrine_contract_tests.rs, contract 1 (plan_writer_surfaces_state_the_shape_and_worker_rules) | "A skeleton stage of a plan is the one exception" | Rule 2 | stays: T1 keeps rule 2 whole under its heading | certain |
| 21 | same file, contract 2 | "one worker per independent piece" required on the template | Rule 6 or 7 | delete the template half; the skill half stays | certain |
| 22 | same file, contract 3 | "gpt-6-luna for mechanical work only"; "when the lower tiers fail or on explicit request" required on the template | Rule 7 | delete the template half; the skill half stays | certain |
| 23 | same file, contract 5 | "reports a refused filing with the command to rerun" required on the template | Rule 13 or Rule 4 | delete the template half; the skill and prefix halves stay | certain |
| 24 | same file, contracts 2 to 5, retired lists that include the template | absence | every rule | stay | certain |
| 25 | contract files of plans 2 to 4 (plan 4: `native_units_doctrine_contract_tests.rs` requires seven phrases on the template, all in rules 6 and 7, which leave: assert each on the orchestration skill and delete the template half; its absence of `--model <tier>` on the template stays; plan 3: `compiled_plans_doctrine_contract_tests.rs`, seven contracts, each a needle on a skill or signal surface and the absence of a retired phrase, none on the template; plan 2: `verification_core_doctrine_contract_tests.rs`, seven contracts: contract `worker-test-runs-use-loom-test-on-every-surface` requires `loom test -- <command>` on the template in rule 5, which leaves: remove the template from that contract's list of surfaces for the needle and keep every other surface and the absence of `test their code and module` on the template; its other needles sit on the preamble block, the orchestration skill and the signal's Review Gate section and stay unless a unit moved the sentence) | each `CLAUDE_MD_TEMPLATE` use; each skill or signal needle whose sentence a unit of this stage deleted or moved | | apply the rule above row by row; list each in the evidence file | read at stage time |
| 26 | tail_shape_doctrine_contract_tests.rs, contract 3 (floor lanes), the halves that read other surfaces | in the plan-writer skill: `codex luna`, `agy helium`, `(why: <reason>)`; in the plan-writer skill, the orchestration skill and references/codex-implementers.md: `luna, terra, sol, astra` and `one rung up` | not the template: Tier text and ladder text of those surfaces | a needle whose sentence `surfaces.md` or `orchestration-skill.md` (evidence files) lists as deleted leaves the test with the sentence, and its sentinel joins the retired strings; a needle whose sentence stays is asserted where the sentence now is | read at stage time |
| 27 | same file, contracts 1 and 7, the halves that read the plan-writer skill and references/verification-rules.md | the shape rule, the worker rule, `skeleton stage`, `dependency_why`, the scoped-acceptance sentences and the commands in three ecosystems | not the template: plan-author guidance | stay: guidance on how to write a plan is no class K5 member unless its construct is gone from the plan format (common.md, class K5); where `surfaces.md` deleted one, apply the rule of row 26 | read at stage time |

Contracts 4, 6, 7 and 8 of plan 1 read no template needle. Check the file anyway: `rg -n 'CLAUDE_MD_TEMPLATE' loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs`.

## Pin map: the orchestration skill

The skill keeps its heading anchors: the plan-writer links `../loom-orchestration/SKILL.md#rule-7--model-allocation`, and `tests_doctrine.rs::block_b_agrees_across_every_surface` pins that link. If `orchestration-skill.md` renames a heading, the link and the test change together; the plan-writer file is `surfaces`' and goes under "Outside my files".

| Test file :: function | Needle or constant | Instruction |
| --- | --- | --- |
| tests_size.rs :: orchestration_skill_stays_under_its_size_ceiling | `ORCHESTRATION_SKILL_MAX_BYTES` | measured size ("Ceilings"); certain |
| delegation_doctrine_contract_tests.rs :: byte_caps_hold | `ORCHESTRATION_SKILL_CAP`, `LEAD_RULE` in the skill | same value as above; the skill assertion stays; certain |
| delegation_doctrine_contract_tests.rs :: a_lead_delegates_its_reading | the fenced block opening "COORDINATOR ROLE"; `name = tier` pairs | stays (outside-a-daemon delegation stays under T2); read at stage time |
| allocation_contract_tests.rs :: orchestration_skill_names_opus_at_medium_effort | "OPUS (loom-senior-software-engineer, effort medium)"; `effort: xhigh` absent | stays unless `orchestration-skill.md` rewrote the Rule 7 block; then copy the new words from the skill |
| agy_doctrine_contract_tests.rs :: doctrine_names_the_agy_lane | models, `--worker agy:<unit-id>` | stays while the skill carries both; read at stage time |
| tests_doctrine.rs :: block_b_agrees_across_every_surface, block_b_names_codex_sol, block_b_names_codex_astra | `BLOCK_B` in tests_doctrine_blocks.rs, the codex constants | `BLOCK_B` is the skill's text byte for byte. After the K5 edit, replace the literal with the skill's block, copied from the skill. Keep the three codex constants and the effort literal inside it, or delete the assertion of a constant whose sentence the evidence file lists as deleted |
| exploration_doctrine_contract_tests.rs :: codex_may_take_bounded_exploration_and_debugging_stays_with_claude | phrases inside `BLOCK_B` and the skill | follows `BLOCK_B` |
| tests_doctrine_waiting.rs :: block_c_lives_in_the_orchestration_skill, block_c_names_the_foreground_default_and_the_handback, block_c_absent_from_every_stable_prefix | `BLOCK_C` | follows the skill byte for byte; read at stage time |
| tests_doctrine_v2.rs :: block_e_agrees_across_every_surface | `BLOCK_E`, "ONE fix worker before ONE re-review on the follow-up model", `models.code_reviewer_followup_model` | `BLOCK_E` is carried by the skill and by the review gate of `v2_section_review.rs` (`signal-text`); both must agree. If they differ, stop and report; do not edit either |
| tests_doctrine_v2.rs :: verdict_completion_doctrine_agrees_across_every_surface | "lets the daemon complete a passing tree" | read at stage time |
| tests_doctrine_gate.rs :: gate_block_and_orchestration_skill_state_the_check_flow, signal_and_skill_forbid_a_check_before_completion, orchestrator_pastes_the_acceptance_criteria_into_the_reviewer_brief, orchestration_review_loop_names_the_reviewer_model_key | "loom check", "--criterion", the no-check sentence, the reviewer-brief sentence, `models.code_reviewer_model` | each needle is asserted where its sentence lives now; a sentence in class K5 is deleted with its assertion; read at stage time |
| tests_commit_timing.rs | rows 7 to 9 above | see rows 7 to 9 |
| session_start_doctrine_contract_tests.rs :: session_start_names_knowledge_the_graph_and_delegation | nine `REQUIRED` phrases of `## Session start` | stays while the heading stays; delete a phrase only when the evidence file lists its sentence as deleted; read at stage time |
| codex/limits_contract_tests.rs | "1500 s deadline" on the skill | stays; certain |
| tail_shape_doctrine_contract_tests.rs, contracts 2 to 6 and 8 | skill needles | stay unless `orchestration-skill.md` deleted the sentence as K5; then delete the needle and add the sentinel to the retired strings |

## Pin map: `AGENTS.md.template`, the preamble, the agents

| Surface | Test file :: function | Needle or constant | Instruction |
| --- | --- | --- | --- |
| `AGENTS.md.template` | assets/mod.rs :: templates_have_expected_contents_and_size | `AGENTS_MD_TEMPLATE_MAX_BYTES` 12,288 (the Codex project-doc budget) | unchanged; T7 forbids growth and `start-sizes.txt` records the size; certain |
| `AGENTS.md.template` | tests_doctrine_commands.rs :: template_commands_resolve | counted with the Claude template | row 18 |
| preamble | tests_doctrine.rs :: block_a_agrees_across_every_surface, block_d_agrees_across_every_surface | `BLOCK_A`, `BLOCK_D` byte for byte | the preamble keeps both. They are also pinned on the stable prefix (`signal-text`) and `SUBAGENT_VERIFY_MESSAGE` (a code file outside this stage). A change to either block is forbidden; if `template.md` shows one, stop and report; certain |
| preamble | tests_doctrine_prefixes.rs :: subagent_preamble_routes_iv_full_runs_through_loom_check | three bullet lines | stay unless `template.md` lists a line as moved or deleted; read at stage time |
| preamble | hooks_tests.rs, reviewer_brief_guard_contracts.rs, spawn_retrieval_contracts.rs, `loom-hooks/tests/subagent-start-*.sh` | the file is installed and delivered as read | no text pin; run them ("Check") |
| preamble | commands/hook/reviewer_brief.rs :: `MAX_BRIEF_BYTES` | derived from `HOOK_SUBAGENT_PREAMBLE.len()` | no edit; a smaller preamble gives the brief more room |
| agents | allocation_contract_tests.rs, delegation_doctrine_contract_tests.rs, agy_doctrine_contract_tests.rs | lead needles ("At most 3 subagents out at once", "never sweep the codebase yourself", "Never start a native Codex or agy unit"), senior frontmatter, advisor "Spawn only `Explore`" line | stay; T7 lets an agent body change only for a K1 to K5 member; delete an assertion only when `surfaces.md` lists its sentence as deleted |
| agents | logic_review_contract_tests.rs, tests_doctrine_gate.rs (reviewer), allocation (reviewer "Frontend changes") | prober frontmatter, reviewer needles | same |
| agents | software_developer_contracts.rs, token_optimization_contracts.rs, routing_guidance_contracts.rs | developer under 2,000 bytes; `maxTurns` floor; engineer text | same |

## Ceilings

Constants at 3d7d3271f, each with its duplicate:

| Constant | File | Value | Pins |
| --- | --- | --- | --- |
| `CLAUDE_MD_TEMPLATE_MAX_BYTES` | tests_size.rs | 21_300 | template size |
| `CLAUDE_MD_TEMPLATE_CAP` | delegation_doctrine_contract_tests.rs | 21_300 | template size, duplicate |
| `ORCHESTRATION_SKILL_MAX_BYTES` | tests_size.rs | 26_550 | skill size |
| `ORCHESTRATION_SKILL_CAP` | delegation_doctrine_contract_tests.rs | 26_550 | skill size, duplicate |
| `STABLE_PREFIX_MAX_BYTES` | tests_size.rs | 8_219 | standard stable prefix |
| `STANDARD_PREFIX_CEILING` | exit_doctrine_contract_tests.rs | 8219 | standard stable prefix, duplicate |
| `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` | tests_size.rs | 9_705 | stable plus semi-stable floor |
| `AGENTS_MD_TEMPLATE_MAX_BYTES` | assets/mod.rs | 12_288 | not edited |

Procedure, after the four text workers returned and before any other edit of a size-bearing file:

1. Record the stage-base sizes first: `git cat-file -s HEAD:CLAUDE.md.template`, `git cat-file -s HEAD:skills/loom-orchestration/SKILL.md`. HEAD is the stage base because no worker commits. If `git diff --quiet HEAD -- CLAUDE.md.template` exits 0 while `template.md` reports an edit, HEAD is not the base: stop.
2. Measure: `wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md`.
3. Template: the size must be smaller than at the stage base (step 1). No other bound exists (common.md T1). If it is not smaller, stop and report; do not raise a ceiling, do not trim the template (not your file).
4. Skill and sum: the template and the directory `skills/loom-orchestration/` together must be smaller than at the stage base (T5): `git ls-tree -r -l HEAD -- CLAUDE.md.template skills/loom-orchestration` summed against `wc -c` of the same files now. The skill alone may be larger than at the stage base only by sentences the template worker's evidence file lists as received. A larger sum, or growth no received sentence explains, is no ceiling to set: stop and report; the `orchestration-skill` worker trims.
5. Set `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `CLAUDE_MD_TEMPLATE_CAP` to the template's measured byte count, and `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` to the skill's, with Rust digit separators and no headroom (`13_259`, not a rounded figure). Change the constants and the doc comments that state "budget with headroom". Leave every `assert!` statement and message untouched, so the files raise no integrity event for the ceiling edit.
6. The prefix constants (`STABLE_PREFIX_MAX_BYTES`, `STANDARD_PREFIX_CEILING`, `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES`) stay unless a test of this group fails: a failure means the prefix grew, which is a `signal-text` overrun; report it. If `signal-text.md` says the standard prefix shrank, you may set the two prefix constants to its new size by setting both to 1, running `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size`, and reading "generate_stable_prefix() regrew to N bytes"; both constants take N.
7. Run the three modules named under "Check" for the ceilings. They pass.
8. Run the procedure again after any later edit of the template, the skill or a signal text.

`worker_core_contract_tests.rs` reads these four constants out of the two test files by name and requires each to be at least the measured size of its file and at most 64 above it. You set each to the measured size. Keep the names and the `const NAME: usize = N;` form.

## Frozen-line manifest

`tests_guidance_manifest.rs` holds two tables.

- `FROZEN_LINES`: whole template lines (hard-stop rows, `###` headings, the Rule 12 steps, the Rule 14 bullets). `every_frozen_template_line_survives_or_is_relocated` fails for a frozen line that is neither a line of the template (`template.lines().any(|l| l == line)`) nor the `frozen` field of a `Relocation`.
- `RELOCATIONS`: `Relocation { item, frozen, home, needle }`. `every_relocated_item_is_carried_by_its_home` fails when `home_text(home)` lacks `needle`. Homes: `TEMPLATE_HOME`, `POST_TOOL_USE_HOME`, `SESSION_START_HOME`, `PREFIX_HOME` (the standard stable prefix).
- `frozen_list_counts_the_base_template_shape` asserts `FROZEN_LINES.len() == 40` and 21 lines starting `###`.

Procedure:

1. Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_guidance_manifest`. The failure message "template lines deleted without a recorded home" lists every frozen line the template lost. A second failure lists relocations whose home lost the needle.
2. For each listed line, find it in `template.md`:
   - Reworded in place and still in the template: replace the `FROZEN_LINES` entry by the new line, copied from the template.
   - Moved to a home: add a `Relocation` with `frozen: Some(<the old line, unchanged>)`, a short `item`, the `home` and a one-line `needle` the home carries. A new home needs a const (`SKILL_HOME = "skills/loom-orchestration/SKILL.md"`, `PREAMBLE_HOME = "loom-hooks/_subagent-preamble.txt"`, `DISTILL_HOME = "commands/distill.md"` for the Rule 12 steps, read with `include_str!` when `test_prose` exports no constant for it), a `home_text` arm (`ORCHESTRATION_SKILL` from `test_prose`, `HOOK_SUBAGENT_PREAMBLE` from `crate::fs::permissions::constants`) and the matching import. A needle occurs in its home only: check `rg -c -F '<needle>' CLAUDE.md.template skills/loom-orchestration/SKILL.md loom-hooks/_subagent-preamble.txt`; a needle also present in the template passes after the home loses it.
   - Deleted (class K1 to K5): remove the entry from `FROZEN_LINES` and from any `Relocation` that names it, and add its sentinel to the retired strings. The module doc says "relocated and never deleted"; rewrite that sentence to "relocated, or deleted when the plan retires it".
3. A frozen line that stays unchanged needs no edit. T1 leaves the hard-stop rows, the headings of rules 1 to 3b and 8 to 19 and the Rule 14 bullets as they are. The headings of rules 4, 5, 6 and 7, the frozen lines inside those rules and the Rule 12 steps need a decision, and the new heading `### 4-7. COMMIT, SUBAGENTS, MODEL CHOICE` joins `FROZEN_LINES`.
4. The rows of `RELOCATIONS` for Rule 3, 3b (hooks) and R2, R3, R11 (stable prefix) stay while the hook and the prefix carry the needle. A prefix needle that `signal-text` rewrote changes to the new words, copied from `generate_stable_prefix()`. R4 ("one commit per concern"), R5 (`_subagent-preamble.txt`), R10 ("Fable-tier work has no pinned agent type") and R1 ("**Loom plans:** only on explicit request") have `TEMPLATE_HOME`. R1 stays: rule 1 is unchanged. R4 and R10 re-home to the skill (T2, Rules 4 and 7). R5 re-homes to the skill sentence that names the preamble file, or its `item` is deleted by the rule above.
5. Set the two numbers of `frozen_list_counts_the_base_template_shape` to the new `FROZEN_LINES.len()` and heading count: set them to 0, run the module, read "left: N", write N. Rename the test if "base template shape" no longer reads true.
6. `a_deleted_frozen_heading_fails_the_manifest_check` and `the_writing_style_heading_is_still_mandatory` replace a literal heading of the template and expect it missing. Each heading they name must still be a whole line of the template and an entry of `FROZEN_LINES` (and in no `Relocation.frozen`). T1 keeps both headings. A test that names the heading of rule 4, 5, 6 or 7 is pointed at a heading that stays. Do not delete the test: it proves the check can fail.
7. `a_removed_skill_instruction_home_fails_the_relocation_check` replaces "LOST WORK" in the prefix and expects one miss. If `signal-text` changed that sentence, pick a needle of a relocation that still exists and expect the same one miss.

## Command minimums

`tests_doctrine_commands.rs` has four groups, each `assert_group(label, files, hooks, minimum)` with `checked >= minimum`:

| Test | Surface it counts | Minimum at 3d7d3271f | Action |
| --- | --- | --- | --- |
| template_commands_resolve | `CLAUDE.md.template` and `AGENTS.md.template` together | 20 | set to the measured count |
| slash_command_commands_resolve | `commands/*.md` | 5 | set to the measured count |
| skill_commands_resolve | every `.md` under `skills/loom-*` | 150 | set to the measured count |
| hook_commands_resolve | top-level `loom-hooks/*.sh` | 10 | leave; `integration-verify` may delete a hook arm after you, and a floor equal to your worktree's count would then fail |

Measure without guessing: `assert_group` prints `eprintln!("{label}: checked {checked}")` on every run, passing or failing. Run

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands -- --nocapture > "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/pins-commands.log" 2>&1; echo "exit=$?"
rg -N 'checked [0-9]+' "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/pins-commands.log"
```

and write each count into the matching `minimum` argument. Measure after the wave and after any later doctrine edit. A count lower than the base minimum is expected: the template and the skill shrink. The tests that fail on a count below the minimum print the same number in "checked N invocations, expected at least M".

## Knowledge-first pin

`tests_doctrine_prefixes.rs::knowledge_consumption_contract_agrees_with_claude_md_template` slices the template between `## KNOWLEDGE-FIRST` and the next `\n---` and compares it with `KNOWLEDGE_CONSUMPTION_CONTRACT` byte for byte. T1 keeps the section byte for byte and `signal-text` keeps the constant, so the test stays as it is.

If it fails, a text worker changed one side. Report which: `git diff HEAD -- CLAUDE.md.template` for the section, `git diff HEAD -- loom/src/orchestrator/signals/cache/blocks.rs` for the constant. Edit neither file and do not loosen the test.

## Retired-phrase ledger

`RETIRED_PHRASES` (`tests_doctrine_blocks.rs`) is a `&[&str]` of `concat!("<half>", "<half>")` entries, each split inside the phrase and away from a word boundary, so no entry holds a phrase as one literal. `guidance_surfaces()` (`tests_doctrine.rs`) gathers the template, plan-writer skill, orchestration skill, preamble and every `agents/*.md`, read at run time; `verify_guidance.rs` adds the four stable prefixes and fails when any surface `contains` a phrase on one raw line. A phrase wrapped over two lines in a surface is not caught, so every retired string must be a one-line string.

An `rg -F -f doctrine.retired.txt loom/src` does not hit the ledger: the halves never join in the source text, and the comments above the entries describe a phrase without quoting it. Keep that true: never quote a retired phrase whole in a comment. If the integration-verify search hits `tests_doctrine_blocks.rs`, a split failed; repair the split. The exclusion, only if a whole-string entry cannot be avoided: `--glob '!loom/src/orchestrator/signals/tests_doctrine_blocks.rs'`. Two other files hold whole template or skill sentences and hit when a retired string is a substring of them: `tests_guidance_manifest.rs` (`FROZEN_LINES`, `RULE_14_VERBOSE_BULLET`) and the `BLOCK_*` literals. Both change with the sentence (rules above); neither is excluded.

Procedure:

1. Collect the "Retired strings" block of each of the four evidence files. Merge, drop duplicates.
2. Keep a string only if it meets the list rules of common.md (Evidence files): one line; at least 12 characters, or a path with a directory part; a flag only as the whole pair `loom <command path> --flag`, never bare; a sentinel shorter than 12 characters only as the longer sentence it came from; and no kept sentence contains it. Test each: `rg -n -F -e '<string>' CLAUDE.md.template AGENTS.md.template skills agents commands loom-hooks loom/src loom/tests README.md`. A hit in a surface a text worker owns means that worker left the sentence in place: list it under "Outside my files". A hit in a test of your files is yours: fix the test. A hit in a stable prefix or a hook the prefix keeps means the sentence is kept; drop the string.
3. Write the kept strings to `doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt`, one per line, no blank line, no trailing space, the last line ended by one newline. A blank line is an empty pattern for `rg -F -f` and matches every line of every file. When no string is kept the file has zero bytes, which matches nothing.
4. Add each string to `RETIRED_PHRASES` as `concat!("<first half>", "<second half>")`, grouped under one comment that states why they retired ("sentences the daemon owns after plans 1 to 4", "retired with the orchestration rules of the template"). Escape `"` and `\` inside a half. Both halves are non-empty.
5. The ledger scans raw text. For each new entry confirm the surface that used to carry it now holds none: `rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g '!skills/loom-plan-writer/references/converting-worker-tables.md' CLAUDE.md.template AGENTS.md.template skills agents commands loom-hooks loom/src/orchestrator/signals README.md` prints nothing. This is the integration-verify search; run it as written. Its one exclusion is the reference file of plan 3's migration skill text, which names worker tables on purpose (common.md, rule 6). `guidance_surfaces()` does not read that file, so the ledger test is not affected; a retired string that the row for that file in the plan-writer skill's reference table contains is dropped from the list.
6. Retired strings of plan 1 sit in `tail_shape_doctrine_contract_tests.rs`, built with `concat!` too. Leave them; they stay red-proof for plan 1.

## Start sizes

Write `doc/evidence/execution-rebuild/cleanup/start-sizes.txt` from the stage base's tree, before any other edit of this worker, with `HEAD` as the base (no worker commits). One line per name, `name bytes`, a single space, no header, no blank line, names without spaces, sorted by name:

```bash
out=doc/evidence/execution-rebuild/cleanup/start-sizes.txt
{
  echo "skills/loom-orchestration $(( $(git ls-tree -r -l HEAD -- skills/loom-orchestration | cut -f1 | tr -s ' ' | cut -d' ' -f4 | paste -sd+) ))"
  echo "loom-hooks/*.sh $(( $(git ls-tree -l HEAD -- loom-hooks/ | rg -N '[.]sh$' | cut -f1 | tr -s ' ' | cut -d' ' -f4 | paste -sd+) ))"
  for f in CLAUDE.md.template AGENTS.md.template loom-hooks/_subagent-preamble.txt skills/loom-orchestration/SKILL.md $(git ls-tree --name-only HEAD agents/); do
    echo "$f $(git cat-file -s HEAD:$f)"
  done
} | sort > "$out"
```

Read it back as `while read -r name bytes; do ...; done < start-sizes.txt`. At 30ecfcef1 the values are `skills/loom-orchestration 33630`, `loom-hooks/*.sh 374291`, `CLAUDE.md.template 21276`, `AGENTS.md.template 9162`, `loom-hooks/_subagent-preamble.txt 3770`, `skills/loom-orchestration/SKILL.md 26515` and seven `agents/*.md` lines; the stage base differs, so the file holds what the commands print. Check that the line count equals 6 plus the number of `agents/*.md` files, and that every `bytes` field is a number.

## Integrity events

Completion compares test files with the base and raises an event for each test file that lost or changed an assertion statement ("Test integrity" in `skills/loom-orchestration/SKILL.md`). Editing a constant, a literal, a comment or a function call that is no assertion raises none. Expected TI-edit, from rows that delete or rewrite an `assert!`:

```text
loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs   (rows 3, 4)
loom/src/orchestrator/signals/allocation_contract_tests.rs            (row 5)
loom/src/orchestrator/signals/tests_commit_timing.rs                  (rows 7 to 9)
loom/src/orchestrator/signals/tests_doctrine_prefixes.rs              (row 13)
loom/src/orchestrator/signals/tests_guidance_manifest.rs              (the count assertions)
loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs   (rows 21 to 23; rows 26 and 27 where a needle left with its sentence)
loom/src/codex/limits_contract_tests.rs                               (row 16)
```

Possible, by the rows marked "read at stage time": `retrieval_guidance_contract_tests.rs`, `tests_doctrine_gate.rs`, `session_start_doctrine_contract_tests.rs`, the contract files of plans 2 to 4. `agy_doctrine_contract_tests.rs` calls a helper, which the detector may not count. `tests_size.rs`, `exit_doctrine_contract_tests.rs`, `tests_doctrine_blocks.rs` and `tests_doctrine_commands.rs` change constants, literals or call arguments only. List the events `loom stage review integrity cleanup-doctrine` shows in your report; the main agent files `dispute-integrity`.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::
cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib assets::
cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_brief
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::tests::hooks_tests
cargo test --manifest-path loom/Cargo.toml --lib skill
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts --test software_developer_contracts --test token_optimization_contracts --test reviewer_brief_guard_contracts --test spawn_retrieval_contracts --test workflow_pin_contracts --test signal_replay --test planning_guidance_contracts
rustfmt --edition 2021 --check <every .rs file you edited>
```

Log each command to a file and read the failures (`> "$log" 2>&1; echo "exit=$?"`, then `rg -n -m 20 -M 300 'FAILED|panicked at' "$log"`). The first command also runs `worker_core_contract_tests`; all five of its contracts pass when you finish. Run `bash loom-hooks/tests/subagent-start-briefs.sh` and `bash loom-hooks/tests/subagent-start-ledger.sh` when `jq` exists; they read the preamble as it is.

## Traps

- Ceilings are exact: each equals the measured size of its file. No byte bound is set for the template; it is smaller than at the stage base, and the template and the orchestration skill directory together are smaller than at the stage base. A failing size test sends you to the owning worker's report; it never sends you to a higher constant (mistake: a worker cut unrelated guidance and raised ceilings to fit).
- Run the whole `orchestrator::signals::` module, never only `doctrine`: the ceiling tests do not match that filter (mistake: a skill wording fix broke `orchestration_skill_stays_under_its_size_ceiling`).
- A reflow splits a pinned literal. After you edit a literal that a test matches raw, `rg -F` it in its home.
- `BLOCK_B`, `BLOCK_C`, `BLOCK_E` and `BLOCK_F` are copied from the surface that carries them, never retyped. `BLOCK_E` lives on two surfaces owned by two workers and `BLOCK_F` on three prefixes; the test fails until they agree. Report a disagreement; do not edit a non-test file.
- Remove an import a deleted assertion orphaned (`CLAUDE_MD_TEMPLATE` in `agy_doctrine_contract_tests.rs`, `allocation_contract_tests.rs`, `tests_commit_timing.rs` where its last use goes). The gate lints with warnings as errors.
- An assertion you write or rewrite that a phrase is absent builds the phrase with `concat!`, split inside the phrase, as the ledger does. A plain literal makes the test file a hit of the retired-list search over loom's source in `integration-verify`.
- Do not delete a test to make a count pass. A test goes when its row says deleted and the evidence file says its sentence is gone.
- A sentinel in the retired list is a sentence gone from every kept surface. A sentence moved to a home is no retired string.
- `guidance_surfaces()` reads `agents/*.md` at run time and `include_str!` reads the rest at compile time: a renamed file fails the build, a new agent file is scanned without an edit.
- A needle that names a rule number resolves in the template: rules 4 to 7 through the heading `### 4-7.`, the curation steps of Rule 12 through its pointer to `/distill`. Do not ask for that section or pointer to be removed to satisfy a test; report it.
- Comments you touch hold plain declarative sentences, with no stock words and no "not X, but Y".
- Stale knowledge you see (for example the sentence of `doc/loom/knowledge/patterns/doctrine-cross-surface.md` that calls the template and skill ceilings budgets with headroom, once they equal the measured sizes, or a row of its block table for a block this stage changed; the page states no byte figure for those ceilings) goes in your report as `stale-knowledge: <file>#<heading> claims X; the tree does Y. Correction: <text>`. Write no knowledge file.

## Split with `ceilings`

Worker `ceilings` runs before you and owns `tests_size.rs`, `exit_doctrine_contract_tests.rs`, `tests_doctrine_commands.rs` and `start-sizes.txt`: the sections "Start sizes" and "Command minimums" and the constants of those files in "Ceilings" are its work. You set `CLAUDE_MD_TEMPLATE_CAP` and `ORCHESTRATION_SKILL_CAP` in `delegation_doctrine_contract_tests.rs` to the same `wc -c` measurement (steps 1 to 5 of "Ceilings"). A size test or a command-count test that still fails when you start is reported to the stage's main agent: `ceilings` has returned by then, so the failure is a text worker's overrun or a wrong measurement.

## Report

The pin rows you decided (test, needle, home or deleted, deciding evidence line), the ceilings table (constant, before, after), the three command counts, the events you expect from `loom stage review integrity`, "Outside my files", "Kept", stale-knowledge lines, and the commands you ran.

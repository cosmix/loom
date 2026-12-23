# Doctrine pins

The focused baseline ran 108 tests. Its 23 failures follow the rows below. The source graph and
the stage test client open the live `.loom` state, so source locations came from `rg` and the
baseline used the existing library test binary with the worktree-fixture cases excluded.

## Pin decisions

| Class | Test and needle | Home or action | Evidence |
| --- | --- | --- | --- |
| K9 | Delegation `byte_caps_hold`, no-sweep sentence | Session start in the orchestration skill, covered by the existing Session start contract | orchestration-skill.md:52 |
| K9 | Delegation `the_lead_rule_agrees_on_every_surface`, shared design decision | Existing skill, plan-writer, agent, reference and README pins | orchestration-skill.md:50 |
| K9 | Delegation `a_lead_delegates_its_reading`, advisor spawn line | Delete spawn pin and assert the caller-facing sweep request | surfaces.md:166 |
| K9 | Allocation `routing_surfaces_name_the_lead_engineer`, lead name and row | Skill and plan-writer name the agent. The Rule 6 skill table carries the lead row. | orchestration-skill.md:50, 79 |
| K9 | agy `doctrine_names_the_agy_lane`, helium and start command | Orchestration skill | orchestration-skill.md:54–59 |
| K9 | agy `plan_writer_teaches_agy_tiers`, neon and carbon model names | Plan-writer Implementation lanes | orchestration-skill.md:55 |
| K9 | `commit_timing_doctrine_present_in_all_stable_prefixes`, filing exception | Prefix wording stays. Skill states the exception in Rule 4. | orchestration-skill.md:25, 142 |
| K9 | Commit timing final step, mid-stage prohibition, heading and exact-once sentinel | Rule 4 of the orchestration skill. Its exclusive final-step sentence covers mid-stage commits. | orchestration-skill.md:25–26, 141–142 |
| K9 | `commit_command_doctrine_is_on_every_surface`, commit and wait commands | Prefixes and Rule 4 of the orchestration skill | orchestration-skill.md:22–24 |
| K9 | `codex_deadline_has_one_source`, native 1500 s deadline | Orchestration skill | orchestration-skill.md:57, 124 |
| K9 | `delegation_surfaces_state_one_worker_per_piece`, positive worker rule | Orchestration skill | orchestration-skill.md:37 |
| K9 | `floor_lanes_name_luna_and_helium_with_a_stated_reason`, luna and astra eligibility | Luna on the orchestration skill. Astra eligibility in Implementation lanes. | orchestration-skill.md:54–55, 125 |
| K9 | `dispute_doctrine_waits_once_for_filing_and_verdict`, reports a refused filing | Orchestration skill and existing prefix and review-gate pins | orchestration-skill.md:66–67 |
| K9 | `orchestration_skill_carries_the_queue_needles`, queue spawn and watch, fix command, daemon lane, deadline, rung and luna | Orchestration skill | orchestration-skill.md:42, 54–59, 124–126 |
| K9 | `queue_sentence_on_every_staffing_surface`, named queue spawns | Orchestration skill and units section | orchestration-skill.md:42, signal-text.md:17 |
| K9 | `worker_test_runs_use_loom_test_on_every_surface`, worker test command | Existing worker preamble, stable prefix, Codex template, skill, README and testing-skill pins | template.md:32, 205, orchestration-skill.md:31–35 |
| K9 | `contract_writer_works_beside`, old wait instruction | Deleted. The signal still states that the contract writer works beside the session. | signal-text.md:15, 81, 137–138 |
| K9 | Stable-prefix commit conditions, gate waits and the gate then passed | Pin the final-tree gate condition and retained fix-and-review sentence | signal-text.md:10–11, 80 |
| K9 | `worked_examples_carry_haiku_rows`, stage-sizing GOOD example | Stage-sizing reference's YAML `lane: haiku` example | surfaces.md:168–169, 231 |
| K9 | Frozen manifest R4, R5, R10, commit convention, preamble path and Fable override | Orchestration skill | orchestration-skill.md:30, 35, 60, 143 |
| K9 | Frozen headings for Rules 4, 5, 6 and 7 | Record the new 4–7 heading and the four homes in the skill and preamble | template.md:32, orchestration-skill.md:31–35, 84–85 |
| K9 | Frozen Rule 6 worker independence, one-shot spawns, names and waits | Orchestration skill. The wait line splits into manual and queue pins. | orchestration-skill.md:37–43, 122 |
| K9 | Frozen Rule 12 numbered curation steps 1–4 | `commands/distill.md` | template.md:33, 165–179, surfaces.md:93–100 |

## Ceilings

The template and orchestration directory measured 61,076 B at the stage base and 54,548 B
at the final measurement. The skill handoff accounts for the received prose and scoped headings
(template.md:7–11, orchestration-skill.md:6–12, 173–184).
integration-verify then set the skill to 34,818 B, and both `ORCHESTRATION_SKILL` constants with it.

| Constant | Base | Handoff |
| --- | ---: | ---: |
| `CLAUDE_MD_TEMPLATE_CAP` | 21,542 | 13,379 |
| `CLAUDE_MD_TEMPLATE_MAX_BYTES` (ceilings) | 21,542 | 13,379 |
| `ORCHESTRATION_SKILL_CAP` | 32,134 | 34,051 |
| `ORCHESTRATION_SKILL_MAX_BYTES` (ceilings) | 32,134 | 34,051 |
| `STABLE_PREFIX_MAX_BYTES` (ceilings) | 8,346 | 8,222 |
| `STANDARD_PREFIX_CEILING` (ceilings) | 8,346 | 8,222 |
| `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` | 9,830 | 9,830 |
| `AGENTS_MD_TEMPLATE_MAX_BYTES` | 12,288 | 12,288 |

## Retired phrase proof

Extracting the four retired strings blocks yielded 55 distinct sentinels, and the review added 3. An `rg -n -F -f` scan
over templates, skills, agents, commands, hooks, Rust source and tests, web source and the README
found one reference, the superseded gate condition in `tests_doctrine_prefixes.rs`.
The post-edit scan caught a shorter sentinel inside one half of a path. The path is now
split inside that shorter sentinel. The final scan covers both strings.

The stage-sizing marker is inside its YAML fence. The routing test passes the full document
to the existing fenced-block counter so the opening fence is included.

The first library compile reached the native queue test and found that it moved the skill
string before a later assertion reused it. Both asserts now borrow the same string.

## Dropped strings

```text
```

All 59 candidates are in `doctrine.retired.txt` and `RETIRED_PHRASES`; the straggler sweep of
integration-verify added one.

## Kept

- The template's KNOWLEDGE-FIRST equality, Rule 8 graph lookup, Rule 2 skeleton and
  retired-phrase absence pins follow template.md:206. The manifest still exercises
  the missing-heading and missing-home cases.
- Blocks A and D stay in the preamble and prefix as covered by template.md:205 and
  signal-text.md:35–58. Blocks B, C and E match the orchestration skill byte for byte
  (orchestration-skill.md:211–218). The signals keep BLOCK_F and the review order
  (signal-text.md:35–58, 74–75). The Rule 7 anchor still resolves (surfaces.md:104–105).
- Plan-writer shape, skeleton, `dependency_why` and the three acceptance examples
  remain plan-author guidance. The skill and author references still state the lane ladder
  as daemon behavior (surfaces.md:149–159, orchestration-skill.md:124–126). The lane
  rationale pin already names the unit's `why` field.
- Gate and reviewer needles, Session start, model effort, bounded exploration, verdict
  and the lead's coordinator preamble still have their original homes.
  The agy worker selector remains a native signal pin (orchestration-skill.md:130).
- The four command minima remain 20, 5, 150 and 10. The baseline command tests passed.

## Outside my files

- `loom/src/commands/usage/args.rs:30` still describes quota output on the stage signal.
  The stage signal's quota section was removed (signal-text.md:9, 64–66).
- `loom/src/commands/usage/sections/lifecycle_orientation.rs:10` and
  `loom-hooks/_unit_queue.sh:11` still describe the advisor spawning Explore
  (surfaces.md:138–143). The queue exemption is kept by common.md rule 6.
- The shared review order still states that review comes first. Its two surfaces agree.
  signal-text.md:12, 66, 74 records the coordinated follow-up.

stale-knowledge: doc/loom/knowledge/patterns/doctrine-cross-surface.md#Doctrine Block Cross-Surface Pinning
claims that template and skill ceilings are budgets with headroom. The ceiling constants
equal the measured template and skill sizes. Correction: The template and orchestration
skill ceilings equal their measured sizes (orchestration-skill.md:166–169).

## Assertion changes

- `loom/src/orchestrator/signals/allocation_contract_tests.rs`
- `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `loom/src/orchestrator/signals/tests_commit_timing.rs`
- `loom/src/orchestrator/signals/tests_doctrine_prefixes.rs`
- `loom/src/orchestrator/signals/tests_guidance_manifest.rs`
- `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs`
- `loom/src/codex/limits_contract_tests.rs`
- `loom/tests/routing_guidance_contracts.rs`

Also changed the inputs to assertion helpers in `agy_doctrine_contract_tests.rs`,
`compiled_plans_doctrine_contract_tests.rs`, `tail_shape_doctrine_contract_tests.rs` and
`verification_core_doctrine_contract_tests.rs`. `tests_doctrine_blocks.rs` adds ledger literals.

## Verification

The worker's boundary excludes the test client because it consults the live workspace.
I compiled with `cargo test --offline --manifest-path loom/Cargo.toml --lib --no-run` and ran
the test binary directly with Git excluded from PATH. The logs are in
`/tmp/loom-tmp/cleanup-pins/`.

| Test binary filter or command | Result |
| --- | --- |
| `doctrine_contract_tests tests_doctrine tests_commit_timing tests_guidance_manifest allocation_contract_tests tests_size exit_doctrine_contract_tests logic_review_contract_tests`, skipping the five workspace fixture cases | 117 passed |
| `orchestrator::signals::worker_core_contract_tests` | All 5 passed |
| `orchestrator::signals::tests_guidance_manifest` | All 7 passed. The manifest contains 41 entries, 22 headings and 12 moved lines. |
| `orchestrator::signals::{format::sections_contract_tests,v2_section,native_doctrine_contract_tests,agy_lane_contract_tests,budget_contract_tests}` | 29 passed |
| `codex::limits_contract_tests` | 1 passed |
| `assets::` | 79 passed |
| `planning::guidance::exploration_contract_tests::the_plan_writer_states_the_same_rule` | 1 passed |
| `commands::hook::reviewer_brief`, skipping two Git fixture cases | 31 passed |
| `fs::permissions::tests::hooks_tests` | 9 passed |
| `skills::index::tests` | 24 passed |
| `cargo test --offline --manifest-path loom/Cargo.toml` with `--test routing_guidance_contracts --test software_developer_contracts --test token_optimization_contracts --test reviewer_brief_guard_contracts --test spawn_retrieval_contracts --test workflow_pin_contracts -- --skip acceptance_` | 26 passed. The filter excludes three Git fixture tests in `token_optimization_contracts`. |
| `cargo test --offline --manifest-path loom/Cargo.toml --test signal_replay --test planning_guidance_contracts --no-run` | Both targets compiled |
| `bash loom-hooks/tests/subagent-start-briefs.sh` and `bash loom-hooks/tests/subagent-start-ledger.sh` | Both passed |
| `rustfmt --edition 2021 --check --config skip_children=true` on all 13 edited Rust files | Passed |
| `rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt` over the scoped surfaces, Rust and web source, with the migration reference excluded | Zero matches |

The whole signals module, full planning-guidance and skill filters, `signal_replay` and
`planning_guidance_contracts` remain for the stage gate. These cover workspace or Git fixtures
beyond the checks above. The full signals command includes the stable-plus-semi-stable size
test excluded from the focused run.

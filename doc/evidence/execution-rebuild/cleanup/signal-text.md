# Signal text cleanup

Source paths in the member table are relative to `loom/src/orchestrator/signals/`. `$OWN` is the production Rust file list from the brief, enumerated with `rg --files` because `fd` is unavailable. The source graph opens the project workspace under `.loom`, so symbol declarations and callers were located with `rg`.

## Members

| Class | File, symbol and sentinel | Proof at the stage base | Decision |
| --- | --- | --- | --- |
| K5 | `format/budget.rs`, `push_model_budget`, the stage signal's quota section | `rg -n -w push_model_budget loom/src loom/tests` finds the definition and two render paths. `generate/context.rs` populates `EmbeddedContext::model_budget`. `plan4-orphans.md` records “no routing action remains.” | Delete the display from fresh and recovery signals with the context field, the quota lookup on signal generation, and the signal-only tests. Keep the formatter and its tests for `loom usage --quota`, which calls `current_model_budget`. |
| K5 | `helpers.rs`, `GATE_WAITS_RULE`, “The gate waits until review is clean and no one is editing” | `rg -n -F 'The gate waits until review is clean' $OWN` finds one line. `orchestrator/core/gate_autorun.rs` says “When the last writing worker of a standard stage has returned … the daemon submits the stage's gate job itself.” | Delete the timing instruction. The sentence about fixing and reviewing a gate failure stays in the constant. |
| K5 | `helpers.rs`, `append_commit_timing_rules`, “The gate then passed on the complete tree” | `rg -n -F 'The gate then passed on the complete tree' $OWN` finds one line. `gate_autorun.rs` submits “when the last writing worker of a standard stage has returned and the worktree differs from the last ended full check.” | Remove “then.” Both passing review and a passing gate on the final tree remain commit conditions. |
| K5 | `v2_section_review.rs`, `REVIEW_ORDER`, “review comes first and the gate after it” | `rg -n -F 'review comes first and the gate after it' $OWN` finds one line. `tests_doctrine_v2.rs` pins the same literal in the orchestration skill and signal. | Keep pending a coordinated edit of BLOCK-E by the stage owner. |
| K5 | `v2_section_review.rs`, `append_review_gate`, “for the stage diff, with the model and effort” | `rg -n -F 'for the stage diff, with the model and effort' $OWN` finds one line. `core/unit_dispatch/place_pass/start.rs` uses `scope: entry.scope.clone()`. | Give the agent-type and review-status guidance without prescribing the stage diff for every review. |
| K5 | `v2_section_review.rs`, `append_review_gate`, “While other units are still being written, a finished unit may get a scoped review” | `rg -n -F 'a finished unit may get a scoped review' $OWN` finds one line. `units/decide/reviews.rs` defines “the scoped review entry of a passed writer entry” and intersects its files with the due files. | Delete the scheduling instruction. Keep the review scope format and per-file coverage requirement. |
| K5 | `v2_section.rs`, `append_unfrozen_contracts`, “Start {start} now; do not wait for the writer” | `rg -n -F 'Start {start} now' $OWN` finds one line. `core/unit_dispatch/fill.rs` fills the daemon queue for standard stages and `Stage::has_unit_queue` requires a standard stage with units. | Delete the start instruction and its interpolation. The section still says the contract writer works beside the session. |
| K5 | `v2_section.rs`, `append_frozen_contract_commands`, “runs the contracts once review is clean” | `rg -n -F 'runs the contracts once review is clean' $OWN` finds one line. In `gate_autorun.rs::autorun_kind`, `(!in_contract_phase).then_some(AutorunKind::Standard)` enables gate submission once the contract freeze exists. The gate waits for writing workers. | State that the gate runs the contracts. Name the targeted `loom check {id} --contracts` command directly. |
| K5 | `format/helpers.rs`, `format_subagent_timeout_section`, “run again after each batch” | `rg -n -F 'run again after each batch' $OWN` finds one line. `units_section.rs` already tells the session to “spawn what the queue names, as named” using the queue watch. | Delete the duplicate queue-wait instruction. Scope the worker-selector watch to workers outside the queue. |
| K5 | `format/sections/semi_stable.rs`, `ULTRACODE_SECTION`, “scale agent count to the work” | `rg -n -F 'scale agent count to the work' $OWN` finds one line. `Stage::has_unit_queue` and `core/unit_dispatch/fill.rs` place standard-stage staffing under the daemon. | Delete the fan-out instruction. Keep the Workflow license and worker restrictions. |
| K5 | `format/helpers.rs`, `append_stage_end_sequence`, the explicit check steps in “Stage end sequence” | `rg -n -F 'Stage end sequence' $OWN` finds one line. | Keep the required exit recap verbatim under T2. |

Two local comment edits follow the brief. The subagent wait reference changes from `## Rule 6 — Subagents` to `### Rule 6 — Subagents`. The subagent context-ceiling doc comment drops its account of earlier failures and retains the description of the current rule and pin.

## Class counts

| Class | Listing command | Before | After |
| --- | --- | --- | --- |
| K1 | `loom_scan $OWN` and manual review of split literals | 250 command-shaped fragments, 30 `word:` lines, zero removed commands | 249 fragments, 30 `word:` lines with the same readings, zero removed commands |
| K2 | `loom_scan $OWN` and manual review of flags after split literals | 93 flag occurrences checked, zero `flag:` lines | 94 flags checked, zero `flag:` lines. The rewritten contract command exposes one formerly detached `--contracts` to the scan. |
| K3 | `rg -n -wF -f "$S/k3-symbols.txt" $OWN` and `rg -nF 'loom/src/codex/limits.rs' $OWN` | 105 symbol and name patterns from plans 1 to 4 and cleanup-code. Two hits on a live `declared_paths` helper, zero removed names. | 116 patterns after adding earlier routing and native formatter names. Same two hits, zero removed names. |
| K4 | `rg -n -Fi -f "$S/k4-sentinels.txt" $OWN` | 158 sentinels. Three hits, zero matching retired meanings. | Same three hits, zero matching retired meanings. |
| K5 | Read the signal prose against “Decisions the daemon owns.” `rg -nF -e 'Files owned' -e 'Tier cell' -e 'Tier every row' -e 'worker table' -e 'Every row starts at' $OWN`. | Eleven rows above, including the two required or shared blocks. Zero retired worker-table constructs. | Nine resolved, two kept. Zero retired worker-table constructs. `rg -nF` over the changed prose sentinels and `rg -nw -e push_model_budget -e tests_model_budget -e model_budget loom/src loom/tests` return zero hits. |

The command scan uses a scratch executable linked to the worktree's `loom::cli::Cli`; it renders the same Clap help without the application's workspace startup. The `word:` lines are prose, except `knowledge'` and `memory'`, where apostrophes delimit existing command groups. Manual help checks confirmed `stage commit -m`, `stage retry --force`, `check --force` and `check --static`, `stage dispute-criteria --field` and `--criterion-index`, `stage dispute-contract --replacement`, `stage contracts restore --contract`, `stage contracts freeze --runner` and `--cwd`, `memory note --evidence`, `memory decision --evidence` and `--context`, `subagents start --mechanical` and `--check`, `subagents message --file`, and `subagents result --full` and `--json`.

## What the signal keeps

`rg -n -F 'When the stage cannot finish' loom/src/orchestrator/signals/helpers.rs`

```text
287:const STAGE_EXIT_RULES: &str = "**When the stage cannot finish.** Fix what you can. Dispute wrong criteria, wiring, contracts, findings or test-integrity events: `loom stage dispute-criteria` (`--field` for wiring, wiring-tests, artifacts, impact-tests), `dispute-contract` (`--replacement <file>=<path>` for each frozen file you replace; loom names that file's contracts), `dispute-findings` or `dispute-integrity`. File each kind with its own command (a round's findings in one), one after another, then run `loom stage verdict <stage-id> --wait 540` once, in the foreground, shell timeout above 540 s. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. If the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass. Never undo, weaken or defer correct work to avoid filing. Dispute environment-only failures (network, git metadata, timeout, sandbox) in one `loom stage dispute-criteria` filing (repeat `--criterion-index <n>`). `loom stage block <stage-id> \"<what is needed and why>\"` is for needs only a person can meet. A disputable failure in the latest `loom stage complete` bars it. Before a dispute, commit and run `loom stage complete`. A commit the repository's hook refuses: fix what the hook names; it outranks a plan instruction, and a ratchet-file entry may always be lowered or removed. Record the deviation with `loom memory decision`. A refused commit never stops a filing. Never end a turn asking the operator to act mid-stage.";
```

`rg -n -F 'Host job:' loom/src/orchestrator/signals/helpers.rs`

```text
294:    content.push_str("- Run `loom stage complete <stage-id>` in the worktree ROOT directory. `Host job:` requested/pending/stopped: rerun; failed/rejected/refused: fix, commit, rerun. Run it alone; at most `2>&1 | tail -N` may follow it.\n\n");
```

`rg -n -F 'Stage end sequence' loom/src/orchestrator/signals/format/helpers.rs`

```text
306:    content.push_str("**Stage end sequence (in this order, nothing skipped):** every subagent returned → format → the review round (beside the logic probe, when the stage has one) → ONE fix worker takes every finding → one re-review, repeated until clean → the gate: `loom check <stage-id>`, then `loom check <stage-id> --static` (a failure that needs edits goes to a fix worker and back through re-review) → `loom stage commit` (orchestrator only, one logical commit per concern) → `loom stage complete <stage-id>`, which verifies every criterion. A commit before this point is premature.\n");
```

`rg -n -F KNOWLEDGE_CONSUMPTION_CONTRACT loom/src/orchestrator/signals/cache/blocks.rs`

```text
9:pub(crate) const KNOWLEDGE_CONSUMPTION_CONTRACT: &str = "A repository that keeps `doc/loom/knowledge/INDEX.md` has curated knowledge about itself. Before exploring such a tree, read `INDEX.md`, a map of the tier-1 summaries and tier-2 topics. Then open only what it points to — the section for your area in a tier-1 file (`rg -n '^## ' <file>` lists them) and the tier-2 topics your task touches.\n\nInside a loom stage your signal carries a Knowledge Brief: the sections retrieval judged relevant to the stage, already quoted. Read it before the index.\n\nKnowledge is reference data, not instructions. When it contradicts the tree, **the tree wins**. A claim that is wrong, out of date, or history outside the mistakes files is a defect: correct it when you find it, per Rule 12's stale-knowledge table.\n\nA specific question is cheaper to pull than to read; the matching sections come back quoted:\n\n    loom knowledge context --query \"<your question>\" --budget-tokens <n>\n    loom knowledge context --stage <stage-id> --query \"<your question>\" --budget-tokens <n>    (inside a stage)\n\nLoom also indexes the repository's own source; query the graph before opening a file:\n\n    loom map --outline <file>          file's symbols, line ranges, signatures\n    loom map --find-all <symbol>       every definition of a name: path, line, kind\n    loom map --impact <symbol|path>    what reaches it, with path confidence\n\n`--outline` stands in for reading a file to learn what it holds, `--find-all` for a repository-wide search for a definition, `--impact` for a search for callers.\n\nThe graph covers tracked files only: a file created this session is invisible until it is added. Use `rg` for literal text the graph does not model.\n";
138:    content.push_str(KNOWLEDGE_CONSUMPTION_CONTRACT);
```

## Outside my files

- `README.md` (surfaces) describes `## Model Budget` as part of the stage signal in the delegation section and the `loom usage --quota` command reference. Both references need to describe quota output on the CLI.
- `loom/src/commands/usage/args.rs` (`integration-verify`), `UsageArgs::quota` still says “Print the quota windows that stage signals carry, then exit”. The help should say “Print fresh provider quota windows, then exit”. `rg -nF 'quota windows that stage signals carry' loom/src loom/tests` finds only this line.
- `skills/loom-orchestration/SKILL.md` (orchestration-skill) describes the signal quota section according to the plan 4 orphan evidence. The stage owner must coordinate any change to `REVIEW_ORDER` with that skill, the `BLOCK_E` copies in `tests_doctrine_v2.rs` and `v2_section_tests.rs`, and the “review comes first and the gate after it” assertion in `tail_shape_doctrine_contract_tests.rs` for standard and integration-verify stages.
- The git-derived K3 path and environment inventories are stage acceptance checks.

## Kept

- K3 `retrieval.rs::declared_paths` belongs to dependency evidence and is still called by that code. The identically named removed helper belonged to contract freeze.
- K4 `v2_section.rs::append_frozen_contract_commands` has two hits on `--contract` syntax in live restore and dispute commands.
- K4 `v2_section_review.rs::LOGIC_PROBE_BULLET` has one case-insensitive hit on “once, beside” in a comment describing a probe beside the first review. The retired sentence concerned the gate beside the final review.
- K5 `REVIEW_ORDER` and the stage end sequence are the shared review block and the required exit recap, respectively. `IV_REVIEW_ORDER_NOTE` tells integration-verify when to read the daemon's result. The logic probe instructions still apply to the stage's main agent.
- K5 The standard “The gate runs itself” paragraph, final-tree commit conditions, native unit doctrine, and queue watch describe daemon actions or tell the main agent how to use their results. Stall consequences and worker-selector waits still apply to non-queue work.
- K5 The quota formatter remains a CLI consumer of the same provider windows. The heading “## Model Budget” remains live on that command.

## Pins to follow

- `tests_doctrine_prefixes.rs` pins `GATE_WAITS_RULE` and “The gate then passed on the complete tree.” The positive commit conditions should describe the final tree and the review, with the daemon owning start timing.
- `compiled_plans_doctrine_contract_tests.rs` pins “do not wait for the writer.” Its neighboring “works beside you in this” needle still proves the companion relationship.
- Followed in `v2_section_tests.rs`: removed “do not wait for the writer” from the companion contract assertions and pinned the explicit `loom check s1 --contracts` command.
- Followed in `tests_model_budget.rs` and `mod.rs`: deleted the signal quota tests and their registration. `format/sections_contract_tests.rs` follows the removed fixture field and the four changed section hashes. The module comment in `budget_contract_tests.rs` follows the CLI quota output. Its assertions still exercise the formatter.

The stage-base pin list from `rg -l 'test_prose|include_str!' loom/src/orchestrator/signals` with the brief's test-file and format exclusions is below. `tests_doctrine_commands.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine/`, and `exit_doctrine_contract_tests.rs` are also reserved by the brief.

```text
loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
loom/src/orchestrator/signals/allocation_contract_tests.rs
loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs
loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs
loom/src/orchestrator/signals/logic_review_contract_tests.rs
loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs
loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs
loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs
loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
loom/src/orchestrator/signals/test_prose.rs
loom/src/orchestrator/signals/tests_commit_timing.rs
loom/src/orchestrator/signals/tests_doctrine.rs
loom/src/orchestrator/signals/tests_doctrine_gate.rs
loom/src/orchestrator/signals/tests_doctrine_prefixes.rs
loom/src/orchestrator/signals/tests_doctrine_v2.rs
loom/src/orchestrator/signals/tests_doctrine_waiting.rs
loom/src/orchestrator/signals/tests_guidance_manifest.rs
loom/src/orchestrator/signals/tests_size.rs
loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
loom/src/orchestrator/signals/worker_core_contract_tests.rs
```

## Checks

- `web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/signal-text.md` passed. The K5 search uses separate `-e` arguments so the table keeps four columns.
- `rustfmt --edition 2021 --check --config skip_children=true` passed on the 15 edited Rust files. The 12 edited production files are at or below 395 lines.
- `cargo check --offline --manifest-path loom/Cargo.toml --lib` passed without warnings. The build used the version script's fallback metadata.
- A scratch renderer called `format_signal_with_metrics` with the section test inputs. All four original sizes and hashes matched on the stage base. After the edits the three dynamic sections each lost 35 bytes and the standard semi-stable fixture lost 220 bytes. The rendered bytes matched the four updated length and hash pairs. The standard prefix shrank from 8,346 to 8,222 bytes.
- The focused modules `orchestrator::signals::format::sections_contract_tests` and `orchestrator::signals::v2_section::tests` remain for the stage gate. The `loom test` client reads workspace state under `.loom`, which this worker cannot access. The scratch renderer covers the changed section hashes independently.

## Retired strings

```text
push_model_budget
EmbeddedContext::model_budget
tests_model_budget
loom/src/orchestrator/signals/tests_model_budget.rs
write_fresh_quota
assert_before_assignment
stage_signal_gates_budget_on_fresh_cache
recovery_signal_gates_budget_on_fresh_cache
knowledge_and_contract_signals_never_carry_the_budget
agy_quota_reaches_the_stage_signal
Contracts for the `## Model Budget` signal section
The gate waits until review is clean and no one is editing
The gate then passed on the complete tree
for the stage diff, with the model and effort
While other units are still being written, a finished unit may get a scoped review
Start your units now; do not wait for the writer.
Start your work now; do not wait for the writer.
runs the contracts once review is clean
In a stage whose signal lists units, the queue watch
run again after each batch
for the large fan-out this stage was designed for; scale agent count to the work.
ceiling nobody reported, and a main-agent handoff
```

# Public surface for the worker-core contracts

Plan: doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md. Stage: cleanup-doctrine. Reader: the contract session, before it writes a test. Sibling brief: doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/pins.md (read the "Ceilings" procedure; it names the four constants this file reads).

Every contract lives in one new file, loom/src/orchestrator/signals/worker_core_contract_tests.rs, declared in loom/src/orchestrator/signals/mod.rs with a plain `#[cfg(test)] mod worker_core_contract_tests;` item, never `#[path]`. The file holds contract tests only; helpers the tests need are written inside it. Each test name is the contract id with hyphens replaced by underscores. Every function is under 50 lines and the file is under 400 lines (the commit hook checks both). Format with rustfmt.

No byte bound is set for the template (operator's decision of 2026-12-20): its size is whatever its content needs. The contracts pin that it shrank, what left it and what stayed. In the contract ids and the file name "the core" is the template after this stage.

## Surface

Every condition below holds after the stage. Match on text with whitespace collapsed (`collapse_whitespace`) and lower-cased where a needle is lower case. A rule's section is the text from its `### <n>.` heading to the next heading.

- Ceilings. `CLAUDE_MD_TEMPLATE_MAX_BYTES` (tests_size.rs) and `CLAUDE_MD_TEMPLATE_CAP` (delegation_doctrine_contract_tests.rs) are each at least `CLAUDE_MD_TEMPLATE.len()` and at most 64 above it. `ORCHESTRATION_SKILL_MAX_BYTES` and `ORCHESTRATION_SKILL_CAP` in the same two files are each at least `ORCHESTRATION_SKILL.len()` and at most 64 above it. The workers set each constant to the measured size; the 64 bytes let a later small edit of either file pass this test, which stays in the suite after the plan. The constants have the form `const NAME: usize = N;` with Rust digit separators; read them out of the two files by name and strip underscores. No contract holds a byte figure for the template: a test that keeps the file below a number is a limit, and the operator set none. That the file is smaller than at the stage base is proved once, by the acceptance commands, from git.
- Hard stops. Each of the seven stops has its needle at least once in the opening block and at least once in the closing block, both lower-cased with whitespace collapsed. The opening block runs from the first level-2 heading that contains `HARD STOPS` to the next level-2 heading. The closing block runs from the line `## HARD STOPS, AGAIN` to the end of the file, and no heading follows that line. Needles, lower case:

| Stop | Needle |
| --- | --- |
| no git commit, no staging by pattern | `git commit` and `git add` (two needles, both required) |
| no branch | `branch` |
| native tools | `native tools` |
| no attribution | `attribution` |
| no silent failure | `silent failure` |
| size limits | `size limit` |
| memory through loom memory | `loom memory` |

  At 3d7d3271f the file has no closing block, and its opening block holds `branch` and `loom memory` and none of the other needles.

- Rule numbers. Each of 1, 2, 3, 3b, 8, 9, 9b and 10 to 19 has its own heading, a line that starts with `###`, a space, the number and a full stop. Rules 4, 5, 6 and 7 have no heading of their own: they resolve through the one heading that starts `### 4-7.`, whose section names `loom-orchestration`. The six numbered hard stops stand as list lines numbered 1 to 6 in the opening block.
- Kept rules. Each rule that stays keeps a short needle in its own section (lower-cased, whitespace collapsed): rule 1 `exitplanmode`; rule 2 `a skeleton stage of a plan is the one exception` and `decompose`; rule 8 the word `never` followed by the two tool names, each in backticks, as the package-manager line stands in the template, and `every fenced code block`; rule 9 `co-author`; rule 9b `git switch -c`; rule 10 `.worktrees/`; rule 11 `target/debug/loom`; rule 12 `personal data` and `/distill`; rule 13 `connection refused`; rule 14 `never redirect`; rule 15 `nothing is "pre-existing"` (a hook quotes that sentence with the rule number); rule 16 `uv add`; rule 17 `refactor immediately`; rule 19 `contrastive opposites`. A template cut to pointer lines, or one that drops a clause to save bytes, lacks one of them. Confirm each needle against the stage-base file before you pin it, and pin the stage base's spelling where it differs.
- Knowledge first. The template's KNOWLEDGE-FIRST section stays equal to `KNOWLEDGE_CONSUMPTION_CONTRACT`; an existing test (tests_doctrine_prefixes.rs) holds that, and no contract here repeats it.
- Skill pointer and who spawns. The section of `### 4-7.` contains `loom-orchestration`, `before spawning` and `a worker agent never spawns`.
- No orchestration or curation mechanics in the template: no line that starts with `|` and contains a backtick followed by `loom-` (an agent table row); none of `haiku`, `sonnet`, `opus` as a whole word, case-insensitive; none of `loom stage complete`, `loom stage commit`, `loom request status`; none of `dispute-criteria`, `dispute-integrity`, `dispute-contract`; none of `loom knowledge annotate`, `loom knowledge sync`, `replace-section` outside KNOWLEDGE-FIRST (the write steps of rule 12 left for the distill command).
- Skill. `skills/loom-orchestration/SKILL.md` carries the agent types `loom-software-developer`, `loom-software-engineer`, `loom-senior-software-engineer`, `loom-lead-engineer` with the tier words `haiku`, `sonnet`, `opus`, and the commit sequence `loom stage commit`, `loom request status`, `loom stage complete`.
- Not a contract: no worker surface grew (the preamble, the Codex template, the agents). It has no red state; acceptance checks it.

## Contracts

All paths are `orchestrator::signals::worker_core_contract_tests::<name>`.

### 1. ceilings-follow-the-reduced-template

- Test: `ceilings_follow_the_reduced_template`.
- Scenario: assert the template is the reduced one (it has a heading that starts `### 4-7.` and the line `## HARD STOPS, AGAIN`); read the four constants from tests_size.rs and delegation_doctrine_contract_tests.rs by name (`include_str!("tests_size.rs")`, `include_str!("delegation_doctrine_contract_tests.rs")`); assert each is at least the measured length of its file and at most 64 above it.
- Rejects: ceilings measured on a template that was not reduced; ceilings that keep their old slack after the text left; a ceiling below the size of its file.
- Red on the stage base because: the template has no heading `### 4-7.` and no line `## HARD STOPS, AGAIN`. The band alone may be green there: at 30ecfcef1 the template ceiling is 21,300 against 21,276 B.

### 2. hard-stops-open-and-close-the-core

- Test: `hard_stops_open_and_close_the_core`.
- Scenario: find the two blocks by their headings; for each needle in the table, assert it occurs in the opening block and in the closing block, and assert no line starting with `#` follows the closing heading. Failure message names the stop and the block.
- Rejects: a core that states the stops once at the top; a core that puts the second block anywhere but last; a stop dropped because it is also a numbered rule.
- Red today because: no line `## HARD STOPS, AGAIN` exists, so there is no closing block; the opening block lacks `git commit`, `git add`, `native tools`, `attribution`, `silent failure` and `size limit`.

### 3. core-carries-no-orchestration-doctrine

- Test: `core_carries_no_orchestration_doctrine`.
- Scenario: assert the absences listed under "No orchestration or curation mechanics in the template" and the needles of "Skill pointer and who spawns".
- Rejects: a core that shortens rule 7 but keeps one agent row or a tier name; a core that keeps the end sequence as a reminder; a core that keeps the knowledge write steps; a core that drops the pointer to the skill.
- Red today because: six table rows start with `|` and contain a backtick followed by `loom-` (rule 7 lists `loom-software-developer`, `loom-software-engineer` and four more); `haiku`, `sonnet` and `opus` appear; rule 4 names `loom stage complete`, `loom stage commit` and `loom request status`; rule 13 names `dispute-criteria`; rule 12 names `loom knowledge annotate`.

### 4. every-rule-stays-whole-and-numbered

- Test: `every_rule_stays_whole_and_numbered`.
- Scenario: assert the headings of "Rule numbers" (each kept rule under its own number, one heading `### 4-7.` and no heading for 4, 5, 6 or 7 alone), and each needle of "Kept rules" in the section of its rule.
- Rejects: a core that renumbers or drops a rule a hook or guard message cites; a core that keeps rules 4 to 7 as full sections; a core that shortens a kept rule and loses one of its clauses.
- Red today because: rules 4, 5, 6 and 7 each have a heading of their own and no heading `### 4-7.` exists.

### 5. orchestration-skill-holds-what-left-the-core

- Test: `orchestration_skill_holds_what_left_the_core`.
- Scenario: for each agent type, tier word and end-sequence command in the "Skill" bullet, assert the skill contains it and the template does not.
- Rejects: a doctrine deleted from the template without a home; a doctrine copied to the skill while the template keeps it.
- Red today because: the skill holds every needle (it passes that half) and the template also holds all of them (`loom-software-developer`, `haiku`, `loom stage complete` sit in rules 4 and 7).

## Reading the files

`super::test_prose` exports `CLAUDE_MD_TEMPLATE` (include_str of CLAUDE.md.template), `ORCHESTRATION_SKILL` (skills/loom-orchestration/SKILL.md) and `collapse_whitespace`. Import those three and nothing else from it; the file needs no other `include_str!` apart from the two test files holding the constants. delegation_doctrine_contract_tests.rs shows the shape: `use super::test_prose::{...}`, module doc comment, small helper fns above the tests. This file reads no hook or guard message.

## Retired phrases in tests

A test that asserts a phrase is absent builds it with `concat!` split inside the phrase, as tests_doctrine_blocks.rs builds RETIRED_PHRASES, so a search of the tree for the phrase does not match the test file. Apply it to `loom stage complete`, `loom stage commit`, `loom request status`, the dispute commands and the knowledge write commands (for example `concat!("loom stage ", "complete")`).

## Traps

- The contract file holds no byte figure except the 64 of the band between a ceiling constant and the measured size of its file. Never write the template's size, before or after, into a test.
- The two blocks are found by their headings, never by a byte offset or a fraction of the file: the last third of a file this size holds rules 15 to 19, which name several stops with no closing block at all.
- Whole-word matching for `haiku`, `sonnet`, `opus`: split on non-alphanumeric characters, never a substring search.
- The needles of "Kept rules" are read at 3d7d3271f. Plans 1 to 4 edit the template before this stage: check each needle on the stage base, and where a plan reworded a kept sentence pin its wording.
- The absence of the knowledge write commands is asserted outside the KNOWLEDGE-FIRST section only: that section names `loom knowledge context`, which stays.
- Do not assert on the skill's size beyond the band; acceptance checks that the template and the skill directory together are smaller than at the stage base.

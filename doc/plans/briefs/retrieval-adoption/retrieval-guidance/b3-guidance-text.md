# b3: guidance text and size budgets

Tier: `loom-software-engineer` (sonnet). You are a leaf worker: no subagents, no git, no
`loom stage` commands. `CLAUDE.md.template` Rule 19 (writing style) governs every sentence you
write. State current truth only: no "previously", "used to", "replaces the old".

## Problem

`CLAUDE.md.template` lists the three `loom map` views but no longer says what each one is for,
and its Rule 8 table reads as "use `rg`" with no row for the graph. Three implementer agent
files never mention the lookups. The size ceilings of the template and the orchestration skill
are pinned to the files' current sizes, so every addition forces a cut somewhere else; two such
cuts removed retrieval guidance.

## Edits

1. **`CLAUDE.md.template`, KNOWLEDGE-FIRST** (lines 18-37). After the fenced block with the three
   `loom map` lines and before the paragraph starting `The graph covers tracked files only`, add
   this paragraph:

   ```text
   `--outline` stands in for reading a file to learn what it holds, `--find-all` for a repository-wide search for a definition, `--impact` for a search for callers.
   ```

2. **Signal copy.** `KNOWLEDGE_CONSUMPTION_CONTRACT` at
   `loom/src/orchestrator/signals/cache/blocks.rs:9` must equal the template text between
   `## KNOWLEDGE-FIRST` and the next `\n---`, trimmed
   (`tests_doctrine_prefixes.rs:108-121`, `knowledge_consumption_contract_agrees_with_claude_md_template`).
   Mirror the new paragraph there. The constant is one escaped line.
3. **`CLAUDE.md.template`, Rule 8 table** (lines 128-140). Add a row after the `grep`, `ag` row:

   ```text
   | `rg` or `grep` for a definition or its callers | `loom map --find-all`, `loom map --impact` |
   ```

4. **Agent files.** In `agents/loom-software-developer.md`, `agents/loom-software-engineer.md`
   and `agents/loom-senior-software-engineer.md`, add this line where each describes its working
   method (near `loom-software-engineer.md:85`, `loom-senior-software-engineer.md:79`; in the
   developer file, beside its first instruction about reading code):

   ```text
   Locate before reading: `loom map --find-all <symbol>`, `loom map --outline <file>`, `loom map --impact <symbol|path>`; `loom knowledge context --query "<question>"` for how something works; `rg` for literal text.
   ```

5. **Coordinator preamble.** `skills/loom-orchestration/SKILL.md:123` is the first line of the
   coordinator preamble fence. Replace it with exactly (b1 writes the same line into the hook
   files):

   ```text
   CLAUDE.md is already in your context; the rules below are the ones that bind you as a subagent. Knowledge quoted in this brief was selected for the task; for anything else ask loom (below) and never page doc/loom/knowledge/ file by file.
   ```

   The line must stay byte-identical to the guard's copy, `(below)` included, or the guard
   prepends a second preamble. The fence has no lookup list of its own, so add one as the last
   bullet of the fence's `COORDINATOR ROLE` list:

   ```text
   - Pick targets with `loom map --find-all|--outline|--impact` and `loom knowledge context --query` before reading
   ```

   `delegation_doctrine_contract_tests.rs:51` requires the fence to start with
   `CLAUDE.md is already in your context` and contain `COORDINATOR ROLE`; both still hold.
6. **Budgets.** Both copies of each ceiling move together:

   | Constant | File | New value |
   | --- | --- | --- |
   | `CLAUDE_MD_TEMPLATE_MAX_BYTES` | `loom/src/orchestrator/signals/tests_size.rs:29` | `21_000` |
   | `CLAUDE_MD_TEMPLATE_CAP` | `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs:17` | `21_000` |
   | `ORCHESTRATION_SKILL_MAX_BYTES` | `tests_size.rs:72` | `25_600` |
   | `ORCHESTRATION_SKILL_CAP` | `delegation_doctrine_contract_tests.rs:18` | `25_600` |

   Rewrite the doc comment at `tests_size.rs:24-29` and the two assertion messages (`:75`, `:87`)
   to state the rule: the ceiling is a budget with headroom; an addition that fits needs no
   offsetting trim; raising it is an operator decision, never a worker's edit. Drop the sentence
   "The ceiling equals the actual size". `STABLE_PREFIX_MAX_BYTES` (8_192) and
   `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` (10_350) do not change: the stable prefix grows
   by the new paragraph (about 170 bytes). If either test fails, stop and report the measured
   size; do not raise those two.

## Files you own

- `CLAUDE.md.template`
- `loom/src/orchestrator/signals/cache/blocks.rs`
- `loom/src/orchestrator/signals/tests_size.rs`,
  `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs`
- `skills/loom-orchestration/SKILL.md`
- `agents/loom-software-developer.md`, `agents/loom-software-engineer.md`,
  `agents/loom-senior-software-engineer.md`

Read-only for you: `agents/loom-code-reviewer.md` (b2), `loom-hooks/**` (b1), `doc/loom/knowledge/**`,
the project's own `CLAUDE.md`, anything under an installed `~/.claude`, the frozen contract file
`loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs`.

## Traps

- `loom/src/orchestrator/signals/tests_guidance_manifest.rs` (`FROZEN_LINES`, `:14-60`) pins every
  `###` heading and the Rule 14 bullets of the template. You add lines; you reword none of them.
- `BLOCK_B` (`tests_doctrine_blocks.rs:26`) must stay byte-equal to its copy in the skill
  (`SKILL.md` near `:176-180`). Your skill edits are in the coordinator fence only; do not touch
  the Rule 7 text.
- `session_start_doctrine_contract_tests.rs` and `exploration_doctrine_contract_tests.rs` pin
  phrases in the skill's Session start block. Leave that block alone.
- Every fenced block in Markdown names its language; the pre-commit hook runs markdownlint.
- The constants are `const` items, not assertions: changing a value is not a lost assertion.
  Changing an `assert!` message is an edit to an assertion statement; report the two you edit
  (expected integrity events).

## Acceptance

- The frozen contracts pass.
- `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::`,
  `--lib planning::guidance::` and `--lib assets::` pass.

## Report

Files changed, the new byte sizes of `CLAUDE.md.template` and
`skills/loom-orchestration/SKILL.md` (`wc -c`), the assertion messages you edited, anything
unresolved. Record surprises with `loom memory note`.

# Brief: w5-memory

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker: codex sol. One concern: every signal carries exactly one `## Stage Memory`, and the empty-memory warning appears only when the signal resumes a stage. Siblings: w2-budget-copy (`format/helpers.rs`), w3-merge-rules, w4-feedback, w6-doctrine, and w1-baseline (which re-records digests after you return). Before you start, w1-baseline pass 1 has already removed the `STAGE_MEMORY_TABLE` import from `format/sections_contract_tests.rs`, so the lib test binary compiles after you delete the table.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files named under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose in every string and comment: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- Production files stay under 400 lines, functions under 50 lines (test functions too).
- A doc comment contains no bare `<` or `>` outside backticks (rustdoc runs with `-D warnings`).
- Do not change any other text of a signal: the stable prefix, the other boxes, `loom/src/x.rs:42` examples and capitalised phrases stay as they are (other work owns them). Run no whole-suite test.
- No placeholder code. Finish inside 1500 seconds.

## Files you own (write)

Under `loom/src/orchestrator/signals/`: `types.rs`, `format/sections/recitation.rs`, `format/sections/semi_stable.rs`, `format/section_boxes.rs`, `recovery_format.rs`, `recovery_sections.rs`, `tests_cache.rs`, `recovery_signal_tests.rs`.

## Read-only

Everything else, in particular `format/sections_contract_tests.rs` and `tests_size.rs` (w1-baseline: they stay red until its pass 2; do not touch), `format/helpers.rs` (w2), `cache.rs` and `cache/**` (prefix blocks), `format/sections/dynamic.rs` and the execution-path box (unchanged). The frozen contract file is `loom/tests/signal_defects_contracts.rs`: read it first if it exists, make it pass, never edit it.

## What is wrong today

A standard signal carries `## Stage Memory` twice: `semi_stable.rs::STAGE_MEMORY_TABLE` (the trigger table) and `recitation.rs::format_recitation_section` (a memory block or the `append_empty_memory_box` box, plus `MEMORY_COMMANDS_*`, a second command list). The box shouts "NO MEMORY ENTRIES RECORDED - THIS IS A PROBLEM" on turn 1, when no memory can exist yet. A `Knowledge` or `KnowledgeDistill` signal reaches the same recitation and is told to record what it learned.

## Interfaces pinned

- `EmbeddedContext` (`types.rs`) gains `pub recovered: bool` (default false; doc: the signal resumes a stage after a crash, a hung session or a handoff recovery) and `impl EmbeddedContext { pub fn is_resumed(&self) -> bool }` returning `self.recovered || self.parsed_handoff.is_some() || self.handoff_content.is_some()`. The struct derives `Default`; every literal site must end `..Default::default()` or similar: `cargo build` and `cargo test --no-run` tell you any site that does not.
- `format_recitation_section(stage: &Stage, embedded_context: &EmbeddedContext) -> String` keeps its name, visibility and two-argument signature. Callers: `format/mod.rs` and `recovery_format.rs`.
- `recovery_format.rs::format_recovery_signal` calls it with `&EmbeddedContext { recovered: true, ..embedded_context.clone() }`.
- `const MEMORY_TRIGGER_TABLE: &str` in `recitation.rs`, private.

## Steps

1. `types.rs`: add the field and method above.
2. `recitation.rs`: keep the context-tokens line and `push_immediate_tasks` as they are. After the tasks, push the memory section through one function `push_stage_memory(content, stage, embedded_context)` that writes `## Stage Memory\n\n` once and then:
   - `StageType::Knowledge | StageType::KnowledgeDistill`: only this paragraph followed by a blank line, whatever the memory and `is_resumed()` say: `Recorded memory entries are this stage's input: read them with `loom memory pending --group` and `loom memory show --all`. Findings you make while writing knowledge go straight into `loom knowledge update`; this section asks you to record nothing more.`
   - `StageType::Standard | StageType::IntegrationVerify`: (a) memory present: `**YOUR WORKING MEMORY** - Notes and decisions from this stage:\n\n`, the memory, then `\n`, exactly as today; (b) memory absent and `embedded_context.is_resumed()`: the paragraph `No memory entries are recorded for this stage although earlier work exists. Record what you learned before completing; each entry is advice to your future self.` and a blank line; (c) memory absent and not resumed: nothing; then `MEMORY_TRIGGER_TABLE`; then the closing line ``- `loom memory list --stage {stage_id}` and `loom memory show --all` list what is recorded; an entry with --evidence is checkable at distillation, an entry without evidence is a claim.`` plus a blank line.
   - `MEMORY_TRIGGER_TABLE` is the text of `semi_stable.rs::STAGE_MEMORY_TABLE` with its first element `"## Stage Memory\n\n"` removed and every other byte unchanged (the `concat!` pieces from `**SESSION MEMORY REQUIRED ...` through the auto-memory prohibition line, including the `loom/src/x.rs:42` examples and the continued string literals: copy them, do not retype). Tests pin `SESSION MEMORY REQUIRED`, `RECORD AS YOU GO` and `NEVER use 'loom knowledge' in this stage`.
   - Delete `MEMORY_COMMANDS_HEAD`, `MEMORY_COMMANDS_TAIL`, `push_memory_commands` and the `section_boxes::append_empty_memory_box` import. Update the module and function doc comments (the recitation holds tasks and one memory section).
3. `semi_stable.rs`: delete `STAGE_MEMORY_TABLE`; the `match stage_type` arm for `Standard | IntegrationVerify` becomes `{}` with a one-line comment that their memory section is the recitation's. Leave everything else, including the knowledge box call and `ULTRACODE_SECTION`.
4. `section_boxes.rs`: delete `append_empty_memory_box` and nothing else (the knowledge-update box and the execution-path box stay).
5. `recovery_format.rs`: pass the recovered context to the recitation as pinned; in the comment above `push_semi_stable`, drop "memory reminder" from the list (the memory section is now the recitation's). `recovery_sections.rs`: the doc comment of `push_semi_stable` lists "memory reminder"; drop it. No code change there.
6. `tests_cache.rs`:
   - the test around line 150-165 that locates `## Stage Memory` and asserts it sits before `## Target`: the section is now one, after `## Target` and `## Immediate Tasks`; assert `content.matches("## Stage Memory").count() == 1`, that `## Stage Memory` follows `## Immediate Tasks`, and keep the `## Worktree Context` and `## Execution Rules` ordering asserts;
   - `test_signal_contains_session_memory_section_for_standard_stages`: keep every needle (the table text is byte for byte) and add the count of exactly one `## Stage Memory` and that the plain fresh signal does not contain `No memory entries are recorded`;
   - `test_signal_subagent_timeout_section_gated` (around line 413): the `ADVISORY` needle becomes the two needles `kills the session` and `re-queues the stage` (w2-budget-copy writes that text); replace the failure message to match;
   - add `a_fresh_signal_with_a_handoff_carries_the_empty_memory_paragraph_once`: a Standard stage, `EmbeddedContext { handoff_content: Some("# Handoff\n\nprevious notes".to_string()), ..Default::default() }` through `format_signal_content` (see the neighbouring tests): the paragraph `No memory entries are recorded for this stage` occurs exactly once, `## Stage Memory` once, no U+250C.
7. `recovery_signal_tests.rs`: next to `every_recovery_signal_recites_immediate_tasks_and_sandbox` (reads `recover(&crash_content(), &stage, &work_dir)`), add: a crash recovery signal with no memory contains the paragraph exactly once and `## Stage Memory` exactly once; a recovered `KnowledgeDistill` stage (set `stage_type`) contains `## Stage Memory` exactly once, does not contain `loom memory note` or `No memory entries are recorded`, and contains `Recorded memory entries are this stage's input`. Read the helpers in that file and reuse them; do not write memory files unless a test needs memory present (then see how `loom memory` journals are created in neighbouring tests, and if that needs a fixture you cannot run, skip that one case and say so in the report).

## Patterns

`recitation.rs::push_immediate_tasks` for the push-function shape. `semi_stable.rs` for the `concat!` const layout: copy the table const; do not paste a re-typed version.

## Traps

- The warning keys on `is_resumed()` and never on `memory_content.is_none()` alone; that is the turn-1 bug. Call `is_resumed()` once, in `push_stage_memory`; do not re-derive it.
- A recovery signal reaches the recitation through `recovery_format.rs`; a fresh signal through `format/mod.rs::format_signal_with_metrics`. Both must yield one section.
- A handoff file loom writes can itself contain a `## Stage Memory` heading (`fs/memory/export.rs`); tests count headings in signals built without such handoff text.
- `format/sections_contract_tests.rs` stays red (`signal_sections_keep_their_bytes`) until w1-baseline pass 2: expected, report it, do not edit it.
- `tests_brief_rendering.rs`, `tests_working_dir.rs` and `loom/tests/doctrine_guard_contracts.rs` stay unedited: the pinned strings are unchanged.
- No cargo or npm named in any new signal text.

## Check commands

```text
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib --no-run
cargo test --manifest-path loom/Cargo.toml --lib -- tests_cache recovery_signal_tests
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

If a fixture-backed test cannot run in your environment, report which; w1-baseline pass 2 runs the whole `orchestrator::signals::` module.

## Report

Files changed; test results; the byte length of the standard fresh signal's recitation section if you can print it; pins found outside your files; anything unresolved.

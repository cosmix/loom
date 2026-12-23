Read doc/plans/briefs/rebuild-cleanup/common.md first, in full. Its rules and orphan classes bind this brief.

# cleanup-doctrine / signal-text

Lane: codex sol; common.md rule 15 binds you. Estimate: 20 minutes.

## Problem

The stage signal and the stable prefixes of loom are doctrine too: constants and functions under loom/src/orchestrator/signals/ render sentences an agent reads at the start of every stage. Plans 1 to 4 of the execution-rebuild program each rewrite, in their own doctrine stage, the sentences they make false in the signal text they own. This worker sweeps what those stages left in the non-test files of that directory, for the members of classes K1 to K5 (common.md, "Orphan classes"), deletes or rewrites each one, and deletes the code that only served a deleted sentence. It carries no frozen list: this brief gives the map, the procedures, the commands and the rules. The map, the sentinels and the ceilings below were read again at a70818d95, after plans 1 to 4 merged; anything that names 3d7d3271f is older. Treat each as a hint, read each range again at the stage base, and anchor every edit by symbol or sentinel phrase, never by line number.

## Files you own

- under loom/src/orchestrator/signals/: the subdirectories cache/, contract/, format/, generate/, merge/ and tests_dependency_harness/ whole, and every top-level file the plan's unit `signal-text` lists. That is the code that holds or renders signal text, the four golden fixtures under format/fixtures/, and the tests of that code (for example format/budget_tests.rs, format/codex_golden_tests.rs, v2_section_tests.rs, units_section_tests.rs, tests_cache.rs, verdict_doctrine_contract_tests.rs)
- doc/evidence/execution-rebuild/cleanup/signal-text.md

You do not own the doctrine pin tests of that directory. The worker `pins` owns the test files that read a template, a skill, an agent body or the preamble, the retired-phrase ledger and the directory tests_doctrine/; the worker `ceilings` owns tests_size.rs and exit_doctrine_contract_tests.rs; tests_doctrine_commands.rs is with `pins` too; worker_core_contract_tests.rs is frozen. List the pin files at the stage base and leave them alone:

```sh
rg -l 'test_prose|include_str!' loom/src/orchestrator/signals | rg '(^|/)(tests_[^/]*|test_[^/]*|[^/]*_tests)[.]rs$|/tests_doctrine/' | rg -v '/format/' | sort
```

A file of the directory that neither this list nor the plan's units name was added by an earlier plan after this brief was written: it is yours when it holds signal code or tests only signal code, and you say so in your evidence file.

A deleted sentence or function takes its own tests with it in the same edit (common.md, rule 5): a test of signal code that asserts the deleted text, in a test file or in an inline "mod tests" block, is yours to change. A pin file that asserts it is the `pins` worker's: name it under "Pins to follow".

Never edit: the pin files, CLAUDE.md.template, AGENTS.md.template, skills/**, agents/**, commands/**, README.md, loom-hooks/**, anything outside loom/src/orchestrator/signals/ and your evidence file. A member outside your files goes under "Outside my files" in the evidence file.

Read only: doc/plans/briefs/rebuild-cleanup/common.md, doc/evidence/execution-rebuild/cleanup/template.md, doc/plans/execution-rebuild/index.md.

## Order of work

1. Derive. Run K1 to K5 on the stage base and write every member with its proof into the evidence file before you edit anything (common.md rule 2).
2. Edit one member at a time by the decision rule. Delete the code that served only a deleted sentence in the same edit as its call site.
3. Prove. Re-run each class's command; the counts go into the evidence file. Then the Check section.

Run every command from the repository root. Scratch files go under the directory named by LOOM_SCRATCH_DIR, or TMPDIR when unset, never in the repository:

```sh
S="${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}"
OWN=$(fd -t f -e rs . loom/src/orchestrator/signals | rg -v '(^|/)(tests|tests_[^/]*|test_[^/]*|[^/]*_tests)(\.[a-z]+)?(/|$)|/brief_tests_' | sort)
```

The commands below pass "$OWN" unquoted to rg, so that each path is one argument; this is safe because no path holds a space.

## Map: where signal text lives (read at a70818d95)

Use loom map --outline <file> for the symbols and read the range of each constant. Lines are wc -l; a production file is capped at 400 lines, inline test blocks included.

| File | Lines | Agent-facing text it holds |
| --- | --- | --- |
| cache.rs | 319 | CODE_STAGE_GATE, IV_STAGE_GATE, CODE_STAGE_REVIEW, DOC_STAGE_GATE, DOC_STAGE_REVIEW (the gate and review arguments of the commit timing rules); generate_stable_prefix; INTEGRATION_VERIFY_OVERRIDE and its prefix; the knowledge-distill prefix with append_distill_gather_steps and append_distill_write_steps; generate_knowledge_stable_prefix; stable_prefix_for |
| cache/blocks.rs | 144 | KNOWLEDGE_CONSUMPTION_CONTRACT, BINDING_RULES_POINTER, LOAD_ORCHESTRATION_SKILL, ORCHESTRATOR_GATE (the gate sentence of the standard prefix), append_gate_completion_header, append_adversarial_review, append_review_dimension_details, append_path_boundaries, append_no_verify_block, append_subagent_ceiling_block, append_isolation_boundaries_simple, append_execution_rules_header |
| helpers.rs | 395 (near the cap) | CONTEXT_CEILING_HANDOFF, GATE_WAITS_RULE, append_commit_timing_rules, commit_command_rule, the knowledge commit and mission helpers, append_settled_completion_rules, STAGE_EXIT_RULES, append_completion_rules; the rest is signal file plumbing (write, parse); an inline tests block follows |
| v2_section.rs | 163 | append_frozen_contracts, append_frozen_contract_commands |
| v2_section_review.rs | 228 | REVIEW_ORDER, IV_REVIEW_ORDER_NOTE, LOGIC_PROBE_BULLET, append_review_gate, append_dispute_commands, append_carried_findings, append_reviewer_suggestions |
| format/helpers.rs | 396 (near the cap) | format_subagent_timeout_section, stall_consequences, STALL_HOLDS, append_stage_end_sequence, append_package_cache_note; the rest formats handoffs and dependencies; an inline tests block follows |
| format/budget.rs | 63 | format_model_budget_section (the "## Model Budget" section: one line per provider with a fresh quota window), current_model_budget, push_model_budget; no routing text is left |
| format/codex.rs | 122 | CODEX_LANE, format_codex_implementers_section, codex_lane_warning |
| format/native_doctrine.rs | 66 | the doctrine shared by the Codex and agy lanes: NATIVE_UNITS, push_native_doctrine, push_unavailable_fallback, the NativeLane type with its four tokens |
| format/agy.rs | 59 | AGY_LANE, format_agy_implementers_section, agy_lane_warning; its tests are in format/agy_tests.rs |
| units_section.rs | read it | append_units_section (the "## Units" section); its tests are in units_section_tests.rs |
| contract.rs | 385 (near the cap) | generate_contract_signal, format_contract_signal, append_stage_context, append_contracts, append_harness, append_scaffold, append_skills |
| contract/rules.rs | 88 | WRITING_RULES, append_rules, freeze_rule, closing_rules |
| knowledge.rs | 268 | generate_knowledge_signal, format_knowledge_signal_content, push_immediate_tasks, the criteria and files section |

Other owned files that hold sentences (found with the count below): format/sections/semi_stable.rs, format/sections/dynamic.rs, format/sections/recitation.rs, format/sandbox_section.rs, section_formatters.rs, generate/*.rs, merge.rs, merge_launch.rs, recovery_format.rs, parse.rs. Count the string literals of 80 or more characters per file to see where text lives at the stage base:

```sh
rg -c '"[^"]{80,}' $OWN | sort -t: -k2 -rn | head -30
```

Files within 20 lines of the 400-line cap at a70818d95: format/helpers.rs (396), helpers.rs (395), generate.rs (388), contract.rs (385) and merge.rs (381). Re-measure with wc -l $OWN | sort -rn | head. An edit that adds a line to one of them first removes a line or moves a block; deletions only help.

## K1: removed commands

tests_doctrine_commands (loom/src/orchestrator/signals/tests_doctrine_commands.rs) resolves every loom command in the templates, the skills, the slash commands and the hook scripts. It does not read signal text. For your files the same check runs by hand against the worktree's own build. The first call compiles loom; give it a long timeout. Never use the installed loom on PATH, which predates this program.

```sh
awk '/^### Command scan/{s=1} s&&/^```sh$/{p=1;next} /^```$/{if(p)exit} p' doc/plans/briefs/rebuild-cleanup/common.md > "$S/command-scan.sh"
. "$S/command-scan.sh"
loom_scan $OWN
wc -l < "$S/loom-checked.txt"
```

The scan (common.md, section "Command scan") walks the whole command path, to any depth, and joins a string literal that a trailing backslash continues over several source lines. "word:" lines are K1 members after you read the sentence; most are prose ("loom keeps") or a word cut by a line of source. Text built with concat! pieces is not joined: read those literals by hand. Proof of none remaining: the scan prints no "word:" line that survives reading.

## K2: removed flags

A flag a sentence attaches to a loom command must appear in that command's --help. The same scan prints a "flag:" line for each that does not, bracketed flags included; for `loom stage units amend` in units_section.rs it checks --owns, --creates and --changes. Before you act on a line, check that the flag belongs to that command. A flag on a line of its own after a concat! piece is checked by hand. The evidence file holds the number of flags checked and each unresolved example. Every removed flag string goes into the Retired strings block as the whole pair. Proof of none remaining: the scan prints no "flag:" line, apart from pairs kept with a reason; at a70818d95 it printed none for 93 flags.

## K3: removed names

A file path, environment name or symbol the program removed, still named in your files. Paths and environment names are proved from git by two acceptance commands of the stage, which read this directory and printed nothing at a70818d95: you run no git and derive neither list. Stage cleanup-code deletes one more file, loom/src/codex/limits.rs: search it with rg -n -F over $OWN.

Symbols: the deletion lists of the briefs of plans 1 to 4. List them with fd -t f -e md . doc/plans/briefs, read each plan's "Left for the doctrine stage", "Deletes" and "Leaves" sections, and search each symbol with rg -n -wF over $OWN. A text constant in your files that names an environment name, as a sentence an agent reads ("LOOM_STAGE_ID"), is a member only when the name left the tree; read the hit. Proof of none remaining: the rg commands print nothing for your files, apart from kept hits.

## K4: retired phrases

A sentence a doctrine stage of plans 1 to 4 retired that survives in your files. Each doctrine stage lists its retired sentinels; search them with rg -n -F -i over $OWN, case-insensitively, because signal text writes some of them in capitals ("WRITES FIRST IMPLEMENTATIONS ONLY" at 3d7d3271f).

The retired phrases of plans 1 to 4 are in doc/plans/briefs/rebuild-cleanup/retired-phrases.md, grouped by plan with the stage each came from. The finished plan files they were copied from are ignored by git, so a stage worktree does not hold them: read the list, never the plans. Write its phrases into $S/k4-sentinels.txt and search:

```sh
awk '/^```text$/ {p = 1; next} /^```$/ {p = 0} p' doc/plans/briefs/rebuild-cleanup/retired-phrases.md > "$S/k4-sentinels.txt"
rg -c '' "$S/k4-sentinels.txt"
rg -n -F -i -f "$S/k4-sentinels.txt" $OWN
```

The second line prints the count the list's first paragraph states.

A hit in the exit block stays (see "What the signal keeps"). Short sentinels match unrelated prose (four or more, vouch, kept pass, xhigh): read each hit in context; a hit with another meaning stays, and the evidence row says so. A short sentinel never goes into the Retired strings block.

Proof of none remaining: the rg prints nothing for your files, apart from kept hits.

## K5: unread doctrine

A sentence in your files that tells a session inside a loom stage to take a decision the daemon takes after plans 1 to 4, and that no session outside a loom plan needs. The test is common.md, "Decisions the daemon owns": read each sentence of the text constants in the map above and ask which row of that table hands the decision to a session. A sentence that states a rule every session obeys (the path boundaries, the no-verify rule, the commit rule) is not K5. A sentence that tells the main agent when to check, wait, spawn in waves, route by quota or pick a rung is K5 when the table says the daemon does it.

Common.md, section "Decisions the daemon owns", lists four operator decisions of 2026-12-20 under the table. Two decide members in your files: a sentence that states six workers as a cap on a provider, a plan or a stage, or that tells a session to keep workers few to save spawns, is retired (the authoring guidance of about six workers per stage stays); and every sentence about who spawns must agree that only a stage's main agent, or a lead engineer it spawned, creates subagents, and that worker agent types are leaves.

Candidate sentences at a70818d95, as hints. Search each sentinel with rg -n -F over your files and read the hit in its function. The routing, cap, wave, sizing and "re-checked with" sentences of 3d7d3271f are gone from the tree.

| Where | Sentinel | What to decide |
| --- | --- | --- |
| cache/blocks.rs ORCHESTRATOR_GATE, cache.rs CODE_STAGE_GATE, IV_STAGE_GATE, CODE_STAGE_REVIEW, helpers.rs GATE_WAITS_RULE (the gate text) | "The gate runs itself"; "The gate waits until review is clean" | plan 1 (decision E4): the first is required by a contract of plan 1 and stays; whether the second hands the session the gate's timing is read against the daemon's gate start |
| v2_section_review.rs REVIEW_ORDER and IV_REVIEW_ORDER_NOTE (the review-order block), LOGIC_PROBE_BULLET | "Review order (plan v2)" | plans 1, 2 and 4 rewrote it; a literal block shared with the orchestration skill (Trap 3) |
| format/budget.rs, the "## Model Budget" section | "## Model Budget" | yours to decide: does a session act on the lines once the daemon places units. The functions stay when `loom usage --quota` calls them (`loom/src/commands/usage/quota.rs`); README.md and the orchestration skill say the section directs nothing, so a deletion lists both under "Outside my files" |
| format/native_doctrine.rs NATIVE_UNITS | "THE DAEMON STARTS EVERY" | plan 4 wrote it; a contract of plan 4 requires its starter sentence, the fix request, the probe and the status command |
| format/helpers.rs format_subagent_timeout_section, stall_consequences, STALL_HOLDS | "loom subagents watch"; the stall and timeout sentences | integration-verify and knowledge stage sessions still wait by the watch; a sentence only a daemon-run standard stage reads is a member |

A K5 member that survives the earlier doctrine stages goes by the decision rule. The proof for K5 is the one in common.md: the member's sentinel is in doctrine.retired.txt (the worker `pins` merges your Retired strings block into it) and the retired-phrase ledger of the tree (RETIRED_PHRASES, defined in loom/src/orchestrator/signals/tests_doctrine_blocks.rs) carries it. You do not edit the ledger: the pins worker does. List each sentinel you want in it under "Retired strings".

## What the signal keeps

common.md, T2, moves the end sequence and the dispute step out of the template into the stage signal's exit block, and T1 keeps the template's KNOWLEDGE-FIRST section byte for byte, equal to `KNOWLEDGE_CONSUMPTION_CONTRACT` in the stable prefix. The template now points to the exit block. Check that each text below is present, and change none. `KNOWLEDGE_CONSUMPTION_CONTRACT` says a wrong claim is corrected "per Rule 12's stale-knowledge table": the template keeps that table, so the clause stays, and a test holds the constant equal to the template's section. A K1 to K4 member inside the constant is reported to the stage's main agent, who gives the same replacement text to you and to the `template` worker.

Plan 2's contract file `verification_core_doctrine_contract_tests.rs` asserts `due for review` on the Review Gate section of the signal. The sentence says how a fix is reviewed and is no member of any class: keep it.

| Kept text | Where at a70818d95 | Presence check |
| --- | --- | --- |
| the exit block: the sentence beginning "When the stage cannot finish", with the dispute commands and the verdict wait | helpers.rs, STAGE_EXIT_RULES, appended by append_completion_rules | rg -n -F "When the stage cannot finish" loom/src/orchestrator/signals/helpers.rs |
| the host job states and the rule to run loom stage complete alone | helpers.rs, append_completion_rules | rg -n -F "Host job:" loom/src/orchestrator/signals/helpers.rs |
| the stage end sequence recap | format/helpers.rs, append_stage_end_sequence | rg -n -F "Stage end sequence" loom/src/orchestrator/signals/format/helpers.rs |
| the knowledge reading contract | cache/blocks.rs, KNOWLEDGE_CONSUMPTION_CONTRACT, pushed by append_execution_rules_header and read by tests_doctrine_prefixes.rs | rg -n -F "KNOWLEDGE_CONSUMPTION_CONTRACT" loom/src/orchestrator/signals/cache/blocks.rs |

Run each presence check and write its output into the evidence file. A kept text that is missing is reported to the stage's main agent and never re-added from memory: the sentence the template points to is the one the earlier doctrine stage wrote, and only the main agent knows where it moved. A K1 to K4 member inside a kept text goes under "Outside my files" with its sentinel, and you leave the text alone.

The unit `orchestration-skill` demotes two headings of the orchestration skill. The comment in format/helpers.rs that cites "`## Rule 6 — Subagents`" becomes "`### Rule 6 — Subagents`"; find any other with rg -nF -e "Rule 6 — Subagents" -e "Rule 7 — Model allocation" $OWN.

## Decision rule per hit

For each member, in this order:

1. Delete the sentence, when no session needs it.
2. Rewrite it to the current truth, when a session still needs the idea. Read the truth from the worktree's own build or code (the help of the command, or the code the sentence describes) and quote the source in the evidence row. A rewrite names no more than the old sentence did.
3. Keep it, and say why in the evidence row and under "Kept". History in a comment or a doc comment ("was", "used to", "supersedes") is not allowed in signal text or its comments: delete it.

Signal text is read by agents of every language: a sentence written for one toolchain gets two more ecosystems beside it or is restated without a tool (common.md, rule 7).

## Code that served only a deleted sentence

A format function or constant whose only job was a sentence you deleted goes in the same edit as its call site, when both are in your files. Find them:

- after the deletion, run cargo check --manifest-path loom/Cargo.toml --lib and read the dead-code warnings for your files (private and pub(crate) items with no caller are reported);
- for an item that is pub or pub(super) and so evades the warning, run loom map --impact <symbol> and rg -n -w <symbol> loom/src loom/tests (the graph may miss files changed after it was built, so the rg decides);
- a reader outside tests counts; a test that only asserts the deleted text does not (it goes with the item: by you when the test is in your files, by the pins worker when it is a pin file).

An item whose caller or test sits in a file you do not own goes under "Outside my files" with its symbol and the file, and is not deleted by you. The stage's main agent hands it to the owner. An item you delete goes into the Retired strings block when its name has an underscore or :: and no kept sentence contains it.

## Byte ceilings: this worker only shrinks

Prefixes and signals have byte ceilings in the tests. At a70818d95:

| Ceiling | Value | File |
| --- | --- | --- |
| STABLE_PREFIX_MAX_BYTES (generate_stable_prefix) | 8,346 | loom/src/orchestrator/signals/tests_size.rs |
| STANDARD_PREFIX_CEILING (the same prefix, written apart so a raise elsewhere makes no room) | 8,346 | loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs |
| STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES (stable prefix plus semi-stable section) | 9,830 | tests_size.rs |
| PLAN_OVERVIEW_MAX_BYTES | 4,096 | tests_size.rs |
| CLAUDE_MD_TEMPLATE_MAX_BYTES and ORCHESTRATION_SKILL_MAX_BYTES | 21,542 and 32,134 | tests_size.rs (not your files) |

You never raise, lower or edit a ceiling: the workers `ceilings` and `pins` set them to the measured size. Your edits to the prefix, to the semi-stable section and to the plan overview text may only shrink them or leave them unchanged. A rewrite that grows a prefix is wrong: delete a sentence elsewhere in the same function. Read the ceilings again at the stage base; plans 1 to 4 and the template worker may have moved them.

## Evidence

doc/evidence/execution-rebuild/cleanup/signal-text.md, with:

- A table, one row per member: class (K1 to K5), file and symbol (plus sentinel), the proof command with its output count, the action (deleted, rewritten to the new text, code deleted with its call site, kept and why), and for a rewrite the quoted source of the new truth.
- "Class counts": for each class the command that listed it and its count before and after. A class with no member is recorded as empty with the command that showed it.
- "What the signal keeps": the four presence checks and their output.
- "Outside my files": each member or orphaned item in a file you do not own, with the path, the symbol or sentinel and the owner you think it belongs to.
- "Kept": each member kept, with the reason.
- "Pins to follow": each deleted or rewritten sentence or item that a pin file asserts, as the old fixed string. Find them with rg -n -F "<old string>" loom/src loom/tests before you delete: a hit in a pin file or in a test outside loom/src/orchestrator/signals/ means the pins worker changes that test, and you do not edit it; a hit in a test of your own files you change yourself and list as "followed".
- `## Retired strings`, a heading in exactly this form, with one fenced block of language `text` that holds only the strings (empty when there are none), one fixed string per line, for every sentence, name, flag, path or symbol you retired. Rules of common.md: no blank line; each string at least 12 characters, or a path with a directory part; no string a kept sentence also contains. The last worker of the stage merges the block into doctrine.retired.txt.

## Check

```sh
rustfmt --edition 2021 --check <each .rs file you edited>
```

rustfmt on the edited files only (the configuration of the repository applies from the file's directory; a file you did not edit is never formatted). Then, once, at the end of your work, a type check of the library without its test code:

```sh
cargo check --manifest-path loom/Cargo.toml --lib
```

The stage's main agent runs cargo build once after the wave, and the whole test build. Read the check's warnings for your files (unused imports, dead code): each is yours. cargo check --lib does not compile test code: when you changed a test of your own files, run that test module by name (cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::<module>), and read a compile error in a pin file as the pins worker's work to come, listed under "Pins to follow".

## Traps

1. Golden fixtures. loom/src/orchestrator/signals/format/codex_golden_tests.rs renders format_codex_implementers_section for four lane lists and states and compares each result with assert_eq against a fixture read by include_str!: format/fixtures/codex_native_only.txt, codex_native_codex_first.txt, codex_native_claude_first.txt and codex_unavailable.txt. The four tests are native_only_rendering_is_pinned, native_codex_first_rendering_is_pinned, native_claude_first_rendering_is_pinned and unavailable_rendering_is_pinned. No test or environment variable regenerates a fixture: a fixture is edited by hand. The fixtures and the test file are yours. The text in them is the output of codex.rs and native_doctrine.rs with the tokens ({name}, {upper}, {provider}, {plugin_rule}) substituted: when you delete or rewrite a sentence of those templates, make the same change in every fixture that holds it (rg -n -F "<sentence start>" loom/src/orchestrator/signals/format/fixtures), keeping the line breaks, the indentation of continuation lines and the final newline byte for byte. When the library test binary builds, run only these tests (cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::codex_golden_tests) and read the assert_eq left and right values for the residual difference; if it does not build because of a file you do not own, say so in the evidence file and leave the check to the main agent. The agy lane (format/agy.rs, agy_lane_warning and the sections it shares with native_doctrine.rs) has no golden fixture; the tests of the agy lane (agy_lane_contract_tests.rs and format/agy_tests.rs) are yours.
2. Inline test blocks. About 26 owned files carry an inline mod tests block (helpers.rs, format/helpers.rs, knowledge.rs, contract.rs and others). Those blocks sit in files you own, yet they are tests. Edit one only to follow your own change (a deleted function loses its inline test; an asserted sentence you rewrote changes in its assertion). List each such edit in the evidence file as "followed". The same holds for the test files you own; a pin file stays for the pins worker.
3. Literal blocks copied across surfaces (doc/loom/knowledge/patterns/doctrine-cross-surface.md) change on every surface in one edit. A constant of your files that is a byte-for-byte copy of a block in the orchestration skill, the template or a test (BLOCK-E and BLOCK-F in tests_doctrine_v2.rs are copies of REVIEW_ORDER and STAGE_EXIT_RULES) is changed with its copies in one stage: report the block to the main agent and leave it. The plan 1 doctrine stage edited those two blocks at their sources; confirm by reading before you report.
4. Rust string literals break a sentence over several source lines with a trailing backslash (which swallows the next line's indentation) or with concat! pieces. A short sentinel finds one line; replace the whole sentence across the continuations and keep the continuation style of the lines around it. A format! string with {} tokens keeps its argument count.
5. Sizes and splits. A production file stays under 400 lines and a function under 50. A deletion helps; a rewrite must not lengthen a file near the cap. Do not move code to a new file to make room: the stage deletes text and adds no module.
6. A text constant may be asserted word for word by a contract test (needles in `tests_doctrine*.rs`, `*_contract_tests.rs`, `sections_contract_tests.rs`, `tests_guidance_manifest.rs`). For a pin file the pins worker follows your edits through "Pins to follow", so the list must be complete: search before each deletion. An edit of an assertion in a test you own raises a test-integrity event at completion: list the file in your report.
7. No personal data, user names or absolute home paths in any file you write. Repository-relative paths only.
8. Writing rules apply to everything you write, signal text included: laconic, none of the stock words the repository's writing rule lists, no "not X but Y" constructions, no closing summary; every fenced block in the evidence file names its language.

## Return

A report of at most 300 words: files changed, counts per class before and after, the four presence checks, members under "Outside my files", pins to follow, and the result of cargo check --lib.

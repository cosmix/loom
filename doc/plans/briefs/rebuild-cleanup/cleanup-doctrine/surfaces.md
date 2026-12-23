Read doc/plans/briefs/rebuild-cleanup/common.md first, in full. Its rules and orphan classes bind this brief.

# cleanup-doctrine / surfaces

Lane: codex sol; common.md rule 15 binds you. Estimate: 20 minutes. Read doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md, section "What leaves, and where it lives", before you start: it lists what you receive.

## Problem

Plans 1 to 4 of the execution-rebuild program each rewrite, in their own doctrine stage, the sentences they make false on the surfaces that stage owns. Some sentences survive on a surface no doctrine stage owned, and some a stage left. This worker sweeps the skills, the agent bodies, the slash commands and the README for the members of classes K1 to K5 (common.md, "Orphan classes") and deletes or rewrites each one. It carries no frozen list of what to delete: this brief gives procedures, commands and the decision rule per hit. The sentinels of the K5 table were searched again at a70818d95, after plans 1 to 4 merged; every other figure was read at 3d7d3271f, before they ran. Treat each as a hint, read each range again at the stage base, and anchor every edit by heading, symbol or sentinel phrase, never by line number.

## Files you own

```text
skills/loom-plan-writer/**        the skill and its references
skills/loom-usage/**
skills/loom-code-review/**
skills/loom-skills/**
agents/**
commands/**
command-skills/**                 the command skills Codex and agy install; bodies mirror commands/
README.md
doc/evidence/execution-rebuild/cleanup/surfaces.md
```

The sweeps below run over all of skills/, so that a member in a language or domain skill is found: such a member is outside your files. List it under "Outside my files" with its path and line; integration-verify's fix worker takes it. At 3d7d3271f a search of the phrases plan 1 retires found none in those skills.

Never edit: CLAUDE.md.template, AGENTS.md.template, skills/loom-orchestration/**, any skill directory not listed above, loom-hooks/**, codex/**, agy/**, plan-plugin/**, anything under loom/ (tests included), anything under doc/ except your evidence file. A member outside these paths goes under "Outside my files" in the evidence file.

Read only: doc/plans/briefs/rebuild-cleanup/common.md, doc/evidence/execution-rebuild/cleanup/template.md (see "What the template hands you"), doc/loom/knowledge/architecture/skill-catalog.md, doc/plans/execution-rebuild/index.md.

## Order of work

1. Derive. Run K1 to K5 on the stage base and write every member with its proof into the evidence file before you edit anything (common.md rule 2).
2. Edit. One member at a time, by the decision rule below.
3. Prove. Re-run each class's command; the counts go into the evidence file.

Run every command from the repository root. Scratch files go under the directory named by LOOM_SCRATCH_DIR, or TMPDIR when unset, never in the repository. The commands below use S for that directory:

```sh
S="${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}"
```

## K1: removed commands

The test module orchestrator::signals::tests_doctrine_commands (loom/src/orchestrator/signals/tests_doctrine_commands.rs) resolves every loom command against the real CLI tree. Read the file first. It has four group tests and two self-checks:

| Test function | Scans | Yours? |
| --- | --- | --- |
| skill_commands_resolve | every .md file under each skills/loom-* directory (minimum 150 invocations checked) | yes |
| slash_command_commands_resolve | every .md file under commands/ (minimum 5) | yes |
| template_commands_resolve | CLAUDE.md.template and AGENTS.md.template (minimum 20) | the template worker's |
| hook_commands_resolve | the loom-hooks/*.sh scripts (minimum 10) | the hook workers' |
| resolver_self_check, hook_guidance_self_check | fixed strings | none |

The module reads only fenced shell blocks (info string bash, sh, shell, zsh or console) and inline code spans whose text starts with the word loom. A command written in plain prose is not read. agents/*.md and README.md are not scanned at all, so for them the command scan of K2 is the only check, of command words as well as flags.

Run only the two tests that cover your files:

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands::skill_commands_resolve
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands::slash_command_commands_resolve
```

A failure prints "unresolved loom commands:" and one line per member in the form "<group> <repo-relative file>:<line>: <command path>", for example a line that starts "skills skills/loom-usage/SKILL.md:253:". The group word is skills or commands. The file and line name the member; the last field is the command path the CLI lacks. The first run compiles the library test binary and takes minutes; give the call a long timeout. If the binary does not compile because of a file another worker is editing (the pins worker owns the test files of loom/src/orchestrator/signals), change nothing outside your files, finish your edits, record "K1 not run: test build broken by <file>" in the evidence file, and report the first error and the commands still to run. Proof of none remaining: both tests pass.

## K2: removed flags

A flag a sentence attaches to a loom command must appear in that command's --help. Run the command scan of common.md (section "Command scan") over your files; it also resolves the command paths of the files K1's tests do not read (README.md, agents/, command-skills/):

```sh
awk '/^### Command scan/{s=1} s&&/^```sh$/{p=1;next} /^```$/{if(p)exit} p' doc/plans/briefs/rebuild-cleanup/common.md > "$S/command-scan.sh"
. "$S/command-scan.sh"
loom_scan README.md $(fd -t f -e md . skills agents commands command-skills -E loom-orchestration)
wc -l < "$S/loom-checked.txt"
```

Each flag: line is a member once you have read the sentence and seen that the flag belongs to that command. Read each word: line: one that stands for a command is a K1 member, the rest is prose. The hidden command `loom plan hook` in README.md resolves in the scan and stays: README names it as internal. The evidence file holds the number of flags checked, each flag: line with its action, and each command the scan cannot resolve (one written with a variable such as "${LOOM_BIN:-loom}", a flag on the next line), checked by hand. A removed flag enters your "Retired strings" block only as the whole pair, `loom <command path> --flag`: the same flag may live on another command, and the integration-verify search runs over loom's source.

The proof of none remaining is the same scan printing no flag: line, apart from pairs kept with a reason. At a70818d95 it printed none.

## K3: removed names

A file path, environment name or symbol the program removed, still named in your files. Paths and environment names are proved from git by two acceptance commands of the stage, which printed nothing for your files at a70818d95: you run no git and derive neither list. Stage cleanup-code deletes one more file, loom/src/codex/limits.rs: search it with rg -n -F over your files.

Symbols: the deletion lists of the briefs of plans 1 to 4. List them with fd -t f -e md . doc/plans/briefs, read each plan's "Left for the doctrine stage", "Deletes" and "Leaves" sections, and search each symbol with rg -n -wF over your files. Read each hit before acting: a name that a sentence uses for another thing (a directory name in an example for another project) is kept with the reason.

Proof of none remaining: the rg commands print nothing for your files, apart from kept hits.

## K4: retired phrases

A sentence a doctrine stage of plans 1 to 4 retired that survives in your files. Each doctrine stage lists its retired sentinels; search them with rg -n -F over your files.

The retired phrases of plans 1 to 4 are in doc/plans/briefs/rebuild-cleanup/retired-phrases.md, grouped by plan with the stage each came from. The finished plan files they were copied from are ignored by git, so a stage worktree does not hold them: read the list, never the plans. Some phrases are shorter than the 12 characters a retired string needs (`vouch`, `kept pass`): search with them, and put into your "Retired strings" block only the longer sentence a hit came from. Write the phrases into one file in the scratch directory and search:

```sh
awk '/^```text$/ {p = 1; next} /^```$/ {p = 0} p' doc/plans/briefs/rebuild-cleanup/retired-phrases.md > "$S/k4-sentinels.txt"
rg -c '' "$S/k4-sentinels.txt"
rg -n -F -i -f "$S/k4-sentinels.txt" skills agents commands README.md --glob '!skills/loom-orchestration/**'
```

The second line prints the count the list's first paragraph states. The list ends with the hits read at a70818d95: in your files they are the `--contract` lines of README.md and references/v2-contracts.md, "vouch" and "xhigh" in README.md and "six workers" in the plan-writer skill, each with another meaning or kept on purpose.

Search is case-insensitive (-i), because some sentences write a sentinel in capitals. Short sentinels match unrelated prose: four or more, vouch, waves and kept pass all do (skills/loom-argocd and skills/loom-fluxcd use "waves" for sync waves). Read each hit in context. A hit that means something else stays, and the evidence row says so. A short sentinel never goes into the Retired strings block.

Proof of none remaining: the rg prints nothing for your files, apart from kept hits.

## K5: unread doctrine

A sentence in your files that tells a session inside a loom stage to take a decision the daemon takes after plans 1 to 4, and that no session outside a loom plan needs. The test is common.md, "Decisions the daemon owns": read each sentence of the plan-writer skill and its references, the agent bodies and skills/loom-usage/SKILL.md, and ask which row of that table it hands to a session. A sentence that teaches a plan author how to write a plan (shape, grounding, acceptance) is not K5: a plan author is a session outside the daemon. A sentence that tells the main agent of a running stage when to check, wait, spawn in waves, route by quota or pick a rung is K5 when the table says the daemon does it. A sentence a session outside a loom plan needs (what an agent type is for, the tiers, how to brief a subagent) stays; if it sits under a heading that implies a daemon-run stage, move it under a heading that says it applies outside one.

Common.md, section "Decisions the daemon owns", lists four operator decisions of 2026-12-20 under the table. Two decide members in your files: a sentence that states six workers as a cap on a provider, a plan or a stage, or that tells a session to keep workers few to save spawns, is retired (the authoring guidance of about six workers per stage stays); and every sentence about who spawns must agree that only a stage's main agent, or a lead engineer it spawned, creates subagents, and that worker agent types are leaves.

Candidate sentences at a70818d95, as hints. The headings and sentinels locate them; a sentinel of 3d7d3271f that the earlier plans removed is gone from the table.

| Where | Sentinel | What to decide |
| --- | --- | --- |
| skills/loom-plan-writer/SKILL.md, "## 4. Model Selection Per Stage (REQUIRED)" | Sizing rubric; Bundle within a tier | guidance for a plan author, which is no member; read for a sentence addressed to a running stage's main agent. The paragraph "Implementation lanes" is kept text: it is the home of the native model names that leave the template (the template brief, "Rules 4 to 7, sentence by sentence") |
| skills/loom-plan-writer/references/codex-implementers.md | the line that says to run loom check for the gate and then commit | gate timing (plan 1) |
| skills/loom-plan-writer/references/stage-sizing.md | Claude-only wave; Size Claude assignments | which sentences still address a stage without a unit queue |
| agents/loom-advisor.md | "Delegate exploration to `Explore` subagents"; "## Delegating Exploration" with its four bullets; "and Agent only for read-only `Explore` subagents" | a member, decided: a worker spawns nothing, read-only helpers included (common.md, "Who spawns"). Change the three places together. The first bullet becomes: "Name the sweep the orchestrator should run when a question needs one across many files: the question, the files or directories to search, and whether it needs behaviour read or paths located". Delete the section, and keep its last rule under "Constraints": a finding the diagnosis depends on is verified by reading the cited `file:line`. The clause on Agent goes. The front matter stays (Trap 7). List the sentence that starts "- Spawn only `Explore`" under "Pins to follow", and lifecycle_orientation.rs and _unit_queue.sh, whose comments say the advisor spawns Explore, under "Outside my files" |
| agents/loom-lead-engineer.md | wait lease; At most 3 subagents out at once; waves of | the daemon still queues this agent (common.md, rule 6): the limit of three is a question for the operator and stays; read the rest against the queue |
| skills/loom-usage/SKILL.md | when to run loom check; --force | gate timing (plan 1) |

Class K5 has a second kind of member in your files: a sentence about a construct plan 3 retired from the plan format. Once a plan carries typed units, the worker table and its six columns, the Tier cell with its `(why: <reason>)` form, the Files owned cell and the pre-STOP line on where every row starts are text about a table no plan has. Guidance on how to write a plan is otherwise no member. List them: Plan 3's migration skill text is kept (common.md, rule 6): the reference file skills/loom-plan-writer/references/converting-worker-tables.md, its row in the reference table of skills/loom-plan-writer/SKILL.md, and any sentence that names it. It tells how to convert an older plan's worker tables into units, so it names worker tables, their columns and the Tier cell on purpose. Never edit that reference file. The search below hits it; each such hit is recorded as "kept: migration skill text" and left, and none of its sentences gives a sentinel to the retired strings.

```sh
rg -n -F -e 'Files owned' -e 'Tier cell' -e 'Tier every row' -e 'worker table' -e 'Every row starts at' skills README.md agents commands
```

Read each hit against the unit schema as plan 3 left it (the plan-writer skill at the stage base teaches it): a sentence that still describes something a unit has (its lane, its `why`, its owned paths) is rewritten in the unit's terms where plan 3's doctrine did not already do so, and a sentence about the table alone is deleted. A contract test of plan 1 requires some of these words in the plan-writer skill: name each deleted or rewritten one under "Pins to follow" in your evidence file, so the `pins` worker changes the test.

Search each sentinel with rg -n -F over your files and read the hit in its section. A K5 member that survives the earlier doctrine stages goes by the decision rule. The proof for K5 is the one in common.md: the member's sentinel is in doctrine.retired.txt, and the retired-phrase ledger of the tree (RETIRED_PHRASES, defined in loom/src/orchestrator/signals/tests_doctrine_blocks.rs and imported by tests_doctrine/verify_guidance.rs) carries it. You do not edit the ledger: the pins worker does. List each sentinel you want in it under "Retired strings".

## Decision rule per hit

For each member, in this order:

1. Delete the sentence, when no session needs it.
2. Rewrite it to the current truth, when a session still needs the idea. Read the truth from the worktree's own build or code (cargo run --quiet --manifest-path loom/Cargo.toml -- <command> --help, or the code the sentence describes) and quote the source in the evidence row: the help line, or the file and symbol. A rewrite names no more than the old sentence did.
3. Keep it, and say why in the evidence row and under "Kept". History under a heading that is plainly history (what used to be, "was", "supersedes", a change log) is not allowed on a doctrine surface: delete it, never keep it as a note.

A hit in one of your files that is an example in one toolchain gets two more ecosystems beside it, or is restated without a tool (common.md, rule 7). A hit in a language or domain skill is outside your files: list it. A rule argued from one toolchain is restated in terms that hold for any runner. A skill's "## Loom Test Runner Adapter" section names the adapter and the single-test command for its language; those toolchain names are correct there and stay.

When a deletion removes a sentence another sentence refers to ("see above", "as in Section 5"), fix the reference in the same edit.

## What the template hands you

The template worker's evidence file, doc/evidence/execution-rebuild/cleanup/template.md, names sentences whose new home is one of your files. At the stage base the expected ones are the knowledge curation mechanics of Rule 12, for commands/distill.md: the tier-1 and tier-2 paragraph, the paragraph "Current truth only, outside the mistakes files.", the four numbered write steps for a session outside a stage, the knowledge-distill row of the stale-knowledge table and the sentence on `loom memory resolve`. At 3d7d3271f commands/distill.md carries the corrections-first rule, a short form of the current-truth rule, tier routing and the receipts; it lacks the write steps in full, the `loom knowledge annotate` and `loom knowledge sync` steps and the sentence that history belongs only in the mistakes files. Rules 1, 18 and 19 stay in the template and hand you nothing. The file may be written after you start: read it before your last edit, and again before you write your evidence file. Place each sentence where that file says, word for word, apart from the changes the next paragraph names. Before placing, search the target for a sentence that already says the same thing and extend that one. Each placed sentence gets an evidence row "received from template". If the file names a home outside your files, put it under "Outside my files".

Three places in commands/distill.md would contradict what arrives. The clause that INDEX.md regenerates by itself with nothing to run at the end becomes "every CLI write regenerates INDEX.md; after a direct edit run loom knowledge sync; end a batch with loom knowledge check". The steps for a session outside a stage stand in a paragraph of their own that starts "Outside a stage", after the paragraph on the hierarchical layout (the one that starts "If `doc/loom/knowledge/INDEX.md` exists"); the paragraph on the grouped worklist (`loom memory pending --group`) starts "In a stage". Lines 1 to 19 of the file keep their line numbers: a test reads lines 14 to 19 as the six routing bullets (`knowledge_skill_preserves_every_distill_routing_line` in loom/src/planning/guidance/tests.rs), so extend a paragraph above them on its own line, insert none and wrap none. And "belongs only there" in the sentence on history needs the mistakes files named in the sentence before it. Keep the literals `loom knowledge annotate`, `loom knowledge sync` and `belongs only there`, each on one line: wiring checks hold them.

Mirror every body line you change in commands/distill.md, commands/address.md or commands/changelog.md into command-skills/loom-distill/SKILL.md, command-skills/loom-address/SKILL.md or command-skills/loom-changelog/SKILL.md, word for word: `command_skills_do_not_drift_from_their_commands` (loom/src/assets/tests/agy.rs) requires each line of the command in the skill, apart from a line that holds `$1`, "this command" or "your original plan". commands/pressure.md is exempt: its counterparts under codex/ and agy/ are texts of their own.

The unit `orchestration-skill` demotes two headings of the orchestration skill. In your files, change every citation of "`## Rule 6 — Subagents`" and "`## Rule 7 — Model allocation`" to "`### Rule 6 — Subagents`" and "`### Rule 7 — Model allocation`" under "Outside a daemon-run stage" (at a70818d95: commands/pressure.md, skills/loom-plan-writer/SKILL.md, its references parallelization.md and stage-sizing.md). List them with rg -nF -e "Rule 6 — Subagents" -e "Rule 7 — Model allocation" skills agents commands README.md; an anchor link stays as it is.

## Size

agents/*.md do not grow against the stage base. Record the bytes before you edit and after you finish:

```sh
wc -c agents/*.md
```

Put both listings into the evidence file under "Agent sizes". A file that would grow loses a sentence elsewhere in the same edit. README.md is exempt, and the skills shrink where a rewrite allows.

## Evidence

doc/evidence/execution-rebuild/cleanup/surfaces.md, with:

- A table, one row per member: class (K1 to K5), file and anchor (heading plus sentinel), the proof command with its output count, the action (deleted, rewritten to the new text, received from template, kept and why), and for a rewrite the quoted source of the new truth.
- "Class counts": for each class the command that listed it and its count before and after. A class with no member is recorded as empty with the command that showed it.
- "Outside my files": each member in a path you do not own, with the path, the sentinel and the owner you think it belongs to (codex/skills/loom-skills/SKILL.md, a hook, a test file, the template, the orchestration skill).
- "Kept": each member kept, with the reason.
- "Pins to follow": each deleted or rewritten sentence that a test may assert, as the old fixed string (see Trap 4).
- "Agent sizes": the before and after wc -c listing.
- `## Retired strings`, a heading in exactly this form, with one fenced block of language `text` that holds only the strings (empty when there are none), one fixed string per line, for every sentence, name, flag or path you retired. Rules of common.md: no blank line; each string at least 12 characters, or a path with a directory part; no string a kept sentence also contains. The last worker of the stage merges the block into doctrine.retired.txt.

## Check

Lint the markdown files you changed with markdownlint-cli2, from the repository root so that .markdownlint.json applies, without --fix. The repository lints every tracked markdown file except doc/plans/ and loom/tests/fixtures/ (loom/.githooks/pre-push; CONTRIBUTING.md, "Markdown lint"). Your files are in that set, so lint the ones you changed and nothing else:

```sh
web/node_modules/.bin/markdownlint-cli2 <each markdown file you changed> doc/evidence/execution-rebuild/cleanup/surfaces.md
loom test --timeout-secs 1200 -- cargo test --manifest-path loom/Cargo.toml --lib assets::
loom test --timeout-secs 1200 -- cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::
```

web/node_modules/.bin/markdownlint-cli2 is the binary the plan provisions (the acceptance of PLAN-tail-and-shape.md lints the same way); if it is absent, use bunx markdownlint-cli2. A non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran: report it, never treat it as a pass. Never pass --fix: it rewrites files you did not edit. The pin tests are run by the pins worker and the stage's main agent. Run K1's two tests and the two modules above when the library test binary builds, and nothing else of cargo.

## Traps

1. README hook list and counts. README.md, "Key Capabilities", subsection "Deterministic guardrails", lists hooks by name (loom-relay-stop.sh, git-add-guard, worktree-isolation, commit-filter, pre-compact.sh, session-start.sh and others, read at a70818d95), and the paragraph after the list says which names are built into the binary and which are scripts. Other sections hold counts or lists of hooks (rg -n -i 'hook' README.md lists them; "Installation", subsections "Project hook wiring" and "What Gets Installed", are the likeliest). No stage before you deletes a hook: stage cleanup-code deletes none. Never decide a hook is dead yourself. When integration-verify proves one dead, its fix worker edits this list (common.md, C1 and C2). Every hook the list names stays in it (common.md, T4).
2. Skills are embedded and catalogued, and no index needs a hand edit for a body change. loom/src/assets embeds skills/ as a directory (SKILLS and CODEX_SKILLS), loom/src/skills/index_catalog.rs reads skills/core-skills.txt, and the keyword index reads each SKILL.md front matter (name, description, triggers, keywords). A body edit touches no index. A front-matter edit changes the skill's trigger match: edit front matter only where a K1 to K5 member sits in it. This worker deletes no skill directory. skills/loom-skills/SKILL.md holds the catalog table, and doc/loom/knowledge/architecture/skill-catalog.md ("Language Skills for the Adapter Set and DetectedLanguage") says codex/skills/loom-skills/SKILL.md keeps the same rows verbatim because the Codex loader copies the table. agy/skills/loom-skills/SKILL.md keeps them too, and `every_loader_table_lists_exactly_the_catalogued_skills` (loom/src/assets/tests/agy.rs) compares the three. The two others are not yours, so edit no line that starts "| `loom-": record the needed row edit under "Outside my files", and the fix worker of integration-verify makes it in all three. The knowledge text says 65 rows; at 3d7d3271f both files held 66 lines that start with a loom- row, so count again before you rely on either figure.
3. Deleting a reference file. SKILL.md names its references as references/<name>.md, and loom/src/assets/tests/skill_references.rs asserts that every named reference is embedded and that sandbox.md and plan-template.md exist. Delete a reference file only when no file names it (rg -n -F "<name>.md" skills loom/src) and say so in the evidence row. Never delete references/plan-template.md, bookend-stages.md or v2-contracts.md: the v2 doctrine pins read them.
4. Pin tests read your files, so a sentence you change may be asserted. The pins worker follows each edit; tell it which: before you delete or rewrite a sentence, search rg -n -F "<old string>" loom/src loom/tests, and list under "Pins to follow" each sentence a test file contains. Do not edit the test. The tests that read these files at 3d7d3271f (rg -l 'loom-plan-writer' loom/src loom/tests, and rg -l 'README\.md' loom/src loom/tests, list them; the file names are the hint and the needles are in the files):

| Test file | Reads |
| --- | --- |
| loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs | the plan-writer skill, authoring-detail.md, parallelization.md, agents/loom-lead-engineer.md, agents/loom-advisor.md, README.md |
| loom/src/orchestrator/signals/allocation_contract_tests.rs | agents/loom-senior-software-engineer.md, agents/loom-lead-engineer.md, agents/loom-code-reviewer.md, the plan-writer skill |
| loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs | agents/loom-lead-engineer.md, the plan-writer skill, references/agy-implementers.md, README.md |
| loom/src/orchestrator/signals/tests_doctrine_v2.rs and v2_section_tests.rs | the plan-writer skill, references/v2-contracts.md, references/bookend-stages.md |
| loom/src/orchestrator/signals/tests_doctrine.rs and tests_doctrine_gate.rs | every agents/*.md file, references/plan-template.md |
| loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs and loom/src/planning/guidance/exploration_contract_tests.rs | references/codex-implementers.md, the plan-writer skill |
| loom/src/orchestrator/signals/test_prose.rs | the plan-writer skill, agents/loom-code-reviewer.md |
| loom/src/orchestrator/signals/logic_review_contract_tests.rs | agents/loom-logic-prober.md |
| loom/tests/routing_guidance_contracts.rs | agents/loom-software-engineer.md, the plan-writer skill, parallelization.md, authoring-detail.md, stage-sizing.md, codex-implementers.md (the phrases gpt-6.3-astra and "medium for a terra unit" stay; every worked table keeps a haiku row) |
| loom/tests/software_developer_contracts.rs, agent_tree_contracts.rs, token_optimization_contracts.rs, workflow_pin_contracts.rs | agent bodies |
| loom/tests/planning_guidance_contracts.rs | references/plan-template.md |
| loom/src/assets/tests/placement.rs, skill_references.rs, loom/src/assets/tests.rs | the plan-writer skill is embedded and installed; named references exist |
| loom/src/orchestrator/signals/: the files delegation_, agy_, tail_shape_, verification_core_ and native_units_doctrine_contract_tests.rs | README.md |

Read the needles of the tests for each file you edit before you edit it.
5. Literal blocks copied across surfaces (doc/loom/knowledge/patterns/doctrine-cross-surface.md) change on every surface in one edit. If a block of your files is a copy of a block in the orchestration skill or the signal text, report the block to the main agent and leave your copy: the worker that owns the original edits both in one wave.
6. skills/loom-plan-writer/SKILL.md is near 400 lines (388 at a70818d95) and 65 KB: a rewrite there must not lengthen it.
7. agents/*.md front matter (model, effort, tools) is read by code and tests: change a body sentence only.
8. No personal data, user names or absolute home paths go into any file you write, the evidence file included. Write repository-relative paths.
9. Writing rules apply to everything you write: laconic, none of the stock words the repository's writing rule lists, no "not X but Y" constructions, every fenced block names its language, no closing summary.

## Return

A report of at most 300 words: files changed, counts per class before and after, the K1 result or why it did not run, members under "Outside my files", pins to follow, and anything the template evidence file named that you could not place.

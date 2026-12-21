Read doc/plans/briefs/rebuild-cleanup/common.md first, in full. Its rules and orphan classes bind this brief.

# cleanup-doctrine / surfaces

Lane: agy neon, effort high; common.md rule 15 binds you.

## Problem

Plans 1 to 4 of the execution-rebuild program each rewrite, in their own doctrine stage, the sentences they make false on the surfaces that stage owns. Some sentences survive on a surface no doctrine stage owned, and some a stage left. This worker sweeps the skills, the agent bodies, the slash commands and the README for the members of classes K1 to K5 (common.md, "Orphan classes") and deletes or rewrites each one. It carries no frozen list of what to delete: this brief gives procedures, commands and the decision rule per hit. Every figure and sentinel below was read at commit 3d7d3271f, before plans 1 to 4 ran. Treat each as a hint, read each range again at the stage base, and anchor every edit by heading, symbol or sentinel phrase, never by line number.

## Files you own

```text
skills/loom-plan-writer/**        the skill and its references
skills/loom-usage/**
skills/loom-code-review/**
skills/loom-skills/**
agents/**
commands/**
README.md
doc/evidence/execution-rebuild/cleanup/surfaces.md
```

The sweeps below run over all of skills/, so that a member in a language or domain skill is found: such a member is outside your files. List it under "Outside my files" with its path and line; integration-verify's fix worker takes it. At 3d7d3271f a search of the phrases plan 1 retires found none in those skills.

Never edit: CLAUDE.md.template, AGENTS.md.template, skills/loom-orchestration/**, any skill directory not listed above, loom-hooks/**, codex/**, anything under loom/ (tests included), anything under doc/ except your evidence file. A member outside these paths goes under "Outside my files" in the evidence file.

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

The module reads only fenced shell blocks (info string bash, sh, shell, zsh or console) and inline code spans whose text starts with the word loom. A command written in plain prose is not read. agents/*.md and README.md are not scanned at all, so for them the K2 loop below is the only check, and a first command word that the CLI lacks is found by comparing the words after loom in those files with the output of subs_of "" (defined in K2).

Run only the two tests that cover your files:

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands::skill_commands_resolve
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands::slash_command_commands_resolve
```

A failure prints "unresolved loom commands:" and one line per member in the form "<group> <repo-relative file>:<line>: <command path>", for example a line that starts "skills skills/loom-usage/SKILL.md:253:". The group word is skills or commands. The file and line name the member; the last field is the command path the CLI lacks. The first run compiles the library test binary and takes minutes; give the call a long timeout. If the binary does not compile because of a file another worker is editing (the pins worker owns the test files of loom/src/orchestrator/signals), change nothing outside your files, finish your edits, record "K1 not run: test build broken by <file>" in the evidence file, and report the first error and the commands still to run. Proof of none remaining: both tests pass.

## K2: removed flags

A flag a sentence attaches to a loom command must appear in that command's --help. Read the help from the worktree's own build and never from the installed loom on PATH, which predates this program. The first call compiles loom; give it a long timeout. Subcommand words are told from prose words by the help text itself: starting at the root, the next word is a subcommand only when it appears in the "Commands:" list of the current help; the first word that does not appear ends the command path (it is prose or a positional argument), and the flag is checked against the help of the path found so far. The loop below does this and prints only the pairs whose flag the help lacks. It is POSIX sh. Its pattern is the pattern of common.md made stricter, so that two flags in one sentence are not read as one pair, and it accepts a placeholder such as <stage-id> or {id} between the command and the flag.

```sh
LOOM="cargo run --quiet --manifest-path loom/Cargo.toml --"
H="$S/k2-help"
mkdir -p "$H"
set -f
help_of() {
  f="$H/$(printf '%s' "ROOT $1" | tr ' /' '__').txt"
  [ -s "$f" ] || $LOOM $1 --help > "$f" 2>&1 < /dev/null
  cat "$f"
}
subs_of() {
  help_of "$1" | {
    in=0
    while IFS= read -r line; do
      case "$line" in
        Commands:*) in=1 ;;
        [A-Za-z]*) in=0 ;;
        "  "[a-z]*) if [ "$in" = 1 ]; then set -- $line; printf '%s\n' "$1"; fi ;;
      esac
    done
  }
}
rg -n -o --with-filename 'loom (([a-z][a-z0-9-]*|<[^>]+>|\{[a-z_]+\}) )+--[a-z][a-z-]+' \
    skills agents commands README.md --glob '!skills/loom-orchestration/**' |
while IFS=: read -r file num text; do
  flag="${text##* }"
  words="${text% *}"; words="${words#loom }"
  path=""
  for w in $words; do
    if subs_of "$path" | rg -qxF -- "$w"; then path="${path:+$path }$w"; else break; fi
  done
  help_of "$path" | rg -q -e "(^|[^a-z-])$flag([^a-z-]|\$)" \
    || printf '%s:%s: loom %s %s\n' "$file" "$num" "$path" "$flag"
done
```

Each printed line is a member: "<file>:<line>: loom <command path> <flag>". Before you act on one, open the sentence and check three things: the flag really belongs to that command (a sentence may attach it to a git or cargo command in the same line); the command path is the whole path (a help call that failed prints an error, and every flag then looks missing: rerun "$LOOM <path> --help" by hand); and the flag is not one the root help lists as global. A flag on a command written in a form the pattern misses (a variable such as "${LOOM_BIN:-loom}", a flag on the next line) is found by reading; the evidence file notes each miss. The evidence file lists the count of pairs checked, each pair that passed as present, and each removed one with its action. Every removed flag string goes into the Retired strings block. A removed flag enters your "Retired strings" block only as the whole pair, `loom <command path> --flag`: the same flag may live on another command, and the integration-verify search runs over loom's source.

The proof of none remaining is the same loop printing nothing, apart from pairs kept with a reason.

## K3: removed names

A file path, environment name or symbol the program removed, still named in your files. Derive the program base B and the lists as common.md gives them (section "Orphan classes"). A worker that gets no commit from these lines stops and reports.

```sh
A=$(git log --diff-filter=A --format=%H -- doc/plans/execution-rebuild/PLAN-tail-and-shape.md | tail -n 1)
M=$(git log --first-parent --merges --reverse --format=%H --extended-regexp --grep='^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into ' "$A"..HEAD | head -n 1)
B=$(git rev-parse "$M^1")
git diff --no-renames --diff-filter=D --name-only "$B"..HEAD | sort -u > "$S/deleted-paths.txt"
git grep -ohE 'LOOM_[A-Z0-9_]+' "$B" -- loom/src loom-hooks | sort -u > "$S/env-old.txt"
rg -oN --no-filename 'LOOM_[A-Z0-9_]+' loom/src loom-hooks | sort -u > "$S/env-new.txt"
comm -23 "$S/env-old.txt" "$S/env-new.txt" > "$S/env-removed.txt"
wc -l "$S/deleted-paths.txt" "$S/env-removed.txt"
```

Then search your files. A blank line in a pattern file matches every line, so confirm the lists hold none (the commands above write none):

```sh
rg -n -F -f "$S/deleted-paths.txt" skills agents commands README.md --glob '!skills/loom-orchestration/**'
rg -n -wF -f "$S/env-removed.txt" skills agents commands README.md --glob '!skills/loom-orchestration/**'
```

Rule for basenames. Search the full repository-relative path first. Add a bare file name only when it is distinctive by the list rules of common.md (at least 12 characters, or a name containing an underscore or a hyphen) and no file of that name still exists at HEAD:

```sh
git ls-files | while IFS= read -r p; do basename "$p"; done | sort -u > "$S/names-existing.txt"
while IFS= read -r p; do basename "$p"; done < "$S/deleted-paths.txt" | sort -u \
  | rg -x '.{12,}|.*[_-].*' | comm -23 - "$S/names-existing.txt" > "$S/names-removed.txt"
rg -n -wF -f "$S/names-removed.txt" skills agents commands README.md --glob '!skills/loom-orchestration/**'
```

A name such as mod.rs, tests.rs or SKILL.md never qualifies. Symbols: the deletion lists of the briefs of plans 1 to 4. List them with fd -t f -e md . doc/plans/briefs, read each plan's "Left for the doctrine stage", "Deletes" and "Leaves" sections, and search each symbol with rg -n -wF over your files. Read each hit before acting: a name that a sentence uses for another thing (an environment name another tool owns, a directory name in an example for another project) is kept with the reason.

Proof of none remaining: the rg commands print nothing for your files, apart from kept hits.

## K4: retired phrases

A sentence a doctrine stage of plans 1 to 4 retired that survives in your files. Each doctrine stage lists its retired sentinels; search them with rg -n -F over your files.

Plan 1 (read at 3d7d3271f). The stage id is doctrine, in doc/plans/execution-rebuild/PLAN-tail-and-shape.md (its file name carries a DONE- prefix once the plan is merged; find it with fd -t f 'PLAN-tail-and-shape' doc/plans/execution-rebuild). The description of that stage has a line that begins "AFTER THE WAVES:". Read it again; at 3d7d3271f its list of sentinels for decisions E1 to E5 is: Some of its sentinels are shorter than the 12 characters a retired string needs (`vouch`, `kept pass`; the contract lists add `1.25 times`): search with them, and put into your "Retired strings" block only the longer sentence a hit came from.

```text
STAGES ARE EXPENSIVE
as FEW subagents
Stage Necessity Test
Group small tasks into ONE subagent
four or more
beside the final review
Never run a second full
Ending your turn gets you replaced
returns its verdict
first implementations only
before the first review round
kept pass
vouch
same pieces as terra
FULL canonical gate VERBATIM
```

Quote that list into the evidence file as the known part, then add whatever the line holds at the stage base. The briefs of plan 1 hold more: its bundle is the directory `tail-and-shape` beside this plan's own bundle (list it with `fd -t f . doc/plans/briefs -g '*tail-and-shape*'` or by opening the briefs directory), and in it the settled-decisions file (its "Left for the doctrine stage" lists, E4 and E5) and the briefs of the doctrine stage. Each Sentinel column entry of their edit tables is a sentinel too.

Plans 2 to 4: the same line of each plan's doctrine stage. Find the plan files and the line:

```sh
fd -t f -e md . doc/plans/execution-rebuild
rg -n 'AFTER THE WAVES|retired sentinel|retired phrase' doc/plans/execution-rebuild
```

Each plan's file name carries a DONE- prefix by the time this stage runs. The doctrine stage is the stage that owns CLAUDE.md.template and skills/loom-plan-writer (its id is doctrine in plan 1; read the id in the others). If it has no line of that kind, take the retired sentences from the "Retired" or "Deletes" lists of that plan's doctrine briefs under doc/plans/briefs/<plan name>/doctrine/. Write the union of all plans into one file in the scratch directory, one fixed string per line, no blank line, and search:

```sh
rg -n -F -i -f "$S/k4-sentinels.txt" skills agents commands README.md --glob '!skills/loom-orchestration/**'
```

At 3d7d3271f these sentinels already hit your files: STAGES ARE EXPENSIVE, Stage Necessity Test, Group small tasks into ONE subagent, four or more and FULL canonical gate VERBATIM in the plan-writer skill and its references; beside the final review in references/v2-contracts.md and README.md; first implementations only in SKILL.md and README.md; before the first review round in skills/loom-code-review/SKILL.md and README.md; kept pass and vouch in README.md and skills/loom-usage/SKILL.md. The plan 1 doctrine stage rewrites the plan-writer rows on the files its briefs name; a hit that remains at the stage base is yours.

Search is case-insensitive (-i), because some sentences write a sentinel in capitals. Short sentinels match unrelated prose: four or more, vouch, waves and kept pass all do (skills/loom-argocd and skills/loom-fluxcd use "waves" for sync waves). Read each hit in context. A hit that means something else stays, and the evidence row says so. A short sentinel never goes into the Retired strings block.

Proof of none remaining: the rg prints nothing for your files, apart from kept hits.

## K5: unread doctrine

A sentence in your files that tells a session inside a loom stage to take a decision the daemon takes after plans 1 to 4, and that no session outside a loom plan needs. The test is common.md, "Decisions the daemon owns": read each sentence of the plan-writer skill and its references, the agent bodies and skills/loom-usage/SKILL.md, and ask which row of that table it hands to a session. A sentence that teaches a plan author how to write a plan (shape, grounding, acceptance) is not K5: a plan author is a session outside the daemon. A sentence that tells the main agent of a running stage when to check, wait, spawn in waves, route by quota or pick a rung is K5 when the table says the daemon does it. A sentence a session outside a loom plan needs (what an agent type is for, the tiers, how to brief a subagent) stays; if it sits under a heading that implies a daemon-run stage, move it under a heading that says it applies outside one.

Common.md, section "Decisions the daemon owns", lists four operator decisions of 2026-12-20 under the table. Two decide members in your files: a sentence that states six workers as a cap on a provider, a plan or a stage, or that tells a session to keep workers few to save spawns, is retired (the authoring guidance of about six workers per stage stays); and every sentence about who spawns must agree that only a stage's main agent, or a lead engineer it spawned, creates subagents, and that worker agent types are leaves.

Candidate sentences at 3d7d3271f, as hints. The headings and sentinels locate them. The plan named is the one expected to rewrite the sentence first; read it in doc/plans/execution-rebuild/index.md, sections "1. Tail and shape", "3. Compiled plans" and "4. Native units and admission" (subsections "Settled decisions" and "Proposed shape", and the doctrine bullet of each). The index has moved since this brief was written: find each by its heading.

| Where | Sentinel | Expected rewriter |
| --- | --- | --- |
| skills/loom-plan-writer/SKILL.md, "## 4. Model Selection Per Stage (REQUIRED)": the worker table and the tier text | Sizing rubric; Tier every row downward.; Bundle within a tier | plan 1 (decisions E2 and E3), then plan 3 (units replace the worker table) and plan 4 (ladders) |
| skills/loom-plan-writer/SKILL.md, "## 5. Parallelization Strategy" | STAGES ARE EXPENSIVE; Stage Necessity Test | plan 1 (decision E1) |
| skills/loom-plan-writer/references/parallelization.md | Codex waves follow dependencies; cap of 6; EXECUTION PLAN - HIERARCHICAL | plan 3 (worker table, foundation worker) and plan 4 (the fixed cap) |
| skills/loom-plan-writer/references/codex-implementers.md | Never slice a list of jobs into waves; the line that says to run loom check for the gate and then commit | plan 1 (gate), plan 4 (waves, ladder) |
| skills/loom-plan-writer/references/stage-sizing.md | Claude-only wave; Size Claude assignments by cost | plan 1 (its R-SIZING2 text), plan 4 |
| agents/loom-lead-engineer.md | wait lease; At most 3 subagents out at once; waves of | plan 4 (its doctrine bullet: confirm whether the exceptions still spawn this agent) |
| skills/loom-usage/SKILL.md | when to run loom check, --force after rounds, vouch | plan 1 |
| skills/loom-code-review/SKILL.md | before the first review round | plan 1, plan 2 (per-file coverage) |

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

The template worker's evidence file, doc/evidence/execution-rebuild/cleanup/template.md, names sentences whose new home is one of your files. At the stage base the expected ones are the knowledge curation mechanics of Rule 12, for commands/distill.md: the tier-1 and tier-2 paragraph, the paragraph "Current truth only, outside the mistakes files.", the four numbered write steps for a session outside a stage, the knowledge-distill row of the stale-knowledge table and the sentence on `loom memory resolve`. At 3d7d3271f commands/distill.md carries the corrections-first rule, a short form of the current-truth rule, tier routing and the receipts; it lacks the write steps in full, the `loom knowledge annotate` and `loom knowledge sync` steps and the sentence that history belongs only in the mistakes files. Rules 1, 18 and 19 stay in the template and hand you nothing. The file may be written after you start: read it before your last edit, and again before you write your evidence file. Place each sentence where that file says, word for word. Before placing, search the target for a sentence that already says the same thing and extend that one. Each placed sentence gets an evidence row "received from template". If the file names a home outside your files, put it under "Outside my files".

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
- "Retired strings": a fenced block with the language text, one fixed string per line, for every sentence, name, flag or path you retired. Rules of common.md: no blank line; each string at least 12 characters, or a path with a directory part, or a name with :: _ or - in it; no string a kept sentence also contains. The last worker of the stage merges the block into doctrine.retired.txt.

## Check

Lint the markdown files you changed with markdownlint-cli2, from the repository root so that .markdownlint.json applies, without --fix. The repository lints every tracked markdown file except doc/plans/ and loom/tests/fixtures/ (loom/.githooks/pre-push; CONTRIBUTING.md, "Markdown lint"). Your files are in that set, so lint the ones you changed and nothing else:

```sh
git diff --name-only --diff-filter=AM -- skills agents commands README.md | rg '\.md$' | xargs web/node_modules/.bin/markdownlint-cli2
```

web/node_modules/.bin/markdownlint-cli2 is the binary the plan provisions (the acceptance of PLAN-tail-and-shape.md lints the same way); if it is absent, use bunx markdownlint-cli2. A non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran: report it, never treat it as a pass. Never pass --fix: it rewrites files you did not edit. The pin tests are run by the pins worker and the stage's main agent. Run K1's two tests when the library test binary builds, and nothing else of cargo.

## Traps

1. README hook list and counts. README.md, "Key Capabilities", subsection "Deterministic guardrails", lists hooks by name (loom-relay-stop.sh, git-add-guard, worktree-isolation, commit-filter, subagent-verify-guard, pre-compact.sh, session-start.sh, plans-path-guard.sh), and the paragraph after the list says which names are built into the binary and which are scripts. Other sections hold counts or lists of hooks (rg -n -i 'hook' README.md lists them; "Installation", subsections "Project hook wiring" and "What Gets Installed", are the likeliest). The stage cleanup-code deletes hooks beside you and cannot touch README.md (common.md, C2: "the README hook list (reported to cleanup-doctrine)"). Never decide a hook is dead yourself. The stage's main agent hands you the hook names the code workers deleted: remove each from README.md and from your other files, and name the report that listed it. If no list has reached you when you finish, say so under "Outside my files", so that the main agent hands it over before the stage ends. A hook that no worker deleted stays in the list (common.md, T4 and C1).
2. Skills are embedded and catalogued, and no index needs a hand edit for a body change. loom/src/assets embeds skills/ as a directory (SKILLS and CODEX_SKILLS), loom/src/skills/index_catalog.rs reads skills/core-skills.txt, and the keyword index reads each SKILL.md front matter (name, description, triggers, keywords). A body edit touches no index. A front-matter edit changes the skill's trigger match: edit front matter only where a K1 to K5 member sits in it. This worker deletes no skill directory. skills/loom-skills/SKILL.md holds the catalog table, and doc/loom/knowledge/architecture/skill-catalog.md ("Language Skills for the Adapter Set and DetectedLanguage") says codex/skills/loom-skills/SKILL.md keeps the same rows verbatim because the Codex loader copies the table: a row edit in one file needs the same edit in the other, and codex/** is not yours. Record the needed edit under "Outside my files". The knowledge text says 65 rows; at 3d7d3271f both files held 66 lines that start with a loom- row, so count again before you rely on either figure.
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
| about twenty files under loom/tests (target_guard_contracts.rs, commit_gate_contracts.rs, doctrine_guard_contracts.rs and others) | README.md sections |

Read the needles of the tests for each file you edit before you edit it.
5. Literal blocks copied across surfaces (doc/loom/knowledge/patterns/doctrine-cross-surface.md) change on every surface in one edit. If a block of your files is a copy of a block in the orchestration skill or the signal text, report the block to the main agent and leave your copy: the worker that owns the original edits both in one wave.
6. skills/loom-plan-writer/SKILL.md is near 400 lines (397 at 3d7d3271f) and 54 KB: a rewrite there must not lengthen it.
7. agents/*.md front matter (model, effort, tools) is read by code and tests: change a body sentence only.
8. No personal data, user names or absolute home paths go into any file you write, the evidence file included. Write repository-relative paths.
9. Writing rules apply to everything you write: laconic, none of the stock words the repository's writing rule lists, no "not X but Y" constructions, every fenced block names its language, no closing summary.

## Return

A report of at most 300 words: files changed, counts per class before and after, the K1 result or why it did not run, members under "Outside my files", pins to follow, and anything the template evidence file named that you could not place.

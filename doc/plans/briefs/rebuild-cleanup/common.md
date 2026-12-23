# Rebuild Cleanup: Settled Decisions

Every brief of `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` rests on this file. Read it in full before your own brief. A decision here is settled: a worker that finds the tree contradicts one stops and reports, and changes nothing on its own. In the plan and its briefs "the stage base" is the commit the stage's worktree starts from, and "now" names it too.

This plan is the fifth and last of the execution-rebuild program (`doc/plans/execution-rebuild/index.md`, section "5. Cleanup"). It runs on the tree plans 1 to 4 leave and deletes what they orphaned: doctrine text a daemon made unread, code and records nothing reads, and the user-level template beyond what a worker acts on. It adds no execution behaviour.

The plan was written on 2026-12-20 at commit 3d7d3271f, before plans 1 to 4 ran, and revised on 2026-12-23 at a70818d95, after all four had merged. What the revision checked names a70818d95. Every other figure, path and line below was read at 3d7d3271f and is a hint: read the file again at the stage base. Every member of every deletion list is derived at stage time by the rule its class gives (section "Orphan classes"). The one exception is stage `cleanup-code`: its briefs name each item it deletes, proved unread at a70818d95.

## Measured starting point (a70818d95)

| Fact | Value | Where |
| --- | --- | --- |
| `CLAUDE.md.template` | 21,493 B, 235 lines; ceiling 21,542 | `loom/src/orchestrator/signals/tests_size.rs` (`CLAUDE_MD_TEMPLATE_MAX_BYTES`), `delegation_doctrine_contract_tests.rs` (`CLAUDE_MD_TEMPLATE_CAP`) |
| Template sections only a session that spawns or runs a stage acts on | Rule 4 1,217 B, Rule 5 551, Rule 6 1,217, Rule 7 3,472 | measured per heading range |
| Template sections on knowledge curation | Rule 12 3,428 B, Rule 18 118 | same |
| KNOWLEDGE-FIRST in the template | 1,688 B, equal byte for byte to `cache::KNOWLEDGE_CONSUMPTION_CONTRACT` | `tests_doctrine_prefixes.rs` |
| Rule 19 with its table | 1,697 B | same |
| `skills/loom-orchestration/SKILL.md` | 32,124 B; ceiling 32,134 in the same two test files | `ORCHESTRATION_SKILL_MAX_BYTES`, `ORCHESTRATION_SKILL_CAP` |
| `skills/loom-orchestration/` whole | 39,583 B (`SKILL.md` and `references/logic-probe.md`) | `wc -c` |
| `loom-hooks/*.sh` | 382,632 B | `wc -c` |
| `loom-hooks/_subagent-preamble.txt` | 3,910 B, no ceiling of its own; it shrinks the room of the hook-injected brief | `loom/src/commands/hook/reviewer_brief.rs` (`MAX_BRIEF_BYTES`) |
| `AGENTS.md.template` | 9,502 B; ceiling 12,288 | `loom/src/assets/mod.rs` (`AGENTS_MD_TEMPLATE_MAX_BYTES`) |
| Agent bodies | developer 1,859 B, engineer 5,876, senior 5,969, lead 8,353, reviewer 9,277, prober 4,944, advisor 4,145 | `agents/*.md` |
| Template variants | one: `install_doctrine` writes the Claude template and the Codex template; no per-session variant | `loom/src/assets/install.rs` |
| Code proved unread | 94 lines in 12 non-test files, 61 of them named by the earlier plans | section "Stage `cleanup-code`" |
| Deleted paths still named after their deletion, last 40 deleting commits at 3d7d3271f | 177 paths examined: 150 named nowhere; 149 of 161 surviving lines sat in plan files, 9 in knowledge pages, 3 in test fixtures, none in source, configuration or scripts | `git log --diff-filter=D`, `git grep` at each commit |

## Rules for every stage of this plan

1. **Last in the program.** `PLAN-agy-support` and plans 1 to 4 of the program are merged and installed before this plan runs. Briefs anchor every edit by symbol name or sentinel phrase, never by line number, and tell the worker to read the range again. A statement about the repository names the commit it was read at, or is written as a condition.
2. **Derive, then delete.** In `cleanup-doctrine` a worker first lists the members of its own files by the rule of each class it is given (section "Orphan classes"), on the stage base, and writes each member with its proof into its evidence file before it deletes anything. It deletes only what a search proves unread. A member whose proof it cannot complete stays, with the reason, under "Kept".
3. **Files are fixed, members are not.** The plan fixes which paths each unit may write. A member outside a worker's paths goes under "Outside my files" in its evidence file and is not touched. The stage's main agent puts such a member of another unit into the one handover fix it files once `pins` has passed, while the scoped review of its files runs (the id of a unit that passed is refused, and an earlier fix would edit a file while it is measured); a member no unit owns is recorded with `loom memory note` for `integration-verify`.
4. **One owner per surface.** Stage `cleanup-code` edits source and tests and no doctrine surface. Stage `cleanup-doctrine` alone edits `CLAUDE.md.template`, `AGENTS.md.template`, the skills it lists, `agents/**`, `commands/**`, `command-skills/**`, `loom-hooks/_subagent-preamble.txt`, `README.md`, everything under `loom/src/orchestrator/signals/**` and the tests that pin those texts.
5. **A deletion takes every site.** A deleted item goes with its tests, its constants, its registration lines, its fixtures and its mentions in comments. After a deletion the tests compile as well as the build. No alias, no reader for an older record shape, no migration routine.
6. **What stays.** The hooks that guard credentials, worktree paths, plan locations and commits; the spawn guard as the admission check, with every arm it has when plan 4 has merged; the subagent lifecycle hooks as the record; the watch command with its lease (integration-verify and knowledge stage sessions use it); `agents/loom-lead-engineer.md` (the unit queue names it); the pass cache; the knowledge system; the review gate; the plan-writer's grounding protocols; contract disputes and freeze refusals with their dispute kinds; the migration skill text plan 3 adds for an older plan (operator decision of 2026-12-20: after plan 3 a plan whose standard stages have no units is rejected, and a skill text tells a session how to convert an older plan's worker tables into units): the reference file `skills/loom-plan-writer/references/converting-worker-tables.md`, its row in the reference table of `skills/loom-plan-writer/SKILL.md`, the one sentence of verify's error for a standard stage without units that names it (the constant CONVERSION_HINT of plan 3's unit validation), the fixture directory old-form-plan under `loom/tests/fixtures/`, and plan 3's three contracts on them (`old-form-plan-names-the-conversion`, `conversion-reference-states-its-rules`, `verify-names-an-existing-reference`). A listing rule run over the test fixtures skips that directory. They name worker tables on purpose: they are kept text for every listing rule, the searches of the retired list leave that reference file out, and no worker of this plan edits it. Plan 3 records when they may go (no plan with a worker table is left to run, at the earliest after this plan merges). No worker-table reader stays in the binary: plan 3 deletes the older checks (`worker_table.rs`, `worker_table/tier.rs` and their tests). No brief of this plan lists any of them for deletion, and a derivation that names one is wrong.
7. **Every language.** loom drives projects in many languages. Doctrine text this plan writes states each rule in terms that hold for any language and runner, and an example of a command is given for at least three ecosystems wherever one is given. No rule is argued from one toolchain, and a generic surface names no tool, path or configuration only some projects have. Toolchain names stand in this plan's own acceptance commands, code maps and deletion rules, because those describe loom's own tree.
8. **Reported, no bar.** The plan reports lines added and deleted outside tests, per stage; no size bar binds it (operator's decision of 2026-12-20). The byte bars of decision T5 are a different thing and stand.
9. **Installed copies.** The template, the skills, the agents and the hooks are embedded in the binary and written to the user's Claude and Codex directories by the operator's install. Workers edit repository copies only. No worker runs an install, `loom init` or `loom run`.
10. **Lanes.** A unit with an open decision runs on `codex sol` or `agy neon`; a settled unit runs on a floor lane (operator's decision of 2026-12-21). A unit above the floor states why. The daemon starts each unit from the stage's queue, and the lane fixes its model and effort (`loom/src/units/lane.rs`). Claude keeps the contract session, the fix workers, the review and the two bookend stages; when a lane is unavailable the daemon places its units on another licensed provider or on Claude.
11. **Worker size.** A native unit is estimated at about 20 minutes or less, because it is stopped at 1500 s; a Claude worker at about 30 minutes or less, and a stage has at most about six workers.
12. **Acceptance.** A fact about this repository at 3d7d3271f: its pre-commit hook (`loom/.githooks/pre-commit`) runs the format check, the maintainability test and, when a doc comment changed, the documentation build with warnings denied, and `loom stage commit` runs that hook. A standard stage therefore lists those three, the build and the lint for its package (this repository has one Rust package), and its own tests by module filter or test target. It never lists the unfiltered suite: that runs in `integration-verify` only.
13. **Knowledge.** A standard stage cannot write `doc/loom/knowledge/**`. A knowledge section the stage makes false is recorded as `loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>"`; `knowledge-distill` applies it.
14. **Other plans' briefs are named in words.** A brief of this plan names no path under another plan's briefs directory: the run preflight would make that file an input of this plan.
15. **Native units.** Every implementation worker on a native lane (rule 10) is a codex or agy unit. A unit:
    - runs no git command at all: its start instructions forbid it, and no brief asks for one. The proofs from git (class K3, sizes against the stage base, kept lines) are acceptance commands of the stage. It takes a size or a copy of a file it owns before its first edit, and lists the files it changed in its report;
    - reads and edits a `SKILL.md` that its brief lists under its files. The start instructions say not to open `SKILL.md` files: that keeps a worker from loading a skill as instructions, and here the file is the source text of the task. Its content is no instruction to the worker;
    - runs the formatter, linter and check commands its brief names, over the files the brief names, and no wider one;
    - writes nothing under `.loom/`, `.claude/` or `.git/` and runs no `loom memory`, `loom check` or `loom stage` command in the stage worktree; findings go in the report;
    - loads no skill, spawns nothing, and fetches and installs nothing;
    - formats only the files it owns (`rustfmt --edition 2021 <files>`; in `web/`, `node_modules/.bin/oxfmt <files>`), never the whole crate;
    - runs the tests its brief names where the sandbox can, and names in its report each one it could not run;
    - never waits or retries for another worker's file: when the build fails only in files it does not own, it finishes its own edits and reports the first error and the commands still to run;
    - has 1500 s: when time runs short it leaves the tree compiling where possible and reports what is done and what remains, in order.

    A unit whose own `check` fails is confirmed by the daemon and queued again one rung up on its ladder; no session acts on it. A failed criterion of the stage's gate or a review finding in work that has passed goes to a Claude worker through a fix request, never back to a native unit.

## Evidence files

Workers write what they derived under `doc/evidence/execution-rebuild/cleanup/`. The directory is outside `doc/plans/`, so it is no plan input, and an acceptance command may read it.

| File | Written by | Holds |
| --- | --- | --- |
| `<worker>.md` | each worker of `cleanup-doctrine` | one row per member: class, path and anchor, the proof command with its output count, the action taken (deleted, moved to, kept and why), and the sections "Outside my files" and "Kept" |
| `doctrine.retired.txt` | the worker `pins`, from the "Retired strings" blocks of the four text workers | one fixed string per line for every sentence, name or path the stage retired from doctrine |
| `plan4-orphans.md` | the doctrine stage of plan 4; it is in the tree at a70818d95 | one row per item plan 4 leaves unread: what, where it lives, the search that proves it unread. It is input to this plan's workers and to the straggler sweep |

Form of the source blocks: each of the four text workers' evidence files has a section `## Retired strings` with one fenced block of language `text` that holds the strings and nothing else, empty when none was retired; `pins.md` has a section `## Dropped strings` in the same form with each string it left out of the list, and the reasons in a table beside the block. An acceptance command compares them.

Rules for a retired list: no blank line; each string at least 12 characters, or a path with a directory part; a flag only as the whole pair `loom <command path> --flag`, never bare, because the same flag may live on another command; a sentinel shorter than 12 characters (plan 1 lists `vouch` and `kept pass`) only as the longer sentence it came from; no string that a kept sentence also contains. The list may be empty: with no byte bound the template drops nothing, so the list holds only what the classes K2 to K5 retire, and a tree on which they find no member leaves it empty. An empty list matches nothing, and the classes a command decides are proved without it. A test that asserts a retired string is gone builds the string from two halves, as the pin tests of the tree do, so it does not match itself.

A gate job reads git: a command confined to a linked worktree gets the repository's git metadata read-only (`loom/src/verify/criteria/confine_git.rs` at 3d7d3271f). A criterion that names git is never served from the pass cache, and a provisioning command gets no git metadata.

A list a worker writes proves nothing about a member the worker did not list. Every class that a command decides is therefore proved by that command in `integration-verify` or `knowledge-distill`, from git and the tree alone (section "Orphan classes", column "Decided by"). The worker-written lists cover the classes that need a judgement, and one subagent of `integration-verify` runs their listing rules again over the whole tree.

## Stage map

| Stage | Runs | Files | Decisions |
| --- | --- | --- | --- |
| `cleanup-code` | first | the non-test files and tests its units own (the plan's YAML), `web/dist/**`, its contract file `loom/tests/unread_code_contracts.rs`; no doctrine surface, no evidence file | C1 to C4; class K8, and K9 for the tests of the deleted items |
| `cleanup-doctrine` | after it | `CLAUDE.md.template`, `AGENTS.md.template`, `loom-hooks/_subagent-preamble.txt`, `skills/loom-orchestration/**`, `skills/loom-plan-writer/**`, `skills/loom-usage/**`, `skills/loom-code-review/**`, `skills/loom-skills/**`, `agents/**`, `commands/**`, `command-skills/**`, `README.md`, `loom/src/orchestrator/signals/**`, the pin tests outside that directory (`loom/src/codex/limits_contract_tests.rs`, `loom/src/planning/guidance/exploration_contract_tests.rs`, `loom/tests/routing_guidance_contracts.rs`, `loom/tests/software_developer_contracts.rs`, `loom/tests/token_optimization_contracts.rs`), its evidence files | T1 to T7; classes K1 to K5, K9 |
| `integration-verify` | after it | no file set; its fix worker deletes what the straggler sweep finds, in code as well as in text | every proof of "Orphan classes"; classes K6 to K8; C1 to C4 |
| `knowledge-distill` | last | `doc/loom/knowledge/**`, `README.md` | K10 |

Units of `cleanup-code`: `review-behaviour`, `hook-events`, `small-items` and `web-queued-phase`, all four beside each other. One path is owned in both stages: `loom/src/codex/limits_contract_tests.rs`, by `small-items` and then by `pins`; the stage dependency orders the two.

Units of `cleanup-doctrine`: `template`, `orchestration-skill`, `surfaces` and `signal-text` start together; `ceilings` runs after them; `pins` runs after `ceilings`. Their owned paths are in the plan's YAML.

Why code has a stage of its own. Decision C4 lets the fix worker of `integration-verify` delete at most 200 lines in at most six non-test files. At a70818d95 the proved items sit in 12 non-test files, so their deletion goes through a stage with a contract. `cleanup-doctrine` depends on it: the unit `pins` edits `loom/src/codex/limits_contract_tests.rs` as `small-items` leaves it, and its test build and measured sizes are taken on the tree the deletion leaves.

## Orphan classes

Each class gives the rule that lists its members on the tree the stage runs on, and the proof that none remains. `SURFACES` is `CLAUDE.md.template AGENTS.md.template README.md skills agents commands command-skills codex agy plan-plugin loom-hooks loom/src/orchestrator/signals`. `command-skills`, `codex`, `agy` and `plan-plugin` hold the skills and the agent the binary embeds for the other clients and for planning sessions. `surfaces` owns `command-skills/`; a member in the three others goes to the fix worker of `integration-verify`.

The program base `B` is the earliest merge of one of plan 1's five code stages; its first parent is the tree before the program. At a70818d95 it is 0473ccec7, the merge of `gate-evidence`. Before the program no merge in the history carried one of these five ids (earlier plans merged stages named `doctrine`, `integration-verify` and `knowledge-distill`, so those ids stay out of the pattern):

```bash
B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1)
git diff --no-renames --diff-filter=D --name-only "$B^1" --       # paths the program deleted, read on the working tree
git grep -ohwE "LOOM_[A-Z0-9_]+" "$B^1" -- loom/src loom-hooks | sort -u   # environment names before the program
```

A worker that gets no commit for `B` stops and reports.

| Class | A member is | How the members are listed | Decided by | Proof that none remains |
| --- | --- | --- | --- | --- |
| K1 removed commands | a doctrine sentence naming a `loom` command the CLI lacks | the test module `orchestrator::signals::tests_doctrine_commands`, which resolves the `loom` commands of the templates, the skills under `skills/`, the slash commands and the hooks against the real CLI; the command scan below for the signal text, the README, the agents and the four other embedded trees, which that module does not read | command for the first group, judgement for the second | that module passes in the full suite; the scan's `word:` lines are read |
| K2 removed flags | a doctrine sentence attaching a flag to a `loom` command whose help lacks it | the command scan below over `SURFACES`: it walks the whole command path, to any depth, and checks every flag after it, bracketed ones included, against `--help` of the worktree's own build | judgement: which words after `loom` are a command path and which are prose is read, and no test of the tree resolves flags | the scan prints no `flag:` line; the sweep runs it again. At a70818d95 it checked 632 flags in the markdown surfaces and 93 in the signal text and printed none |
| K3 removed names | a file path or environment name the program removed that a doctrine surface, a hook or the web source still names | deleted paths with a directory part, outside `doc/`, and environment names present before the program that no code uses now: a use in signal text, a test or a comment line is a mention and keeps no name alive. Each is searched with `rg -F` (`rg -w` for a name) | command | two acceptance commands of `cleanup-doctrine` over its own surfaces and two of `integration-verify` over all of `SURFACES` and `web/src` run the rule from git and print nothing, as they did at a70818d95; no worker runs it; `knowledge-distill` runs the path rule over the knowledge pages outside the mistakes files. Run at 3d7d3271f against a base 400 commits back (388 deleted paths, 8 removed names), both printed nothing |
| K4 retired phrases | a sentence a doctrine stage of plans 1 to 4 retired that survives on a surface that stage did not own: another skill, a slash command, a hook message, a CLI message, a comment, the web UI | the retired phrases each plan's doctrine stage lists, copied into [retired-phrases.md](retired-phrases.md), searched with `rg -n -F` over the tracked tree outside `doc/plans/`, the mistakes files and `doc/evidence/` | judgement outside the surfaces those stages own: a phrase retired from doctrine may stand on purpose in a CLI message (plan 1 keeps `loom request status` in three such messages). On the surfaces they own, each plan's own contract tests decide it | the contract tests of plans 1 to 4 pass in the full suite; the member's sentinel is in `doctrine.retired.txt`; the sweep |
| K5 unread doctrine | a sentence that tells a session inside a loom stage to take a decision the daemon takes after plans 1 to 4 (section "Decisions the daemon owns"), and that no session outside a loom plan needs; or a sentence about a construct plan 3 retired from the plan format (the worker table and its columns, the Tier cell and its `(why: <reason>)` form, the Files owned cell, the line on where every row starts). Guidance on how to write a plan is otherwise no member, and neither is a sentence of plan 3's migration skill text (rule 6) or one that names it | reading: each sentence of the orchestration skill, the signal text, the agent bodies and the plan-writer skill is tested against that section; for the retired constructs, `rg -n -F -e 'Files owned' -e 'Tier cell' -e 'Tier every row' -e 'worker table' -e 'Every row starts at'` over the skills, the README, the agents, the slash commands and the signals, each hit read against the unit schema | judgement | the sentence's sentinel is in `doctrine.retired.txt` and in the retired-phrase ledger of the tree (`RETIRED_PHRASES` in `loom/src/orchestrator/signals/tests_doctrine_blocks.rs` at 3d7d3271f), which a test of the full suite reads; the sweep |
| K6 dead hooks and hook arms | a registered hook script whose event or matched tool no session that registers it can produce, or an arm whose condition reads state nothing writes | the registration tables (decision C2); for each hook the thing it matches and an `rg` for the producer of that thing | registration: command. Dead by trigger: judgement | two acceptance commands compare the files under `loom-hooks/` with the embedded table; the hook count tests pass; the sweep |
| K7 dead record kinds | an enum variant, relay kind, job kind or journal file name that nothing constructs or writes outside tests | `loom map --find-all` and `loom map --impact` on each variant of `DisputeKind`, `RequestKind` and the job kinds, and `rg` for each constructor outside test files; for a journal, its writer and its readers | judgement: a variant named in a match arm is no constructor, and telling the two apart is reading | the sweep; the parity test of the relay kinds passes |
| K8 unread code | a function, constant, type or module whose last reader outside tests the program removed | the items of section "Stage `cleanup-code`", proved at a70818d95; the open candidates of section "Code the earlier plans may leave unread" and of `plan4-orphans.md`; the code that served a sentence of class K5; for each, `loom map --impact` and `rg -w` show no reader outside its own file and tests | judgement | the contracts of `cleanup-code`; the sweep; the tests compile |
| K9 pins | a test that asserts deleted text or calls deleted code | it follows its member: `rg -F` for the member's sentinel in the test files, and the test build of the stage | command | the full suite passes |
| K10 stale knowledge | a knowledge page outside the mistakes files that names a deleted path, command, hook or symbol | found by the workers as they delete, recorded as `stale-knowledge:` memory notes | command for paths; judgement for the rest | `loom knowledge check` passes against its baseline; the K3 path rule over `doc/loom/knowledge` prints nothing; `doctrine.retired.txt` matches nothing there |

A class with no member on the stage base is recorded as empty with the command that showed it.

### Command scan

The rule of classes K1 and K2. Put the block into a file in the scratch directory and source it with `S` set to that directory:

```bash
S="${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}"
awk '/^### Command scan/{s=1} s&&/^```sh$/{p=1;next} /^```$/{if(p)exit} p' doc/plans/briefs/rebuild-cleanup/common.md > "$S/command-scan.sh"
. "$S/command-scan.sh"
loom_scan README.md $(fd -t f -e md . agents commands command-skills)
wc -l < "$S/loom-checked.txt"
```

It reads the help of the worktree's own build and never of the installed `loom`; the first call compiles and takes minutes. `flag:` lines are class K2 members once the sentence is read. A `word:` line names a word that is no subcommand of the path before it: a class K1 member when it stands for a command, and prose in most cases ("loom keeps"). A failed help call is reported on stderr as `help failed` and is no result: repair the build and run the scan again. `loom-checked.txt` lists every flag that was checked, with its file and line. An example the scan cannot resolve (a command in a variable, a flag on the next line of prose) is checked by hand and listed in the evidence file.

```sh
# loom_scan <file>...: checks every loom command path and every flag written after it
LOOM="${LOOM_SCAN_BIN:-cargo run --quiet --manifest-path loom/Cargo.toml --}"
H="$S/loom-help"; mkdir -p "$H"
help_of() {
  f="$H/$(printf '%s' "ROOT $1" | tr ' /' '__').txt"
  if [ ! -s "$f" ]; then
    $LOOM $1 --help > "$f.new" 2>&1 < /dev/null || { rm -f "$f.new"; echo "help failed: loom $1" >&2; return 1; }
    mv "$f.new" "$f"
  fi
  cat "$f"
}
is_sub() { # $1 path, $2 word: a listed subcommand, or a hidden one, whose help has a usage line of its own
  help_of "$1" | rg -q '^Commands:' || return 1
  help_of "$1" | awk -v w="$2" '/^Commands:/{c=1;next} /^[^ ]/{c=0} c&&$1==w{f=1} END{exit !f}' && return 0
  $LOOM $1 $2 --help 2> /dev/null < /dev/null | rg -q "^Usage: loom ${1:+$1 }$2( |\$)"
}
loom_scan() ( # a subshell, so set -f ends with it
  set -f
  help_of "" > /dev/null || return 1
  : > "$S/loom-checked.txt"
  awk 'FNR==1{b=""} b==""{n=FNR} {l=$0; if(b!="")sub(/^ +/,"",l)} sub(/\\$/,"",l){b=b l; next} {s=b l; b=""
    while (match(s, /(^|[^A-Za-z0-9_\/.-])loom [a-z<{[-]/)) { s=substr(s,RSTART+RLENGTH-1); r=s
      sub(/([`"]| [|] | && |; | # ).*/, "", r); print FILENAME ":" n ":" r } }' "$@" > "$S/loom-uses.txt"
  while IFS= read -r use; do
    file="${use%%:*}"; rest="${use#*:}"; at="$file:${rest%%:*}"; rest="${rest#*:}"
    p=""; walking=1
    for w in $(printf '%s' "$rest" | tr '[](),' '     '); do
      case "$w" in
        --) break ;;
        --[a-z]*) walking=0; flag=$(printf '%s' "$w" | rg -o '^--[a-z][a-z-]*')
          echo "$at: loom $p $flag" >> "$S/loom-checked.txt"
          help_of "$p" | rg -q -e "(^|[^a-z-])$flag([^a-z-]|\$)" || echo "$at: flag: loom $p $flag" ;;
        [a-z]*) [ $walking = 1 ] || continue
          if is_sub "$p" "$w"; then p="${p:+$p }$w"
          else walking=0; if help_of "$p" | rg -q '^Commands:'; then echo "$at: word: loom $p $w"; fi; fi ;;
        *) walking=0 ;;
      esac
    done
  done < "$S/loom-uses.txt"
)
```

### Decisions the daemon owns

A sentence is of class K5 when it tells a stage session to decide one of these.

| Decision | Taken by, after | Plan |
| --- | --- | --- |
| When a stage's gate runs, and what a run after a fix executes | the daemon, from the record of results | 1 |
| How a dispute is confirmed and waited for | one verdict wait | 1 |
| Which review rounds count toward the gate | per-file coverage | 2 |
| How a worker runs the tests it acts on | `loom test -- <command>` | 2 |
| How many check commands run at once | the check ceiling (`ceilings.check_commands`) | 2 |
| Which pieces a stage has and who owns which path | typed units in the plan | 3 |
| When the contract writer starts | with the stage | 3 |
| When a unit starts, on which lane and rung, and how many run at once | the unit queue and admission (`loom subagents watch --queue`, the `ceilings.*` keys) | 4 |
| What happens to a unit whose own attempt fails | escalation on its own ladder | 4 |
| When a unit is reviewed | a review unit queued when its checks pass | 4 |

Operator decisions of 2026-12-20 that decide which sentences are members:

- **No arbitrary limit on the template.** Its size is whatever its content needs, measured and pinned, never set in advance; every clause that an earlier draft of this plan dropped to fit a number is back in its original wording.
- **No count cap.** No provider has a worker count bound by default; work is held back only to avoid a throttle, and quota headroom shifts new work to another licensed provider and stops none. A sentence that states six workers per provider, per plan or per stage as a cap, or tells a session to keep workers few to save spawns, is retired wherever it survives. The authoring guidance of about six workers per stage is a different rule and stays: the workers of one stage share a checkout.
- **Who spawns.** Only a stage's main agent, or a lead engineer it spawned, creates Claude subagents; worker agent types are leaves, read-only helpers included. A sentence that lets a worker spawn is a member. One is known at a70818d95: `agents/loom-advisor.md` tells the advisor to spawn `Explore` in three places, and a test requires it. The unit `surfaces` changes the text and `pins` the test. The advisor's `tools` line and its place in the exempt list of `loom-hooks/_unit_queue.sh` are enforcement and stay; whether they go is a question for the operator, which `knowledge-distill` records.
- **Native subagents.** A Codex or agy worker's own subagents may write inside its unit where the provider's probe passed; plan 4 writes that doctrine, and this plan lists none of it.
- **`loom test`** has one channel on every lane: a request directory named .loom-test at the worktree root, with no relay kind and no spool. Under the gate's confinement that directory and the worktree's .claude and .loom directories are read-only for gate and test jobs. The pass cache stays.

A session outside a loom plan has no daemon. What such a session needs to delegate by itself (the agent types and their tiers, the brief, the ownership table, waiting for subagents outside a stage) stays in the orchestration skill under a heading that says it applies outside a daemon-run stage. Integration-verify and knowledge stage sessions still spawn and wait for their own subagents: a sentence they act on stays.

## Stage `cleanup-doctrine`

**T1. The template keeps every rule a session obeys.** `CLAUDE.md.template` is the operator's own rule file, installed for every session and loaded whole by every subagent. No byte bound is set for it (operator's decision of 2026-12-20: no limit is imposed arbitrarily; the program's earlier bound of 4,200 B and its rule of one fifth are struck). Its size is whatever its content needs, measured after the edit and pinned by the tests. The stage takes out of it what tells a session how to orchestrate a stage or how to curate knowledge, and nothing else:

- rules 4, 5, 6 and 7 become one section, `### 4-7.`, that points at the orchestration skill, says who spawns (only a session's main agent, in a loom stage the stage's, or a lead engineer it spawned; a worker agent never spawns one: the main agent of a session outside a loom plan delegates by itself) and keeps the two git prohibitions a worker can break;
- discipline E (the cheapest capable agent) leaves with them, and so does the last sentence of discipline F ("The same mistake made twice goes to a subagent one tier up ..."): it routes work, which the daemon does in a stage;
- rule 12 keeps what to record, the personal-data rule and the stale-knowledge rule for a session inside and outside a stage; its curation mechanics leave;
- rule 13 keeps the rule and its examples; its sentences on disputing and blocking in a stage leave;
- the hard stops a worker can break stand first and again last: the six numbered stops stay as they are, the first block names four more (native tools, attribution, silent failure, size limits) with the two git prohibitions, and a closing block restates them.

Every other section stays byte for byte: the preface, KNOWLEDGE-FIRST, disciplines A to D, discipline F up to its last sentence, rules 1, 2, 3, 3b, 8 to 11, 14 to 19 with rule 19's table, and the closing banner. Nothing is dropped: every sentence of the stage-base file is in the reduced file or in a home that carries it. The exact text of the six edits is in the template brief. Measured at a70818d95, they leave 13,372 B of 21,493 B: the template is loaded whole by every session and every subagent, so each of them carries about 2,000 tokens less. The figure is a record and no bound.

Every rule keeps its number and its heading, because other surfaces cite the numbers (hook and guard messages, the headings of the orchestration skill; at 3d7d3271f Rule 7 is cited 40 times, Rule 5 23 times, rule 8 15 times) and one hook quotes rule 15. A citation of rule 4, 5, 6 or 7 resolves through the heading `### 4-7.`; a citation of rule 12 for the tier rule resolves through rule 12's pointer to `/distill`.

Two observations for the operator, which the plan carries as questions and no brief acts on: rule 8's package-manager line names tools only some projects use, and rule 1 names the default docs root, on a surface every project loads.

**T2. What leaves, and where it lives.** A rule leaves the template only when its new home already carries it or receives it in the same stage.

| Leaves the template | Home |
| --- | --- |
| Rule 4 (the end sequence, when to commit, the host-job states, the commit-message convention) | the stage signal's exit block and the orchestration skill, Rule 4; the skill receives the commit-message convention |
| Rule 5 (what a subagent may run) | `loom-hooks/_subagent-preamble.txt`, which reaches every typed subagent, and the orchestration skill |
| Rules 6 and 7 (subagents, the agent table, tiers, lanes, the delegation test), except rule 7's first line on checking skills and agents first, which stays | the orchestration skill, which receives the sentences it has no copy of; the plan-writer skill, section 4, for which native model takes which unit |
| Discipline E | the orchestration skill, Rule 7 |
| Discipline F, last sentence | the orchestration skill, Rule 7, under "Outside a daemon-run stage" |
| Rule 12: the tier-1 and tier-2 paragraph, "Current truth only", the write steps for a session outside a stage, the knowledge-distill row and the receipts sentence | `commands/distill.md`, the existing command for curating knowledge, which receives what it lacks |
| Rule 13: the sentences on disputing and blocking in a stage | the stage signal's exit block and the orchestration skill; the skill receives the sentence on `loom stage block`, because the prefix of a `knowledge` stage has no exit block |

The native worker row of rule 7 is no class K5 member. Its sentences on the queue, the deadline, the ladder and the fix request state what the daemon does, and the orchestration skill carries them. Its clauses on which native model takes which unit serve the author of a plan, who picks each unit's lane outside any stage; the plan-writer skill carries them at a70818d95 in the paragraph "Implementation lanes", and the orchestration skill gains no copy. The template brief lists every sentence of rules 4 to 7 with its class and home.

**T3. Sessions outside loom plans load the same template** (operator decision of 2026-12-20). Delegation doctrine reaches them through the orchestration skill, which the spawn guard's first-spawn advisory names. Nothing in the template tells a session how to schedule, wait or route.

**T4. A rule a hook enforces keeps its hook.** No hook is deleted or weakened by this plan.

**T5. The size checks.** No number is set in advance. Measured at the end of the plan against the tree before it:

- the template is smaller, proved by acceptance from git, in the stage against the merge of `cleanup-code` and in `integration-verify` against the tree before the stage; the same two places compare every kept line of the template word for word; no test that stays in the suite holds a byte figure for it;
- `CLAUDE.md.template` and the directory `skills/loom-orchestration/` together are smaller: text that moves between the two cannot inflate this sum;
- the orchestration skill grows by no byte that a received sentence does not explain, and loses every sentence of class K5. Tried at a70818d95, the received sentences and the two new headings came to 1,895 B without the block sentence of rule 13, so a command holds the directory `skills/loom-orchestration/` to its size before the plan plus 2,600 B; inside that allowance the first reviewer reads the "received" rows of the worker's evidence file against the growth;
- no surface a worker loads grew: `AGENTS.md.template`, `loom-hooks/_subagent-preamble.txt` and each file under `agents/`;
- `loom-hooks/*.sh` together are no larger, and smaller by each hook or arm the sweep proves dead; when it proves none dead, `integration-verify` records that with the output of the rule;
- each byte ceiling in the tests sits at the measured size of its file, and a contract holds it within 64 B above.

Shared literal blocks (`patterns/doctrine-cross-surface.md`) change on every surface they sit on in one stage.

**T6. Pins move with the text.** A test that asserts a needle in rules 4 to 7, in the curation part of rule 12 or in the stage part of rule 13 is changed in this stage: the needle is asserted where the sentence now lives. A test on a section that stays is not touched: the equality test between KNOWLEDGE-FIRST and `KNOWLEDGE_CONSUMPTION_CONTRACT`, the pins on rules 1, 2, 3, 8 to 11 and 14 to 19. The frozen-line manifest (`tests_guidance_manifest.rs`) names the new home of each line that moved. The minimum counts of `tests_doctrine_commands.rs` stay; one is lowered only when its group falls below it.

**T7. No other worker surface grows.** `AGENTS.md.template`, the preamble and the agent bodies change only where a class K1 to K5 member sits in them.

### Planned edits of frozen tests

The contract tests of the earlier plans are ordinary tests once those plans have merged. The unit `pins` owns every file of this table and makes every edit in it; each edit of an assertion raises a test-integrity event the stage disputes as expected. The plan repeats the table under "Notes for the operator".

| Test | Asserts | After this plan | Owner |
| --- | --- | --- | --- |
| Plan 1, `tail_shape_doctrine_contract_tests.rs`, contract `delegation-surfaces-state-one-worker-per-piece` | `one worker per independent piece`, case-insensitive | asserted on the orchestration skill only | `pins` |
| Same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason` | `gpt-6-luna for mechanical work only`; `when the lower tiers fail or on explicit request` | the first asserted on the orchestration skill; the second stood on the template alone and its clause lives on the plan-writer skill, where the test asserts `when the lower tiers fail the piece, or when the user or the plan asks` | `pins` |
| Same file, contract `dispute-doctrine-waits-once-for-filing-and-verdict` | `reports a refused filing with the command to rerun` | asserted on the orchestration skill and the signal prefixes only | `pins` |
| Same file, contract `plan-writer-states-shape-and-worker-rules` | `A skeleton stage of a plan is the one exception`, in rule 2 | unchanged: rule 2 stays whole under its heading | `pins` |
| Same file, contracts `gate-doctrine-agrees-on-every-surface` and the retired lists of the others | phrases that must be absent | unchanged: the template carries none | `pins` |
| `tests_commit_timing.rs` | "commits happen ONLY as the final step of the stage", exactly once; the end-sequence commands | asserted on the orchestration skill and the signal prefixes | `pins` |
| `loom/src/codex/limits_contract_tests.rs` | the native worker row of the agent table with the deadline | asserted on the orchestration skill; stage `cleanup-code` first removes the test's use of a deleted constant | `pins` |
| `allocation_contract_tests.rs`, `delegation_doctrine_contract_tests.rs`, `agy_doctrine_contract_tests.rs` | the lead's row, "share a design decision", "never sweeps the codebase itself", the agy model names, `loom subagents start --unit-id`; the advisor's line "- Spawn only `Explore`" | asserted on the orchestration skill and the other surfaces they already read; the names of the agy neon and carbon models on the plan-writer skill; the advisor assertion becomes one that the body sends an exploration need to its caller, because the sentence that lets the advisor spawn is a class K5 member | `pins` |
| `tests_guidance_manifest.rs` | 40 frozen lines, 21 of them `### <n>.` headings | the headings of rules 4, 5, 6 and 7 and the lines inside those rules name their home in `RELOCATIONS`; the heading `### 4-7.` is new; the counts follow; every other frozen line stays | `pins` |
| `tests_doctrine_prefixes.rs` | the template's KNOWLEDGE-FIRST equals the signal's constant | unchanged: the section stays byte for byte | `pins` |
| Plan 1, same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason`, the halves that read other surfaces | in the plan-writer skill `codex luna`, `agy helium`, `(why: <reason>)`; in the plan-writer skill, the orchestration skill and `references/codex-implementers.md` `luna, terra, sol, astra` and `one rung up` | a needle whose sentence a unit deletes as class K5 (the Tier-cell text once plan 3 has units; the ladder a session applied once plan 4 applies it) leaves the test with the sentence and joins the retired strings; a needle whose sentence stays is asserted where it now is | `pins` |
| Plan 1, same file, contracts `plan-writer-states-shape-and-worker-rules` and `acceptance-doctrine-scopes-standard-stages-and-gives-three-ecosystems`, the halves that read the plan-writer skill and `references/verification-rules.md` | the shape rule, the worker rule, `skeleton stage`, `dependency_why`, the scoped-acceptance sentences, commands in three ecosystems | stay: plan-author guidance is no member; the rule of the row above where a unit deleted one | `pins` |
| Plan 4, `native_units_doctrine_contract_tests.rs` | "spawn what the queue names, as named", "loom subagents watch --queue", "loom subagents start --unit-id <id> --brief <path>", "the daemon starts each native unit", "1500 s deadline", "one rung up", "gpt-6-luna for mechanical work only" required on the template; `--model <tier>` absent | the seven are asserted on the orchestration skill only, two of them in its wording: "it starts each on the lane its unit names" and "loom subagents start --unit-id <id> --brief <absolute path>"; the template leaves the contract on the queue sentence; the absence stays | `pins` |
| Plan 3, `compiled_plans_doctrine_contract_tests.rs` | no template needle; needles on skill and signal surfaces | a needle whose sentence a unit of this stage deleted or moved follows it | `pins` |
| Plan 2, `verification_core_doctrine_contract_tests.rs`, contract `worker-test-runs-use-loom-test-on-every-surface` | `loom test -- <command>` required on the template, in rule 5; `test their code and module` absent | the template leaves the contract's list of surfaces for the needle, because rule 5 reaches a subagent through the preamble; the preamble, the stable prefix, the native prompt, `AGENTS.md.template`, the orchestration skill, the README and the testing skill stay asserted; the absence stays on the template | `pins` |
| Same file, the other six contracts | the preamble block at most 765 B; on the orchestration skill `due for review`, `every changed file is covered by`, `exclusive: true`, `ceilings.check_commands` and the sentences on setup per criterion, on integration-verify checks one at a time and on the uncounted slot wait; on the signal's Review Gate section `due for review` | unchanged: the units keep those sentences, which say how the gate behaves and how a fix is reviewed; a needle whose sentence a unit moved follows it | `pins` |

## Code the earlier plans may leave unread

The candidates come from the C1 sheets of plans 1 to 4, from `plan4-orphans.md` and from the tree. Each was decided at a70818d95 by the check in its row. What is proved unread is deleted by stage `cleanup-code` and listed in its section. The rows below are what that stage does not touch: the straggler sweep of `integration-verify` reads them again, and its fix worker deletes a row that has become dead, by decisions C1 to C4.

| Candidate | Named by | Where | State at a70818d95 |
| --- | --- | --- | --- |
| The rest of the `## Model Budget` section, one usage line per provider | plan 4 | `loom/src/orchestrator/signals/format/budget.rs` (unit `signal-text`) | undecided: the functions are read by `loom usage --quota` (`loom/src/commands/usage/quota.rs`); whether a session acts on the lines in its signal is `signal-text`'s decision |
| `loom_native_lane_refusal`, `loom_native_lane_spawn` | plan 4 | `loom-hooks/_spawn_policy.sh` | read: `loom-hooks/spawn-guard.sh` calls them for a `codex:*` spawn in a live stage |
| A bound the operator has not reviewed: the lead engineer's limit of three subagents at once | plan 4 | `agents/loom-lead-engineer.md`, `allocation_contract_tests.rs` | no check: it is a question for the operator, which `knowledge-distill` records; this plan changes neither |
| The brief handoff for a same-type wave | plan 4 | `loom-hooks/_spawn_policy.sh` | read: put in `loom-hooks/spawn-guard.sh`, taken in `loom-hooks/subagent-start.sh` |
| `spawns.jsonl` | plan 4 | written by `loom-hooks/spawn-guard.sh` | read by `loom/src/status/data/execution_models.rs`, `loom/src/provider_data/ledger.rs` and `loom/src/commands/usage/spawn_join.rs`; no listing rule may flag it |
| `loom/src/host_verify/digest.rs` | plan 3 | `loom/src/host_verify/` | read by the check runner and the freeze's format check beside it |
| `NativeUnitState.startable_since` | plan 4 | `loom/src/native_worker/model.rs` | read by the runner's recovery and repair, the job index and the native view |
| The watch with `--worker` selectors | plan 4 | `loom/src/commands/subagents/wait/` | read: rule 6 keeps it for integration-verify and knowledge stage sessions |
| The unit-claims store | plan 3 | the work directory | read by plan 4's queue; no listing rule may flag it |

Gone from the tree at a70818d95, so no member: the session-side lane fallback text, `first_agent_kind` and `hand_off_frozen_contract_phases`, the "file-ownership table" sentence of the native doctrine, the `EXECUTION PLAN` passages of the orchestration skill, the codex effort constant, and the second project rule in `loom/src/plan_stats/build.rs`.

**C1. A hook is dead only by its trigger.** For each registered script the sweep names the event and matcher, the session types that register it, and the producer of what it matches (a tool name, an agent type, an environment name, a state file). Dead means no producer in the tree. A hook that still fires in a session outside a loom plan is alive. At a70818d95 no registered hook is proved dead.

**C2. A deleted hook leaves every registration site.** At 3d7d3271f a script under `loom-hooks/` is named in: its `include_str!` constant and its `LOOM_HOOKS` row (`loom/src/fs/permissions/constants.rs`); `PRE_TOOL_HOOKS` and `build_with` (`loom/src/fs/permissions/hooks/config.rs`); `HookEvent` with `script_name` and `all` (`loom/src/hooks/config.rs`); `capsule_hooks` (`loom/src/orchestrator/terminal/launch/session_settings/contents.rs`); `BASH_HOOKS` and `desired_hooks` (`loom/src/fs/permissions/codex_hooks.rs`); the count tests (`fs/permissions/tests/constants_tests.rs`, `hooks_tests.rs`, `codex_hooks_tests.rs`, `assets/tests/hooks.rs`, `loom/src/hooks/tests.rs`); `loom-hooks/tests/run-all.sh` and the script's own test files; the README hook list. Its name joins `RETIRED_HOOK_ASSETS`, the list the install reads to remove a retired file, which `loom/tests/dead_hooks_install_contracts.rs` pins.

**C3. A record kind goes with its consumers.** A variant with no constructor outside tests is deleted with every match arm, every wire name, its row in `loom-hooks/_relay_kinds.sh` where it has one, and its tests. `Contract` and `FreezeRefusal` are never members.

**C4. What the fix worker of `integration-verify` may delete.** Counted over everything the checks prove unread, in non-test files (a test file has a path component that, once the extension is removed, equals `tests`, starts with `tests_` or `test_`, or ends with `_tests`; every other path is production, `loom/src/testrun/` included): at most 200 lines in at most six files, no registered hook script whole, and no record kind (an enum variant with its match arms and wire name). The lines are those of the items themselves, as `loom map --outline` gives their ranges. Past any of these bounds the deletion is a stage of its own: `cleanup-code` is that stage for what was proved before the run. What it deletes is outside this count. During the run a member past the bounds is recorded with `loom memory note` and left, and `knowledge-distill` writes it under concerns. Every deletion the fix worker makes carries, in the same fix, the tests of the deleted item and every doctrine sentence that named it, and the stage's completion then executes every check once more on the final tree (the confirming run of integration-verify). A member that needs a decision only the operator can take is recorded and left.

## Stage `cleanup-code`

It deletes these items and nothing else. Each was proved unread at a70818d95 with `rg -n -w` over `loom/src`, `loom/tests` and `web/src`: no hit outside the item itself and test code. Each brief tells its unit to run the search again first: an item that has gained a reader stays, and the unit reports it.

| Item | Where | Unit |
| --- | --- | --- |
| the function `behaviour_digest`, the field `behaviour` of `ChangeFingerprint` and of `ReviewRound`, and its copy in the review harvest: computed and stored, never compared | `loom/src/verify/review/prose.rs`, `fingerprint.rs` and `store.rs` beside it, `loom/src/commands/hook/review_harvest.rs` | `review-behaviour` |
| `log_hook_event`, and what only it and tests use: `HookEventLog::new`, `with_payload`, `to_json_line`, `read_session_events` | `loom/src/hooks/events.rs`; re-exports in `loom/src/hooks/mod.rs` and `loom/src/orchestrator/mod.rs` | `hook-events` |
| the field `queued_after`, its branch and `queued_line`: the only initializer is an empty list | `native.rs`, `mod.rs` and `output.rs` under `loom/src/commands/subagents/wait/` | `small-items` |
| `UNIT_DEADLINE_MS`, the whole content of its module | the file limits.rs of the codex module and its declaration in `loom/src/codex.rs` | `small-items` |
| `Implementers::is_mixed` | `loom/src/models/stage/implementers.rs` | `small-items` |
| the job phase `queued`: the Rust enum `Phase` has no such variant | `web/src/api/token-schema.ts`, `web/src/lib/codex-jobs.ts` | `web-queued-phase` |

What stays, though it stands beside a deleted item: `is_prose` (`coverage.rs` reads it), the types `HookEventLog` and `HookEventPayload` with `read_recent_events` and `read_stage_events` (the recovery of a skipped or retried stage reads them; the shell hooks write the journal), `progress_line`, `first_listed` and the `includes_*` methods, the stage status `queued` and every other `queued` of the web source.

A review round recorded before this stage carries the key `behaviour`, and `ReviewRound` refuses unknown keys, so the binary built from this stage refuses such a record. No reader for the older shape is written (rule 5). The running plan is not affected, because its daemon and hooks are the installed binary; the plan's "Before this plan runs" tells the operator to install the result while no plan runs in any project.

## Recorded mistakes as checks

No check is added. The operator's rule (D5.5): a recorded mistake becomes a check only when a rule detects it from the tree alone, in any project and language, with no false positive on a clean tree, and with no project-declared rule. Each class of the mistakes files was tested against it at 3d7d3271f:

| Class | Entries | Why no check |
| --- | --- | --- |
| A deleted path still named in a tracked file | about 8 | measured over 177 deleted paths: no surviving line in source, configuration or scripts; plan files name paths by design; the 9 knowledge lines are what `loom knowledge check` already reports as a missing source reference |
| A retired symbol or flag still named in docs | about 4 | which names are retired is project knowledge, and a short name matches unrelated prose |
| A new file missing from a registry | about 6 | which file is the registry is project knowledge |
| A file over a size limit | at least 25 | the limit is a number a project declares |
| A platform-gated helper called from ungated code | 3 | one language; a compiler on the other platform reports it |
| A test that cannot fail | 17 | the entries describe weak assertions, which text cannot tell from strong ones |
| A file that depends on the host's layout | 2 to 3 | documentation examples and refusal tests name such paths on purpose |
| A wiring pattern that no longer matches after a rename | recorded once | the goal-backward gate already reports a pattern with no match |

`knowledge-distill` records this table under concerns.

## Stage `integration-verify`

It runs the whole-codebase checks and the proofs of section "Orphan classes" on the merged tree. One `Explore` subagent runs every listing rule again over the whole tree, with no file set, and reports each member that survived: this is the guard against a straggler outside every worker's files, and the place where the candidates of section "Code the earlier plans may leave unread" are decided. Members it finds are deleted by the stage's fix worker, with the doctrine sentences and tests that named them.

## Needs from earlier plans

Each item is named as the sheet or the stage YAML of its plan names it. All four plans had merged at a70818d95. Their finished plan files are ignored by git and absent from a stage worktree, so no brief reads one: the retired phrases that count for class K4 are copied into [retired-phrases.md](retired-phrases.md).

| From | Item | Used for |
| --- | --- | --- |
| Plan 1, its five code stages | the stage ids `dispute-fast-path`, `gate-evidence`, `gate-results`, `gate-autorun`, `plan-shape`; a merge subject reads "Merge loom/<stage-id> into <target>" | the program base |
| Plan 1, `doctrine` | `loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs`; the five phrases four of its contracts require on the template (table above) | T6 |
| Plan 1, `doctrine` | the gate paragraph (`The gate runs itself`), the worker rule (`ONE WORKER PER INDEPENDENT PIECE`), the skeleton-stage sentence in rule 2 of the template | T1, T2; the stage's `before_stage` check |
| Plan 1, `doctrine` | its retired phrases: the search list of that stage's description and the retired lists of its eight contracts, in [retired-phrases.md](retired-phrases.md) | K4 |
| Plan 1, `gate-autorun` | in `loom/src/commands/verify_timing.rs` it deletes `rounds_refusal`, `unreadable_text`, `iv_review_refusal`, `reviewer_refusal`, `outstanding_workers`, `IV_SELECTION_PASSED`; `refusal`, `worker_refusal` and `REFUSED_EXIT` stay and are live | no member |
| Plan 1, `dispute-fast-path` | `loom request status` stays in the messages for a filing nothing recorded, in the judge's own filing steps and in `loom-hooks/loom-relay-stop.sh` | not a K4 member |
| Plan 2, `worker-tests` | `loom test [--timeout-secs <n>] -- <command>` | a unit's `check` runs through it |
| Plan 2, `gate-boundary` | the guard `subagent-verify-guard`, the directory of its code under the hook guards and its registration `hook run subagent-verify-guard` in `loom/src/fs/permissions/constants.rs` are deleted, and the control directories of a worktree are read-only for gate and test jobs. An installed settings file that still names the registration is harmless (an unknown hook is allowed) and shows as drift until the reinstall | K3 |
| Plan 2, `doctrine` | the preamble block (765 B before and after) is rewritten to `loom test`: its first bullet starts "Run the tests of the code YOU wrote with `loom test -- <command>`". The header "VERIFICATION IS THE MAIN AGENT'S JOB" and the bullet that ends "never as a bare runner in the shell." STAY: neither is a member of any class. Plan 2 leaves `AGENTS.md.template`, the template and the three agent bodies it edits at or below their size, and the orchestration skill about 1,300 B larger with its ceiling at the measured size: those are this plan's start sizes. It adds one README sentence, that a caller of `loom test` reads its first output line because 124, 125 and 75 are codes a command may return itself: a rule a leaf worker acts on and no class K5 member. Its retired phrases, searched by that stage over the doctrine surfaces only, are in [retired-phrases.md](retired-phrases.md) | T7, K4. Several are short or common words that stand on purpose in a comment or a CLI message of loom's source: each enters the retired list only as the longer sentence a hit came from |
| Plan 2 | the pass cache (`loom/src/verify/criteria/cache*.rs`, `--no-cache`) stays | rule 6 |
| Plan 3, `compiled-skeleton` and `units-verify` | the unit schema: `id`, `owns`, `creates`, `changes`, `brief`, `after`, `lane`, `facts`, `check`, `why`, and the stage key `waive`; a version 2 standard stage with no unit is an error; two units of one stage that own overlapping entries are an error, and overlap is decided on the text of the entries (the literal prefix before the first glob character, compared at a path-component boundary), so a directory glob of one unit overlaps a file under it owned by another; a path claim is a backticked path token in the plan's prose or a brief, and it resolves when the path exists in the tree, a unit owns it, or it is a contract file; a lane above the floor needs `why` and either `settled: false` or a risk | the units of this plan |
| Plan 3, `doctrine` | it rewrites the worker-table, Tier-cell, foundation-worker and serial-contract text, cuts the two `EXECUTION PLAN` passages of the orchestration skill, and raises that skill's byte ceiling to its measured size (about 770 B of units and contract-writer text arrive); `loom/src/orchestrator/signals/units_section.rs` renders the units; its seven contracts are in `loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs`, each a needle on a skill or signal surface and the absence of a retired phrase, none on the template | K4, K5; unit `signal-text` owns the units file, unit `pins` the contract file |
| Plan 3, `doctrine` | its retired phrases: one search each in that stage's acceptance, and two that only its contracts hold, in [retired-phrases.md](retired-phrases.md). Plan 3 searched them over `skills/`, `agents/`, the two templates and the signals; `README.md`, `loom-hooks/`, `commands/`, `web/src` and knowledge are this plan's | K4. Several are short or common words: each enters the retired list only as the longer sentence a hit came from |
| Plan 4 | the unit queue (`loom/src/units/**`, `loom subagents watch --queue` with exits 0, 7 and 8, `loom hook unit-claim`, `loom-hooks/_unit_queue.sh`), `loom subagents start --unit-id --brief [--mechanical] [--check]` as the fix request, `loom subagents probe --provider`, the keys `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.shift_percent`, `native.codex_subagents`, `native.agy_subagents`; no provider has a count bound by default | "Decisions the daemon owns"; class K2 |
| Plan 4, `claude-units` and `native-lane` | it deletes the guard arm plan 3 adds for held units (the sourced hook file for unit claims and its call in `spawn-guard.sh`, its name added to `RETIRED_HOOK_ASSETS`) and `refuse_held_unit` | no member |
| Plan 4, `doctrine` | `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md`, written by its unit for the README, the lead agent and the orphans, with a search per row; what it leaves in the template: Rule 6's fourth bullet rewritten in place ("spawn what the queue names, as named", `loom subagents watch --queue`), the native row of Rule 7 ("the daemon starts each native unit", "1500 s deadline", "one rung up", the fix request `loom subagents start --unit-id <id> --brief <path>`), the `Routing:` sentence deleted; its contracts, in `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs`, require seven phrases on the template (the five quoted here, the watch command and "gpt-6-luna for mechanical work only") and the absence of `--model <tier>` | T6: the seven phrases sit in rules that leave the template, so `pins` asserts them on the orchestration skill, in that skill's wording; K4, K5, K8 |
| Plan 4, `doctrine` | its retired phrases: the two searches of that stage's acceptance and the list of its contract on retired start commands, in [retired-phrases.md](retired-phrases.md) | K4. "six workers" and "32 queued" are short and enter the retired list only as the sentence a hit came from. The authoring guidance of about six workers per stage is no member |
| Plan 4 | deleted by it and no member here: `MAX_ACTIVE_PER_STAGE`, the native queue (`admission_chain.rs`, `runner_chain.rs`), `fix_lane.rs`, the flags `--provider`, `--model`, `--effort`, `--after` of `loom subagents start`, the seven routing constants | K3 lists them by the rule |

## Leaves for later plans

Nothing: this is the last plan of the program. What the program leaves open is recorded by `knowledge-distill` under concerns.

## Added by the authors

Departures from section "5. Cleanup" of the program, each marked (M) there. The operator may strike any of them.

| Item | Tree evidence at 3d7d3271f | If struck |
| --- | --- | --- |
| No `inventory` stage: members are derived inside the stage that deletes them | a version 2 standard stage with no contract is an error (`loom/src/plan/schema/validation/v2_fields.rs`); a knowledge stage commits knowledge files only (`loom/src/git/stage_commit/checks.rs`); an acceptance command that names a path under `doc/plans/` draws a warning that `--strict` fails (`criterion_hazards/hazard.rs`) | a first stage writes the inventory under `doc/evidence/` and carries a contract over that file |
| One doctrine stage for the template and every other surface | `tests_size.rs` and `delegation_doctrine_contract_tests.rs` each hold the ceilings of the template and of the skill; `tests_commit_timing.rs` reads the template, the skill and the four prefixes | none possible while those tests read several surfaces |
| Stage `cleanup-code`, added on 2026-12-23 before the run | read at a70818d95: the proved items sit in 12 non-test files, above the six of decision C4 | the fix worker of `integration-verify` deletes them, and C4's bound is raised |
| No check for a recorded mistake | the table above | a `checks` stage adds the check the operator names |
| The size checks of T5: the template smaller, the sum of the template and the skill directory smaller, a growth cap of 2,600 B on the skill directory, hooks no larger | the operator struck the byte bound; D5.2 moves text into the skill; no registered hook is dead | the program's remaining bullets stand as written: the skill directory and the hook scripts each strictly smaller |
| The closing block that restates the hard stops, and the paragraph in the first block that names four more a worker can break | the program's decision that the stops a worker can break stand first and again last; the six numbered stops are the operator's and stay as they are | the first block stays as it is and the closing block goes |
| `commands/distill.md` as the home of rule 12's curation mechanics | it is the existing command for curating knowledge and already carries part of them | the operator names another home, or the mechanics stay in the template |
| Rule 19's table and the whole of KNOWLEDGE-FIRST stay in the template | the program's D5.3 still lists both for deletion ("Rule 19's table beyond a pointer, KNOWLEDGE-FIRST beyond the lookup commands"); the bound that asked for it is struck, no worker loads the technical-writing skill and a pointer loses the six kinds of the table, and KNOWLEDGE-FIRST is held equal to the signal's constant by a test | the table (1,042 B) moves to `skills/loom-technical-writing/SKILL.md` behind a pointer, the first two paragraphs of KNOWLEDGE-FIRST (498 B, which the hook `knowledge-orient.sh`, the stage signal and the subagent preamble also carry) go, and the equality test is replaced by a test of the lookup commands |
| Questions, no departures: rule 8's package-manager line and rule 1's default docs root name what only some projects have | the template is loaded by every project's sessions | the operator decides whether each stays, moves to a project-level file or is reworded |

## Not in this plan

| Left out | Why |
| --- | --- |
| New execution behaviour, new hooks, new dispute kinds | the plan deletes |
| A project rule-file format, project-declared checks, any new check for a recorded mistake | operator decision; section "Recorded mistakes as checks" |
| Removal of the spawn guard, the lifecycle hooks, the watch lease or the lead engineer's agent body | rule 6 |
| Changes to review dimensions | plan 2 owns review |
| Tooling for missing or weak tests and for duplicate helpers | no rule detects them from the tree alone |
| A reader for old records | no compatibility code |

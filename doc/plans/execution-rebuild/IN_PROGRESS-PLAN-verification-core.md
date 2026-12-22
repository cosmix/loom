# Plan: Verification Core

Implements: none

## Overview

Second plan of the execution rebuild (`doc/plans/execution-rebuild/index.md`, section "2. Verification core"). It finishes the gate rule that plan 1 (`PLAN-tail-and-shape.md`) starts. Each of the 17 test-runner adapters that named no failed test gains `failed_tests` and `failed_only_argv`, so a failed test-runner check reruns its failed tests by name for every runner loom recognises. A continued check job holds the contract tests that passed. A standard stage's check commands run at the same time under one ceiling of check commands, `ceilings.check_commands`, default 4, which the user sets in loom's configuration, the settings screen and the web dialog, each showing what the ceiling cost in waiting; integration-verify's checks run one at a time and alone. A worker runs its tests with `loom test -- <command>`: the daemon runs the command in the stage worktree under the gate's confinement, and the worker reads the failure the gate would read; the guard that policed worker test runs by program name is deleted, and under the gate's confinement a stage worktree's `.claude/`, `.loom/` and the request directory become read-only for every host job. That last change is a security fix, and the plan's own gates prove only the policy loom generates for it; a command really launched and refused is seen in CI and in the operator's check of the section "After this plan is installed", so a green stage gate is not its proof. A review round over the files that are due counts for the review gate, with one unscoped round per stage. Eight of the 17 parsers are written from a runner's documented output alone; a rerun by name that rests on one says so in the gate report and is counted. `loom stats export` writes a file of numbers and closed-set labels that a user may choose to send. Each design is stated for any project: a check command, a checkout, its runner; the runners of 17 ecosystems are named only where an adapter is the subject.

Depth 3, width 6: six stages at the first level (the skeleton, three adapter stages, review coverage, the gate boundary), four at the second, then the doctrine stage. `loom run -p 6` runs the widest level at once; the default of 4 runs four and queues the other two.

## Goals

- For any project whose runner one of the 23 adapters recognises, a gate job after a fix executes the failed tests of a failed check by name and nothing that passed. A runner whose output names no test, or cannot select by name, reruns the whole command, as at the stage base.
- The checks of a standard stage take the wall-clock of the slowest one where the ceiling allows, and the user sees the seconds jobs waited for a slot beside the setting.
- A worker and the gate read the same failure of the same command, and no command the gate runs can write the settings, the spools or the test requests of the stage checkout.
- A fix to one file is reviewed by a round over that file.
- Evidence can leave an installation: counts, durations and closed-set labels, no name.
- The plan deletes the mechanisms it replaces: the guard `subagent-verify-guard` that policed worker test runs by program name, the daemon's limit of two host jobs (`DEFAULT_SLOTS`), and the rule that only an unscoped review round over the whole change counts (`counts_for_gate`). It reports lines added and deleted outside tests, for the plan as a whole, and no size bar binds it (operator's decision of 2026-12-20). Estimated at 3d7d3271f: about 6,700 lines added against about 1,000 deleted; `integration-verify` measures the real numbers.
- Not in this plan: deleting the pass cache (it stays, decision D2.7); typed units and the contract writer beside the implementers (plan 3); daemon-scheduled units, the worker ceiling and review queued per unit (plan 4); the sweep of orphaned doctrine (plan 5).

## Before this plan runs

1. `PLAN-agy-support` and plan 1 (`DONE-PLAN-tail-and-shape.md` beside this file) are merged (done at 1d0bfb57d), and the operator has installed the result (`loom init` run, the daemon restarted). This plan's gate, its `loom plan verify` and its stage sessions run the installed loom, never a worktree's.
2. The marker that kept the dependency reasons out of the parser of before plan 1 is removed: `rg -c '^\s*#after-plan-1# ' doc/plans/execution-rebuild/PLAN-verification-core.md || echo 0` prints 0.
3. Run `loom plan verify --strict doc/plans/execution-rebuild/PLAN-verification-core.md` with the installed binary. It must pass under plan 1's rules: the shape block prints depth 3 and width 6, every row above the floor carries its reason, every deep edge its `dependency_why`.
4. Read the code maps of the briefs again against the tree. This plan was written at commit 3d7d3271f, before plan 1 existed in the tree, and read again against 1d0bfb57d, where plan 1 is merged; repeat the reading when the tree has moved since. Every name it takes from plan 1 is listed in `doc/plans/briefs/verification-core/common.md` under "Needs from earlier plans". Run each stage's `before_stage` commands by hand; where one of a first-level stage fails, the name moved and the brief that uses it is corrected before the run (all of them pass at 1d0bfb57d; those of a later stage also name what an earlier stage of this plan builds and fail until it has merged).
5. Commit the plan, its briefs and the fixtures under `doc/plans/briefs/verification-core/`. `loom run` refuses a plan that is not committed.
6. The plan is verified with `loom plan verify --strict`. A dry run from a host shell (`loom plan verify --strict --dry-run`) remains to do before `loom run -p 6`.
7. After the plan merges, the operator installs the changed skills, template, hooks and binary. Until then an installed copy of the deleted guard's hook registration shows as obsolete drift.

## After this plan is installed

The read-only control directories are proved in three places, and only the last two launch a command:

| Where | What it proves | How to read it |
| --- | --- | --- |
| The gates of this plan's run (stage `gate-boundary`, `integration-verify`) | the policy loom generates: on the host's platform, the read-only rules for the three directories after the rule for the tree, the cache grant, the refusal of a symlinked directory | three frozen contracts; they start no process, because a gate is itself confined and cannot start a nested sandbox |
| CI and a developer's shell | a launched command is refused: test `a_confined_criterion_cannot_write_worktree_control_files` | it prints a line starting `RAN` with the backend, or `SKIP`; CI's full-suite steps set `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`, so a skip fails there. Each platform's run proves its own backend; on macOS the rule is otherwise proved by the text of its profile alone |
| The operator's check below | the installed loom refuses the writes in a real stage worktree | one command, its expected output below |

The operator's check needs the installed loom and one stage of any plan that is executing (a standard or integration-verify stage with the default confinement), because `loom test` runs a command where that stage's checks run. No installed tool runs a command under a stage worktree's confinement outside a run: the plan dry run's checkout is not a stage worktree, the rule applies to stage worktrees only, and a stage worktree exists only while its plan runs. So the check is made during a run: in the first stage of the next plan that runs after the install, by whoever watches that run. From a host shell outside any session:

```bash
cd .worktrees/<stage-id>
loom test -- sh -c 'for d in .claude .loom .loom-test; do if echo probe > "$d/write-probe"; then echo "WRITABLE $d"; else echo "refused $d"; fi; done; echo probe > write-probe && rm write-probe && echo "tree writable"; echo probe > .loom/cache/write-probe && rm .loom/cache/write-probe && echo "cache writable"'
```

The fix holds when the output is this (`loom test` prints a command's result in the form the gate prints a failed criterion: the exit code, the end of stderr, the end of stdout, indented):

```text
Test job: exited 0
    exit code: 0
    stderr:
      <three lines of the shell, each ending `Read-only file system` on Linux, `Operation not permitted` on macOS>
    stdout:
      refused .claude
      refused .loom
      refused .loom-test
      tree writable
      cache writable
```

A line `Waited <n> s for a check slot.` and the path of the log may stand beside it. `Test job: pending` with nothing else means the job waits for a slot or still runs: run the same command again. `Test job: pending` with the note that no daemon claimed the request means nobody reads that directory: `loom run` is not active, or the stage has no live session (the daemon leaves the directory of such a stage unread); choose a stage that is executing. A request nobody claimed within 10 minutes never runs.

A line that holds `WRITABLE` means a host job can still write that directory: it is a reason to stop that run. Remove the probe file it left and treat this plan as not done. A first line `Test job: refused` means the stage chosen cannot run a test job (one whose confinement is `inherit`, or a project that tracks `.loom-test/`); choose another. Run it once on Linux and once on macOS where both are used.

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/verification-core/common.md`. Every brief starts from it.

YAML is authoritative where the prose and the YAML differ.

## Amendments to other plans (blocking)

The stages named here must not run before the plan that owns them carries the change. This plan edits no other plan's file.

| Plan, stage | What this plan provides | What that plan has to change first |
| --- | --- | --- |
| `PLAN-native-units-and-admission.md`, `dispatch` (`briefs/native-units-and-admission/dispatch/w4-tick-stage.md`, step 5) | `TestRequest.dir` is relative to the worktree root | The brief sends `dir: "."`. A unit's check runs from the stage's `working_dir`, so a stage rooted at `web` would run another package's command. Send the stage's `working_dir`, and resolve the same directory for `decide::checks::adapter_read` and `rerun_command`. Pin it in that stage's contract with a different marker file at the root and in `web`. |
| The same stage, step 3 | A test job reports the raw exit code; the zero-test guard of a criterion is not applied to it | The brief passes a rerun by name on exit code 0 alone. A runner can exit 0 having run nothing or fewer tests than named. Keep the names, or their count from the adapter's `counted_tests`, beside the command's `rerun` text, and pass the rerun only when `testrun::classify` of the log says passed and the adapter counted at least that many, as `host_verify/child_rerun.rs` `run_by_name` does at 1d0bfb57d; anything else reruns the criterion's whole command. Every function it needs is public in `crate::testrun`, so no helper is shared. Add cases with exit code 0 and zero tests, and with too few, to the contract `a-failure-is-charged-only-after-a-quiet-rerun`. |
| The same stage, `skeleton-surface.md`, `submit_test` | `NotLive` when the stage is not executing, or has on record neither a running session nor an active native unit. No process is probed: a job queued for a session that died is cancelled by the next drain | It reads `NotLive` that way already and submits again. Its tick test has to cover the second path too: `Cancelled` with "the stage has no live session" is submitted again and charged to nobody. |
| The same plan, `native-skeleton` | `keys::number_max`, the `[ceilings]` section and `CriterionFact.unproven` | Its new ceiling keys state a maximum in `number_max`, or take none on purpose. |
| `PLAN-compiled-plans.md`, `contract-guard` | A failed contract run drops the recorded pass (`child_contracts_hold::drop_contract_results`) | Its later edits of `child_contracts.rs` and `child_complete.rs` keep the two calls. |

## Execution Diagram

```mermaid
graph LR
    SK[verification-skeleton] --> WT[worker-tests]
    SK --> CC[check-concurrency]
    SK --> CS[check-settings]
    SK --> SE[stats-export]
    GB[gate-boundary] --> WT
    RC[review-coverage] --> DOC[doctrine]
    WT --> DOC
    CC --> DOC
    CS --> DOC
    SE --> DOC
    DOC --> IV[integration-verify]
    AS[adapters-scripted] --> IV
    AJ[adapters-jvm-php-dotnet] --> IV
    AN[adapters-native-mobile] --> IV
    IV --> KD[knowledge-distill]
```

`verification-skeleton` & `adapters-scripted` & `adapters-jvm-php-dotnet` & `adapters-native-mobile` & `review-coverage` & `gate-boundary` run concurrently; behind the skeleton (and, for `worker-tests`, behind `gate-boundary`) `worker-tests` & `check-concurrency` & `check-settings` & `stats-export` run concurrently; then `doctrine`, `integration-verify`, `knowledge-distill`.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | every code stage, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| `web/node_modules` for the web tests, typecheck, lint and format check | `verification-skeleton`, `check-settings`, `stats-export`, `doctrine`, `integration-verify`, `knowledge-distill` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| The repository's commit hook (format check, maintainability test, documentation build) | every stage | each stage's acceptance runs them |
| The recorded runs of the adapters | the three adapter stages | shipped under `doc/plans/briefs/verification-core/fixtures/` and committed with the plan; nothing is fetched or installed |
| A nested sandbox for the test that runs a real confined command | `gate-boundary`, `integration-verify` | not available inside a gate or a stage session; that worker test skips there by the tree's probe and the contracts read the generated policy. It runs in CI and in a developer's shell, and the operator runs the check of "After this plan is installed" |
| Unix sockets, credentials, host daemons | none | not needed |

## Size

The fixes of the fourth review add about 200 lines to `worker-tests`, 90 to `check-concurrency` and 20 each to the skeleton and `gate-boundary`; the table holds them.

Estimates at 3d7d3271f, lines outside tests, from each stage's brief author. No bar binds them; `integration-verify` measures the real numbers.

| Stage | Added | Deleted | What is deleted |
| --- | --- | --- | --- |
| verification-skeleton | 580 | 25 | the store's old path signature |
| adapters-scripted | 830 | 0 | |
| adapters-jvm-php-dotnet | 710 | 0 | |
| adapters-native-mobile | 470 | 0 | |
| review-coverage | 430 | 290 | `counts_for_gate`, the whole-change rule of the gate, the old freshness block of the status command |
| gate-boundary | 150 | 610 | the guard under `loom/src/hooks/guard/verify/` and its registrations |
| worker-tests | 1,570 | 0 | |
| check-concurrency | 1,125 | 70 | `DEFAULT_SLOTS`, the job-count check of the runner |
| check-settings | 235 | 15 | |
| stats-export | 650 | 5 | |
| doctrine | text | text | the retired sentences |
| Total | about 6,700 | about 1,000 | |

Tests: about 9,000 lines added and about 2,400 deleted (the guard's tests are about 2,100 of them).


## Stages

### Stage: verification-skeleton (shared types, registrations and stubs)

Purpose. The first implementation stage merges what more than one later stage touches, so that `worker-tests`, `check-concurrency`, `check-settings` and `stats-export` each depend on it alone and run side by side: the job kind `Test` with its arms and the store routing that lets the runner and the job child reach a test job; the slot-wait file; `TruthCheck.exclusive` with every struct literal; the key `ceilings.check_commands`, real and settable on every settings surface from this merge; the command entries of `loom test` and `loom stats export`; module lines and stubs.

Why it is a skeleton and what is a stub. A stub is `todo!("replaced by stage <id>")` behind an entry point nothing reaches until the named stage merges: `test_jobs::submit`, `load_result`, `read_log_tail`, `child_test::run`, `commands::test::run` (`worker-tests`), `plan_stats::waits::{figure_line, figure_for}` (`check-settings`), `plan_stats::export_stats` (`stats-export`). Everything on a path an existing test drives is real code: the store routing, the arms, the key. A file that holds a stub is in no `artifacts:` entry of this stage, because loom's artifact check refuses a file with a `todo!` body; the store in `test_jobs.rs`, which holds three stubs, is proven by the contracts and by the `reachable` entry `queued`, and `worker-tests` lists the file as its artifact. `integration-verify` searches for `replaced by stage` followed by one of those three stage names and finds nothing.

It runs beside the three adapter stages and `review-coverage` and touches none of their files (the 41 struct literals of `TruthCheck` to edit, in 23 files, were checked against their territories at 1d0bfb57d).

Base facts (read at 62beb743c, the same at 3d7d3271f for these files):

- The runner and the job child read a job through `current.json` at six sites (`runner.rs`, `runner_records.rs`, `child.rs`, `child_watchdog.rs`, `signals.rs`). Its other readers at 1d0bfb57d ask about the gate's own job and stay, except the three stage `worker-tests` decides; brief `w5-job-routing.md` lists them. `store.rs` builds every job path from one function.
- `TruthCheck` is `deny_unknown_fields` and serves acceptance criteria, `before_stage` and `after_stage`; the criterion's contract digest is built from an explicit field list (`verify/criteria/cache_contract.rs`), so the new field leaves every digest alone, and the pinned digest test is in this stage's acceptance.
- Both settings surfaces list every registered key; a new section breaks five tests that enumerate keys or sections, each named in the brief of w2 with its fix.

Workers: w1 (the exclusive mark and its literals), w4 (the test-job types and store, the slot-wait file) and w5 (the store routing at the runner's and the child's sites, with its reason) on `codex sol`; w2 (the key, its three surfaces, the fixture), w3 (the command entries and stubs) and w6 (the unproven mark) on `agy neon`.

Risk-checklist walk:

- Reachability: `loom-test-and-stats-export-resolve` drives the built binary; `a-queued-test-job-is-started-by-one-tick-and-a-restart-interrupts-it` drives the runner.
- Configuration propagation: `check-commands-key-resolves-project-over-user` sets values other than the default on both tiers and asserts which wins.
- Lifecycle: the restart half of the runner contract; `slot-wait-round-trips-for-gate-and-test-jobs`.
- Check-then-use and rule scope: `a-queued-test-job-is-listed-and-leaves-the-slots-alone` (a test job in no gate slot and in no directory a gate enumerator lists); `exclusive-is-optional-and-absent-when-false`.
- Filesystem paths: the test-job store is built on the tree's validated-id, no-follow, bounded store helpers; worker tests cover an unsafe id.
- The other areas are not touched.

Planned edits of frozen tests (worker w1; one line each, the new field in a struct literal, no assertion changed):

| File | Edit |
| --- | --- |
| loom/src/verify/criteria/tests/cache_contract_tests.rs | `exclusive: false` in one literal |
| loom/tests/token_optimization_contracts.rs | the same |

Estimated critical path: about 80 minutes (contract session about 20 for four files beside the workers' start, the wave about 35 with the wait for a compiling crate, compile and seams 5, one review round 15, fixes 10, gate 10).

Left for the doctrine stage: the `README.md` rows for the new key and the two commands. Not settled here and left as written in the briefs: whether a hand-written project value of 0 shows on the web page while the resolver ignores it (w2 reports).

On the 41 literal sites (23 files; a 42nd literal, in `verify/contracts/format_gate.rs`, needs no edit): no struct literal can lack the field and compile: each names every field, except the one in `verify/contracts/format_gate.rs`, which copies the rest from another value and so carries the mark through. The stage's lint criterion builds every target of the package, so the count needs no search of its own. The two frozen files among them are the planned edits above.

Added at the lead's ruling (M): worker w6 (`agy neon`) builds the shared pieces of the mark of an unproven parser, real code and no stub: `TestRunnerAdapter::failed_tests_proven()` answering from the list of eight adapters, the bit `CriterionFact.unproven` in a job's run facts and `GateCriterionRun.unproven`, which the history line copies from it, and the counter `GateStats.reruns_unproven`, an `Option` so that a record written before it reads as not recorded. The list is in the skeleton, not in the adapters, so the three adapter stages stay beside the skeleton; `integration-verify` counts eight adapter files that carry the `Unproven:` line and its reviewer compares the names. Contract `an-unproven-rerun-is-marked-in-the-history-and-counted` covers the three pieces.

Planned edits of files that were frozen contracts of plan 1 (worker w6; the new field in struct literals, no assertion removed):

| File | Edit |
| --- | --- |
| loom/src/host_verify/history_contract_tests.rs | `unproven: false` in its two literals |
| loom/src/plan_stats/gates_contract_tests.rs | `reruns_unproven` in its literals |

### Stage: adapters-scripted (failed-test names for bun-test, mocha, node-test, minitest, rspec and unittest)

Purpose. Six adapters gain `failed_tests` and `failed_only_argv` (decision D2.5), so a failed check of a project on one of these runners is rerun by its failed tests under rule G4. Each parser and narrowing rule sits in `loom/src/testrun/adapters/<stem>/failed.rs`; no file is shared between adapters.

Why a stage of its own, and why it depends on nothing. One worker per adapter gives six workers, which share no file and wait on nothing of one another; the three adapter stages share no file. It needs nothing of this plan's other stages: the trait method `failed_only_argv` comes from plan 1.

Evidence (D2.5 b), per adapter, as shipped under `doc/plans/briefs/verification-core/fixtures/`:

| Adapter | Evidence for the failed-test parser | Unproven | Name form | Narrowing | Forms without a parser (the whole command reruns) |
| --- | --- | --- | --- | --- | --- |
| bun-test | captured: assertion, error, several, nested, pattern name, hook, timeout, three reporters, load error | no | titles joined by " > " | `-t <anchored pattern>`, in which each " > " matches itself or one space, because bun prints it for both | a failing describe-level hook, table tests, `--parallel` |
| node-test | captured: the same forms in the TAP and spec reporters of the installed version | no | leaf test title | `--test-reporter=tap` and one `--test-name-pattern=^...$` per name after `--test` (the spec reporter counts a file in which nothing matched as one passing test, so a narrowed run always reports in TAP) | the dot reporter, a subtest parent, a name with a backslash; a command that sets another reporter is not narrowed |
| mocha | captured for the flat form; error, several, nested and pattern forms written from the runner's own reporter source in a local package cache | no | full title | `--grep ^(?:...)$` | other reporters, a hook failure, a load failure |
| minitest | captured: assertion, error, several, nested class, spec form, verbose | no | `Class#method` | `-n /^(?:...)$/` | `rake test`, `rails test`, parallel runs |
| rspec | documented format only | yes | full description | one `-E` pair per name | json and html formatters, hook failures, aggregated failures |
| unittest | captured: assertion, error, several, quiet and verbose, nested class, subtest, class fixture, loader error | no | `module.Class.method` | the operands replaced by the ids | `discover`, a class-fixture failure, a run with an unexpected success. The worker also corrects the adapter's failure count, which reads `expected failures=` as failures |

Risk-checklist walk (`references/v2-contracts.md` Section 2):

- Untrusted input: test names read from a run's output reach a command line. Contract `scripted-names-with-pattern-characters-select-only-themselves` compiles the pattern word each rule builds and proves it matches the failing name only.
- External data correctness: the parsers read output loom does not own. The recorded runs are frozen as harness; contract `scripted-foreign-failures-name-nothing` feeds each parser every other runner's failing output and requires `None`.
- Reachability: contract `unittest-failed-test-reruns-by-name-through-a-stub` drives plan 1's `sole_runner_invocation` and `narrowed_command` through a stub executable for a seventh runner.
- Check-then-use and rule scope: each adapter's `a_count_mismatch_gives_none` test holds the rule that a parser naming fewer tests than failed names none; contract `scripted-early-stop-commands-are-never-narrowed` holds that a command that may end its run at a failure reruns whole (D2.5 j).
- Filesystem paths, process volume, configuration, lifecycle: not touched.

Estimated critical path: contract session about 15 minutes (one file, plus copying the recorded runs), the six workers side by side about 30 (node-test), one review round about 15 and its fixes about 10, the gate about 10: about 80 minutes.

Left for the doctrine stage: nothing (searched at 3d7d3271f). Stale knowledge for knowledge-distill: `concerns/verification-v2-followups.md`, "Nine Adapters Have Fixtures From Documented Formats, Not Captured Runs" (which adapters now have captured failing runs and which failed-test parsers are unproven); `architecture/kept-pass-reuse.md`, "Failed Tests by Name" (the runners that name failed tests).

Planned edits of existing fixtures. The recorded runs at the top of these directories, captured before this plan, hold the working directory of the capturing session: a temporary path with a numeric user id and a session id (the account name in it was already replaced). Each adapter's worker replaces that prefix with `/home/user/project`, keeps every line, and runs the adapter's existing tests on the result; an acceptance search proves the path gone.

| Directory | Files | Edit |
| --- | --- | --- |
| loom/src/testrun/fixtures/bun-test | 4 | the capture directory's path replaced by the placeholder |
| loom/src/testrun/fixtures/node-test | 4 | the capture directory's path replaced by the placeholder |
| loom/src/testrun/fixtures/unittest | 2 | the capture directory's path replaced by the placeholder |

### Stage: adapters-jvm-php-dotnet (failed-test names for gradle, maven, sbt, phpunit, pest and dotnet-test)

Purpose. Six adapters gain `failed_tests` and `failed_only_argv` (decision D2.5). dotnet-test is written against runs captured at plan time. The other five are written against their documented formats, are marked unproven in `PROVENANCE.md` and in the first doc-comment line of their `failed.rs`, and are implemented and tested like the rest.

Why a stage of its own, and why it depends on nothing. Six workers, no file shared with another stage; the trait method comes from plan 1.

Evidence (D2.5 b):

| Adapter | Evidence for the failed-test parser | Unproven | Name form | Narrowing | Forms without a parser (the whole command reruns) |
| --- | --- | --- | --- | --- | --- |
| dotnet-test | captured: assertion, exception, several, theory rows, nested class, names with spaces and operators, quiet and minimal verbosity | no | the display name as printed | `--filter DisplayName=...` joined by `\|` | normal and detailed verbosity, the terminal logger, other test frameworks, a crashed test host |
| gradle | documented format | yes | `<class> > <test>` | `--tests Class.method`, for one failed test (a passing Gradle run prints no count, so a run over two names could not be held) | two or more failed tests, a bare `test` without `--continue`, `--info`, parameterised tests, custom test logging, a display name |
| maven | documented format; the per-method line shape was not read from the runner's source | yes | `class.method` | `-Dtest=Class#m1+m2` | parameterised and nested names, a build that skipped a module, quiet mode (neither the count nor the end of the build is shown) |
| sbt | documented format, one test framework | yes | `<class> <test text>` | `testOnly <classes> -- -t "<text>"` | nested scopes, other test frameworks, lower verbosity |
| phpunit | documented format | yes | the heading of each numbered entry | `--filter` with an anchored pattern | `--testdox`, data-set names |
| pest | documented format | yes | `<class> > <title>` | `--filter` built from the printable name `<class>::<title>` | describe blocks, `--compact`, a title outside letters, digits and spaces |

Nothing was fetched to prove the five. Each of their briefs ends with what the parser does when the real runner differs (it names no test, or the narrowed command selects none, and the whole command reruns under rule G4) and what would prove it.

Risk-checklist walk:

- Untrusted input: contract `a-narrowed-argv-keeps-the-criterions-arguments-and-refuses-a-second-selection` and each adapter's `a_name_with_pattern_characters_selects_only_itself`.
- External data correctness: contract `jvm-php-dotnet-adapters-name-their-failed-tests` over the recorded and documented scenarios, frozen as harness.
- Check-then-use and rule scope: contract `a-count-that-disagrees-with-the-names-narrows-nothing` raises each fixture's count by one and requires `None`; contract `jvm-php-dotnet-early-stops-are-never-narrowed` holds that a run which stopped at its first failing module, project, command or test reruns whole (D2.5 j). A bare `gradle test` is one of them: a project that wants its reruns by name writes `:test` or `--continue`.
- The other areas are not touched.

Estimated critical path: about 80 minutes (contract session 15, the widest worker 30, review 15, fixes 10, gate 10).

Left for the doctrine stage: nothing. Stale knowledge: the same concerns section as `adapters-scripted`; `loom/src/testrun/fixtures/README.md` does not describe the new `failed/` subdirectories (the stage's workers do not own it; knowledge-distill records it).

Planned edits of existing fixtures. The recorded runs at the top of these directories, captured before this plan, hold the working directory of the capturing session: a temporary path with a numeric user id and a session id (the account name in it was already replaced). Each adapter's worker replaces that prefix with `/home/user/project`, keeps every line, and runs the adapter's existing tests on the result; an acceptance search proves the path gone.

| Directory | Files | Edit |
| --- | --- | --- |
| loom/src/testrun/fixtures/dotnet-test | 9 | the capture directory's path replaced by the placeholder |

### Stage: adapters-native-mobile (failed-test names for ctest, dart-test, flutter-test, swift-test and mix-test)

Purpose. Five adapters gain `failed_tests` and `failed_only_argv` (decision D2.5). ctest, dart-test and flutter-test are written against runs captured at plan time; swift-test and mix-test against their documented formats, marked unproven.

Why a stage of its own, and why it depends on nothing. Five workers, no file shared with another stage; the trait method comes from plan 1.

Evidence (D2.5 b):

| Adapter | Evidence for the failed-test parser | Unproven | Name form | Narrowing | Forms without a parser (the whole command reruns) |
| --- | --- | --- | --- | --- | --- |
| ctest | captured: abort, exit code, signal, timeout, not run, nine failures, four output modes, names with pattern characters | no | the test name as printed | `-R '^(a\|b)$'` | names with spaces, `--repeat`, dashboard runs |
| dart-test | captured: assertion, thrown error, async error, timeout, groups, hostile names, the compact and expanded reporters, two files, a set-up failure, a load failure | no | the full name, groups joined by spaces | `--name '^(a\|b)$'` | the failures-only, github and json reporters (no counter), `--retry` |
| flutter-test | captured: the same, and a widget test | no | the same | the same | the same |
| swift-test | documented format | yes | `Module.Class.method` | `--filter '^(M\.C/m)$'` | a Swift Testing failure, a crash, a test with two failed assertions, the macOS name form |
| mix-test | documented format | yes | `file:line` | the `file:line` operands | an error in set-up, a doctest failure, several tests on one line |

dart-test and flutter-test print alike in places; each parser is designed from its own captures.

Risk-checklist walk:

- Untrusted input: contract `a-name-with-pattern-characters-selects-only-itself-in-native-runners`.
- External data correctness and reachability: contract `failed-tests-of-five-native-runners-rerun-by-name` reads the recorded runs and drives plan 1's `narrowed_command` for each runner's command.
- Check-then-use and rule scope: contracts `an-output-that-names-fewer-tests-than-failed-narrows-nothing` and `native-early-stop-commands-are-never-narrowed` (D2.5 j).
- The other areas are not touched.

Estimated critical path: about 75 minutes (contract session 15, the workers 25, review 15, fixes 10, gate 10).

Left for the doctrine stage: nothing. Stale knowledge: as `adapters-scripted`.

Planned edits of existing fixtures. The recorded runs at the top of these directories, captured before this plan, hold the working directory of the capturing session: a temporary path with a numeric user id and a session id (the account name in it was already replaced). Each adapter's worker replaces that prefix with `/home/user/project`, keeps every line, and runs the adapter's existing tests on the result; an acceptance search proves the path gone.

| Directory | Files | Edit |
| --- | --- | --- |
| loom/src/testrun/fixtures/ctest | 5 | the capture directory's path replaced by the placeholder |
| loom/src/testrun/fixtures/flutter-test | 9 | the capture directory's path replaced by the placeholder |
| loom/src/testrun/fixtures/cargo-test, go-test, pytest, vitest | 16 | the same, by worker fixture-paths, which runs those four adapters' existing tests on the result |

The four last directories belong to adapters no stage of this plan otherwise touches. They are here so that the whole replacement, 49 files in 10 directories, is in one plan; `integration-verify` searches the fixture root and finds the path nowhere. Plan 1's tests of those adapters must not assert on the replaced prefix; the worker stops on one that does.

### Stage: review-coverage (a review round over the files that are due counts for the gate)

Purpose. Decision D2.1. The review gate reads coverage per file from what each round already records (`ReviewRound.files`, `ReviewRound.scope`): a fix to one file needs a round scoped to that file, one unscoped round per stage stays required, and the park rule counts the rounds that reviewed one file. `counts_for_gate` and the whole-change rule are deleted.

Why a stage of its own, and why it depends on nothing. Its territory (`loom/src/verify/review/**`, the review status command, the reviewer model hook, the park rule's tests) touches no file of another stage and no struct literal the skeleton edits.

Base facts (read at 3d7d3271f):

- `gate::check` takes the latest well-formed unscoped round and compares one fingerprint of the whole change (`gate.rs`, `covers_review`); any edit forces another full round.
- A round's `files` hold the hash of every changed file at review start; for a scoped round the harvest proves only the scope files unchanged (`commands/hook/review_harvest_scope.rs`), so only those hashes count.
- `base_move.rs` already compares per path after a merge-base move; the new rule applies it per file and per round.
- `MAX_COUNTED_REVIEW_ROUNDS` is 4 and counts unscoped rounds only (`churn.rs`).

Where the tree made the decision more exact (each in `common.md`, D2.1 d): an unscoped round counts toward the park rule for every file; an intact frozen file is exempt only while the latest unscoped round is on the current base; a round whose files do not hash to its fingerprint covers nothing.

Workers: rc1 (the rule, with its reason) and rc2 (the gate and its texts) on `codex sol`; rc3 (the park count and the one frozen test it changes) and rc4 (the status command and the reviewer model) on `agy neon`.

Risk-checklist walk:

- Check-then-use and rule scope: contracts `a-scoped-round-covers-only-its-scope`, `an-edit-after-a-scoped-round-is-due-again` and `a-scoped-round-alone-never-passes-the-gate` reject coverage by path alone, by any recorded hash, or without the unscoped round.
- Lifecycle: `a-moved-base-keeps-coverage-only-where-proven`; `four-rounds-over-one-file-park-scoped-or-not` and `one-scoped-round-per-unit-raises-no-file-above-one` for the park rule.
- Reachability: `reachable` checks from the daemon's completion gate and from the status command.
- Untrusted input: paths and digests come from loom's own round records; scope paths are validated at harvest, which this stage does not change.
- The other areas are not touched.

Planned edits of frozen tests:

| File | Test | Edit | Worker |
| --- | --- | --- | --- |
| loom/tests/retry_bounds_contracts.rs | scoped_review_rounds_do_not_count | renamed scoped_review_rounds_count_for_their_files; its expected counts follow the per-file rule | rc3 |

Estimated critical path: about 115 minutes (contract session 25, rc1 30, the tail of rc2 and rc4 10, compile 5, logic probe 10, review 15, fixes 10, gate 10), above the 90-minute target. The rule, the gate, the park count and the status command change one predicate and compile together; splitting them would merge a gate whose callers still read the deleted predicate.

Left for the doctrine stage (sentinels in the doctrine briefs): the sentences that say a scoped round never satisfies the gate, that the gate needs a round matching the worktree, and that only full-change rounds count toward the cap, in `agents/loom-code-reviewer.md`, the orchestration skill, the plan-writer's contracts reference, the review section of the stage signal and `README.md`.

Stale knowledge: `architecture/verification-v2-gates.md`, the review gate section; `conventions/dispute-and-adjudication.md`, "Dispute Budget Limits Convention".

Added after review. Contract `a-file-deleted-or-renamed-after-its-round-is-due-once-and-then-covered` rejects a rule that keeps a deleted or renamed path due for ever because no later round can hash it: such a path is due once and a round scoped to it covers it as deleted. A reviewed path that left the change altogether (added in the stage and then deleted, or put back to its base content) is due until one unscoped round, because no scoped round can list it.

Two points of the rule, (M), settled by the third review. The last round that reviewed a file decides, and an earlier one never covers it: otherwise a file restored to the version whose finding a later round closed would pass. And dropping a reviewed change is an edit after the review on every base, as at 1d0bfb57d, where the gate compares both sides of the change set.

### Stage: gate-boundary (host jobs cannot write a stage's control directories, and the test guard is deleted)

Purpose. Decision D2.2 (g) and (h). Under the gate's confinement a stage worktree's `.claude/`, `.loom/` and `.loom-test/` become read-only for every host job, on Linux and macOS, with `.loom/cache/` granted writable. The guard that policed worker test runs by program name is deleted.

Why a stage of its own, and why at the first level. It was part of `worker-tests`, whose estimate passed 90 minutes; its two workers share no file and no symbol with the request channel, and none with the skeleton or any other first-level stage (checked by script over every stage's files; the one file a later stage also edits is `orchestrator/signals/tests_doctrine.rs`, which `doctrine` edits after it). `loom test` must not merge before the control directories are read-only (operator's ruling), so `worker-tests` depends on this stage.

Base facts (read at 3d7d3271f):

- `confine_protected::protected` returns nothing for a stage worktree, and the whole tree is bound writable (`confine_host.rs`). A criterion or a test, which runs code an agent wrote, could write the settings the next session of that worktree loads, append to the request spool the daemon applies as the session, or plant a test request.
- A stage worktree is told from every other checkout by its parent directory `.worktrees`, a path loom chose. Its `.git` file is no part of the test: the tree is writable, so a command could replace that file and switch the protection off for the next command of the same gate. The scratch checkouts of the base comparison and of the plan dry run are not stage worktrees and stay as they are.
- The guard holds 571 production lines under `loom/src/hooks/guard/verify/`; `loom hook run` of an unknown name is allowed with exit 0 (`hooks/guard/entry.rs`).

Workers: protected-dirs on `opus` with its reason (the confinement of every gate job, contract run and test job, on two platforms); guard-removal on `agy neon`.

What proves the fix, and what does not. The stage's contracts call the function that builds the launcher's arguments and read them; they start no process, because a contract runs inside the gate's confinement, where a nested sandbox cannot start, and a test that skips cannot be frozen red. A policy generated right and applied wrong would pass them, and each run reads one platform's branch. The proof that a launched command is refused is the worker test `a_confined_criterion_cannot_write_worktree_control_files`, which runs in CI (a skip fails there) and in a developer's shell and skips inside a gate and a stage session; and the operator's check of the section "After this plan is installed". `integration-verify` runs the test once and reports whether it printed `RAN` or `SKIP`; when it skipped, its report says the read-only directories are unproven by this run.

What changes for a project: its own gate commands and tests can no longer write under `.claude/`, `.loom/` (except `.loom/cache/`) or `.loom-test/` of the stage checkout. A command that does fails with `Read-only file system` on Linux or `Operation not permitted` on macOS in its output, in a failed criterion of the gate report. A project that tracks `.claude` or `.loom` as a symlink cannot run a confined stage after this change: loom refuses each command with "the stage worktree's .claude is not a directory" until the link is a real directory. A link would leave the protected name pointing into a part of the tree the command may write, so it is refused and not followed; the operator who has such a project decides before installing.

Risk-checklist walk:

- Filesystem paths and symlinks: `a-stage-worktree-is-confined-with-read-only-control-directories` (the three binds, a directory created when absent, a symlinked directory refused).
- Check-then-use and rule scope: `a-confined-command-keeps-the-worktree-and-the-map-cache-writable` (the binds apply to a stage worktree and to no other checkout); `the-guard-is-gone` (no registration left, the removed name never blocks).
- The other areas are not touched: the stage parses no input and starts no new process.

Planned edits of frozen tests (worker guard-removal, each because the guard is deleted):

| File | Edit |
| --- | --- |
| loom/tests/hook_false_positive_contracts.rs | the guard's test, its ledger row, its arm and its report-line assertion go |
| loom/tests/hook_false_positive_contracts/support.rs | the guard leaves the list of guards |
| loom/tests/gate_dedup_contracts.rs | the test of the guard blocking a full run goes |
| loom/tests/gate_dedup_contracts/support.rs | the guard's helpers go |

Estimated critical path: about 85 minutes (contract session 15, the confinement worker 28, logic probe 8, one review round 15, fixes 10, gate 10).

Left for the doctrine stage: the `README.md` lines that name the guard, and any text that says a gate command may write the worktree's control directories.

Stale knowledge: `architecture/hook-system.md` (the guard lists), `entry-points/hooks.md` (the count of hooks), `architecture/security-and-isolation.md`, `concerns/agent-rule-bending-hardening.md` (gate commands writing the control directories).

### Stage: worker-tests (a worker runs its tests where the gate runs them)

Purpose. Decision D2.2 with the operator's ruling of 2026-12-20: `loom test -- <command>` serves every lane through one request directory in the stage worktree, and no relay kind.

Why behind the skeleton and behind `gate-boundary`. The skeleton gives it `JobKind::Test`, the store routing and the command entry. `loom test` must not merge before the control directories are read-only (operator's ruling): a command it starts could otherwise write a request and start itself again. Contract `the-request-directory-is-one-the-gate-binds-read-only` ties this stage's directory name to the one `gate-boundary` protects.

Base facts (read at 3d7d3271f):

- A native unit has no session identity and mounts no state root (`native_worker/boundary/environment.rs`, `mounts.rs`); a session's sandbox denies writes under the worktree's `.loom/`; the top of the worktree is the one place every lane can write.
- The runner and the job child reach a job through `current.json` at six sites; the skeleton routes them through `store::live_record`.
- Plan 1's automatic gate (`orchestrator/core/gate_autorun.rs`), the idle-stop hook (`commands/hook/idle_stop.rs`) and the stage takedown (`event_handler/takedown_jobs.rs`) also read `current.json` and so see no test job (read at 1d0bfb57d). The automatic gate waits until no test job of the stage is live; a takedown, a handoff's included, cancels the stage's test jobs; the hook keeps its answer, because the end of a test job wakes no session. Worker t2 writes all three, and its brief gives the reasons.
- The tree digest (`host_verify/digest.rs`), the review fingerprint (`git/changes.rs`) and the worktree's git exclude patterns each drop worktree scaffold through a list of their own (`completion_scaffold`, `is_worktree_scaffold_path`, `WORKTREE_EXCLUDE_PATTERNS`); the request directory joins all three.

What the relay guaranteed and what stands in its place is in `common.md`, D2.2 c; each rule names the helper it is built from.

Workers: t1 (queueing and the refusals), t2 (the drain, the automatic gate's wait and the takedown's cancellation) and t3 (the job child and the publication) on `opus`, each with its reason; t4 (the command and the scaffold lists) on `agy neon`.

Risk-checklist walk:

- Untrusted input: `an-unsafe-request-runs-nothing` (an oversized file, a working directory that leaves the worktree), `a-full-run-is-refused-in-a-standard-stage`, `inherit-confinement-is-refused`, `an-argument-with-shell-characters-reaches-the-command-as-one-word`.
- Filesystem paths and symlinks: `an-unsafe-request-runs-nothing` (a symlink, a hard link, a FIFO), `a-planted-result-name-is-not-followed`.
- Process I/O volume and scale: `a-thirteenth-test-job-is-refused-for-capacity`, `a-published-log-is-cut-to-its-bound`; the listing cap is a worker test.
- Lifecycle and concurrency: `a-request-is-claimed-once`, `a-request-without-a-live-stage-is-refused`, `a-test-job-stays-out-of-the-gate`, `a-command-past-its-timeout-is-killed-and-reads-124`; the worker tests `a_live_test_job_defers_the_automatic_check`, `a_takedown_cancels_the_stages_test_jobs` and `a_live_test_job_does_not_let_the_session_stop`.
- Reachability: `a-test-job-reads-as-the-gate-records-it` drives the child and the report; `reachable` checks from the daemon's tick.
- Check-then-use and rule scope: `a-request-file-moves-neither-the-tree-digest-nor-the-review-fingerprint` (three readers, one rule: plan 1's answer for an unchanged tree, the held results and per-file review coverage all read those values, and `git status` is what a stage's main agent reads after each worker); `the-request-directory-is-one-the-gate-binds-read-only`.

A request for every slot. `TestRequest.exclusive` lets a host-side caller (a later plan's daemon running a unit's check that needs a shared service) submit a job whose command takes every check slot; `check-concurrency` builds that in the job child. The command `loom test` has no flag for it and a request file no field, so a worker cannot hold every slot of the project.

Exit codes. 124, 125 and 75 are also codes a project's command may return; the first output line (`Test job: exited <code>`, or the line for a timeout, a refusal or a pending job) tells them apart, and the doctrine stage says a caller reads the line.

Estimated critical path: about 108 minutes (contract session 25 for two files, the widest worker 35, compile 5, logic probe 10, one review round 15, fixes 10, gate 10), above the 90-minute target. Taken: the confinement and the guard removal became stage `gate-boundary`. Weighed and refused: the command (t4) as a stage behind the daemon side, which adds a level to the plan for one worker; the request format, the drain, the child and the publication share one wire format and one trust decision and are reviewed together.

Left for the doctrine stage: the preamble block that starts "Run the tests for the code YOU wrote", the test sentence of `native_worker/prompt.rs`, and the sentence that a caller of `loom test` reads its first line.

Stale knowledge: `patterns/stage-daemon-channels.md` (a new channel; its claim that checkout sessions can append to a worktree's spools is false at 3d7d3271f).

Added after the second review. Contract `the-first-line-and-the-exit-code-agree-for-every-ending` pins the exit codes 124, 125 and 75 with their first lines, and that a command which itself exits 124 reads `Test job: exited 124`. A wiring entry on `host_verify/child_test.rs` requires the call of `run_spec_in_stage_network`, the entry a criterion's command runs through: the contracts run under `inherit` because a contract cannot start a nested sandbox, so they cannot tell a confined child from an unconfined one, and the wiring entry and the review do.

Added after the fourth review. A saved exit code never outranks the settled record (`a-saved-result-never-outranks-the-settled-record`); a claim holds the job id and the request's name goes last, so a daemon that stops in between starts no second job (`a-request-is-claimed-once`), and the names of a live job outlive the 30 minutes after which others are removed; a project's own file in `.loom-test/` is never touched (`an-unsafe-request-runs-nothing`); the job child refuses a stage that became unconfined after admission (`inherit-confinement-is-refused`), so the tests that run a command hold the test-only guard `refusals::allow_unconfined`; a worker's `${STAGE_ID}` stays literal; and `a-test-job-reads-as-the-gate-records-it` also goes the whole way from a request file to the printed answer. Four of these are extensions of a contract that stood, because a stage holds at most 16. A request nobody claimed for 10 minutes is refused.

### Stage: check-concurrency (check commands run at the same time under one ceiling, and a passed contract test is held)

Purpose. Decisions D2.3 and D2.8. A check slot is a file lock counted across processes against `ceilings.check_commands`. Every project command of a host job holds one slot; a standard stage's criteria run at the same time; an integration-verify command and a check marked `exclusive` hold every slot. The daemon's limit of two jobs is deleted. A wait for a slot is charged to nothing and is reported in plan 1's `GateRun.waited_secs`. A continued check job holds a contract test that passed, in plan 1's results file.

Why behind the skeleton. It reads `TruthCheck.exclusive`, `check_commands_in_force` and the slot-wait file, and it owns `host_verify/child.rs` and `runner.rs` after the skeleton added the arms of `JobKind::Test` there.

Base facts (read at 3d7d3271f):

- `run_acceptance_with_config` is a plain loop; `DEFAULT_SLOTS` is 2 and no setting reaches it.
- Every project command of a host job passes `verify/criteria/executor.rs`, `run_prepared_live`; commands outside a host job pass it too and must take no slot.
- The spawn observer is thread-local and the timeout sweep attributes session orphans to the one running command (`spawn_observer.rs`, `escapees.rs`).
- The job deadline is the sum of command timeouts counted from the job's start (`verify/budget.rs`, `runner.rs`), and the hung-session latch applies the same deadline (`orchestrator/monitor/hung_latch.rs`).
- Contract tests of a check job run through `host_verify/child_contracts.rs` and `verify/contracts/completion.rs`, one probe per contract.

Where the tree made the decisions more exact: the pool is entered per job and carried to criterion threads, because the library's tests run several jobs in one process; outcomes keep plan 1's grouping; under Seatbelt and `inherit` an orphan of a timed-out command that ran beside a sibling survives that timeout (`common.md`, D2.3 g and h).

Workers: w1 (the slots, the executor, the observer and the sweep), w2 (the concurrent runner and the exclusive mark) and w4 (the contract hold) on `opus`; w3 (the job wiring), w5 (the runner's limit, the deadline, the history line and the fixtures) and w6 (the linked package home) on `agy neon`. Each row carries its reason.

Risk-checklist walk:

- Lifecycle and concurrency: `standard-criteria-overlap-and-report-in-criterion-order`, `integration-verify-criteria-run-alone-on-every-slot`, `an-exclusive-criterion-runs-alone`, `an-all-slot-taker-is-not-starved-by-single-takers`, `slot-waits-do-not-count-against-a-job-deadline`.
- Configuration propagation: `never-more-commands-than-the-ceiling-and-a-lowered-ceiling-applies-next` sets values other than the default and asserts their effect.
- Check-then-use and rule scope: `a-continued-check-holds-a-passed-contract-test` and `a-changed-definition-or-a-completion-executes-a-held-contract-test`.
- Process I/O volume: `a-job-that-waited-for-slots-reports-the-wait`.
- Filesystem paths: the lock files are opened through the tree's no-follow open; worker tests cover a descriptor that must not reach the confined command.
- Reachability: four `reachable` checks from the job child and the daemon's tick.

Planned edits of frozen tests (each one line, each because the job limit is deleted; worker w5):

| File | Edit |
| --- | --- |
| loom/tests/host_verification_contracts.rs | the runner fixture loses its job count |
| loom/tests/host_verification_contracts/support.rs | the same |
| loom/src/host_verify/runner_orphan_contract_tests.rs | the fixture call loses its job-count argument |

Plan 1's frozen contracts under `host_verify` count marker lines, which concurrent criteria keep; a worker that finds one asserting their order stops and reports.

Estimated critical path: about 110 minutes (contract session 25 for three files, the wave 30, compile 5, logic probe 10, review 15, fixes 10, gate 15), above the 90-minute target, for the reason in the stage's description.

Left for the doctrine stage: no existing sentence is made false (searched at 3d7d3271f); new text to teach: criteria run at the same time and share the checkout, `setup` runs once per criterion and so several times at once, `exclusive: true`, integration-verify's checks run alone, a slot wait counts against no timeout.

Stale knowledge: `architecture/verification-v2-gates.md`: "Components", "Child Run", "Job Records and State", "Cancellation and Restart", "Escalation Hold", "Host Job Budget Binding", "Gate Run History"; a new topic for the check slots.

Added after review. Contract `an-exclusive-check-keeps-another-jobs-commands-waiting` proves the mark across jobs (a second job's command cannot take a slot while the exclusive check runs), which the single-job contract did not; `an-exclusive-test-job-takes-every-slot` proves that a test job submitted with `TestRequest.exclusive` enters the pool in the all-slot mode (`child::slot_mode`).

Weighed and refused: the contract hold (worker w4) as a stage of its own. Beside this stage it cannot be, because w3's edit of `host_verify/child.rs` calls w4's `run_full` and `ContractHold` and the two compile only together; behind it, it adds a fourth level to the plan and a second contract session, review and gate for one worker's files. The estimate stays at about 110 minutes.

Added after the second review. Contract `a-job-of-four-criteria-reaches-the-ceiling-and-never-passes-it` bounds the concurrent criteria of one job by the project's ceiling, which no earlier contract did. Plan 1's `ContractVerdict` and `ContractCheck` are left as they are: plan 1 builds the verdict by literal in test files this stage does not own, one of them frozen, so what the hold adds travels in a struct of this stage, `HoldingCheck`. A held contract prints the shape plan 1 gives a held criterion (a test compares the two), and never reaches `GateStats.criteria_held`, which plan 1 counts by acceptance index.

Added at the lead's ruling (M). Worker w3 marks a rerun by name that rests on an unproven parser, as planned edits of three places plan 1 built: the path that records a narrowed run (`run_by_name` in `child_rerun.rs`, which now returns its judged result; one function decides the note, `rerun_note`, and one records result, failed names and note, `record_by_name`), `Progress` (a sibling of `acceptance_with_rerun` that puts the note on the summary's second line, so the line naming the criterion and its command stays first), and the report's one line per outcome (`wait_report.rs`, `write_marks`), which gets the suffix `(rerun by name, unproven parser)`. The suffix is what a user sees for a passed check, whose summary the report never prints, and a passed rerun on a wrong parser is the case that matters. Contract `a-narrowed-rerun-on-an-unproven-parser-says-so`. No test can run one of the eight runners, so the contract drives the two functions and the skeleton's contract drives the history line and the counter; the link between them is the bit `CriterionFact.unproven`, which `child_results` sets and both read.

Added after the fourth review. A contract that fails in a `--contracts` run or a completion drops its recorded pass (`a-newer-contract-failure-ends-the-hold`). An integration-verify job keeps plan 1's sequential loop for reruns by name; a standard job starts no more narrowed reruns at once than the ceiling and records declined ones last. The unproven mark is read from the run facts and never from a summary. The slot count is tested across real processes in both modes (`a_slot_held_by_another_process_counts_and_is_freed_when_it_dies`). A real exclusive test job beside a real check job is not run by any gate: the built binary refuses an unconfined test job and a gate cannot start a nested sandbox. What stands in for it is that process test, the contract on `child::slot_mode` and the wiring entry for `enter_pool(`.

### Stage: check-settings (the check ceiling shows what it cost in waiting)

Purpose. The display half of decision D2.4. The skeleton registers `ceilings.check_commands`, which makes it settable with `loom config`, in the settings screen and in the web dialog. This stage shows beside it, on each of the three, how long gate jobs waited for a slot over the last 20 finished plans of the project.

Why behind the skeleton. It replaces the skeleton's stub `plan_stats/waits.rs` and edits the web fixture the skeleton regenerated.

Base facts (read at 3d7d3271f): both setting surfaces list every registered key by themselves (`commands/config/tui/state/mod.rs`, `commands/status/web/config_api/entries.rs`); the one server-computed line beside a key is `ConfigEntry.note`; the statistics archive holds whole records per finished plan, across projects, and a record names its project by the repository directory's name only.

Workers: w1 (the figure function) and w2 (`loom config --list` and the settings screen) on `codex sol`; w3 (the web entry and the fixture) and w4 (the web dialog) on `agy neon`.

Risk-checklist walk:

- Untrusted input: the archive is a user-writable directory; contract `a-planted-wait-cannot-overflow-the-sum`.
- Configuration propagation and rule scope: `figure-counts-the-newest-twenty-plans-of-the-project` rejects a sum over every plan, over the oldest twenty and over other projects' plans.
- Reachability: `list-shows-the-waiting-figure`, `inspector-shows-the-waiting-figure`, `web-entry-carries-the-waiting-figure` and `dialog-renders-the-figure` each drive one surface.
- The other areas are not touched.

A limit stated in the line itself: the archive cannot tell two projects of one directory name apart, and `loom config` run inside a stage worktree names the worktree's directory.

Estimated critical path: about 85 minutes (contract session 20, w2 25, seam 5, review 15, fixes 10, gate 10).

Left for the doctrine stage: the `README.md` rows for the key and the figure. Stale knowledge: `architecture/web-dashboard.md`, "Config read/write surface (`/api/config`)"; `architecture/docs-root.md`, the bullet on `ConfigEntry`.

Records from before plan 1. They stay readable (operator's decision of 2026-12-20) with plan 1's new counters at 0, which nothing recorded. A stage whose `GateStats::has_run_classes()` is false adds nothing to the figure; the line says how many of the counted plans recorded no waits, and says only that when none did. Contract `a-record-without-run-classes-is-not-a-measured-zero` rejects a figure that shows such a zero as a wait of zero.

Added after the second review. One archive file written as JSON text of a record from before plan 1 goes through the archive reader, in the contract and in a named worker test; it adds its plan to the plans that recorded no waits and nothing to the wait.

### Stage: stats-export (a statistics export of numbers and closed-set labels)

Purpose. Decision D2.6 with the operator's field list of 2026-12-20. `loom stats export --out <file>` writes one JSON file from the archive of finished plans. Every string in it is a member of a closed set compiled into the binary; no name, path, command or time of day is written. The statistics record gains two optional fields, the review rounds per stage and the detected languages per plan, without a schema version change.

Why behind the skeleton. It replaces the skeleton's stub of the export and is called from the command entry the skeleton registered.

Base facts (read at 62beb743c): `PlanStatsRecord` holds the plan's id, name and project, each stage's id and name, model names and free-text effort, and absolute times; it holds no loom version, no review rounds, no languages and no ceiling. The archive reader skips a record of another schema version and counts it. Project detection (`loom project detect`) already yields language ids from a closed set of 15.

Workers: w2 (struct literals in other modules), w4 (the export types and the conversion, with its reason) and w5 (the command, the ordering and the writer) on `codex sol`; w1 (the two record fields and the build step) and w3 (the web schema and fixture) on `agy neon`.

Risk-checklist walk:

- Untrusted input and external data: `export-holds-no-record-string` seeds a sentinel in every string field of the record, a private-looking language included; `export-strings-are-closed-set-members` walks every string of an export.
- Filesystem paths and symlinks: `export-never-overwrites` (a regular file, a dangling symlink).
- Lifecycle: `export-counts-what-it-cannot-read`, `export-leaves-unrecorded-fields-absent`, `review-rounds-store-failure-does-not-fail-finish`.
- Reachability: `stats-export-command-wired` drives the built binary.
- Configuration propagation: `review-rounds-written-at-plan-finish`, `languages-written-at-plan-finish`.

(M) Workers by lane and tier are exported per plan: the record keeps models per plan, and a per-stage form would need a second record field per stage. Plan 4 adds its own fields to the export's types and to the two contracts above, as planned edits of a frozen test.

Estimated critical path: about 80 minutes (contract session 20 for three files, the widest worker 30, review 15, fixes 10, gate 10).

Left for the doctrine stage: the `README.md` paragraph on the export. Stale knowledge: `architecture/plan-lifecycle-and-fields.md`, "Record" and "Gate figures"; `architecture/global-statistics.md`, the archive bullet; a new topic for the export.

Records the export cannot read, and records from before plan 1. An archive file the reader refuses is skipped and counted (`archive.skipped`, and a summary line); it never fails the export (contract `export-counts-what-it-cannot-read`). A record from before plan 1 parses, and its stages export their gate counters without the object `classes`, which holds the twelve counters plan 1 added and is present only when `GateStats::has_run_classes()` is true; contract `export-leaves-unrecorded-fields-absent` covers it.

Added after review. The fixture of `export-holds-no-record-string` no longer lists the fields it seeds: it serialises a record, replaces every string value by a sentinel wherever the record still parses, and asserts no sentinel is in the export. A string field a later plan adds to the record is covered without an edit of the contract.

Added after the second review. A stage type, a stage status or a lane outside its set never reaches the export through the archive: the reader refuses the whole record (`plan_stats/sanitize.rs`, `has_known_names`) and the export counts it as skipped. So the sentinel contract keeps those three strings as they are, and the mapping of an unknown one to `other` is proven on `convert` by two named worker tests, `unknown_names_map_to_other` and `a_plan_serialises_only_closed_strings`, which the stage's acceptance requires. Two archive files written as JSON text, one from before plan 1 and one as plan 1's binary writes it, go through the archive reader in a contract and in a named worker test.

Added at the lead's ruling (M). The export carries `reruns_unproven` in `classes`, absent for a record that never recorded it.

### Stage: doctrine (the text that says how checks, worker tests and review now work)

Purpose. Rule 2 of `common.md` makes this stage the only owner of doctrine text. It rewrites, by sentinel, every sentence the code stages make false and adds what the plan has to teach: a worker runs its tests with `loom test`; the review gate covers files; a stage's checks run at the same time unless marked `exclusive`; the check ceiling and its figure; `loom stats export`; the read-only control directories under the gate's confinement.

Why it comes third, and on what it depends. Its text quotes behaviour and spellings that exist only once the stages have merged, and its command test resolves every command a doctrine names in that build. Each edge to a stage behind the skeleton carries its reason (the dependency reasons under the stage's `dependencies:` in the YAML): `worker-tests` (the report lines, refusals and exit codes of `loom test`; through it the stage also stands behind `gate-boundary`, which removes the pin tests' tie to the deleted guard and makes the control directories read-only), `check-concurrency` (what `exclusive: true` does), `check-settings` (the figure line), `stats-export` (the command and its summary line). It depends on `review-coverage` for the gate's texts. It does not depend on the three adapter stages: at 3d7d3271f no doctrine or README sentence lists which runners rerun by name, and no language skill says whether its adapter names failed tests; `integration-verify` depends on those three itself.

What plan 1 leaves on these surfaces (from its stage YAML): the preamble is untouched by plan 1; the sentence that starts "A scoped round never satisfies the review gate" stands in the orchestration skill; the acceptance rule that starts "A standard stage's acceptance lists checks scoped to what the stage touches" is where this stage adds the exclusive mark; every byte ceiling is set to its measured size with no headroom, and plan 1's doctrine contracts pin phrases, so each worker searches them at the stage base for every old phrase of its table and reports a hit.

Workers, on `codex sol` (preamble, review-orchestration, ceilings) and `agy neon` (plan-writer, readme): preamble (the block and its copies), review-orchestration (the orchestration skill, the reviewer agent, the review section of the signal, and the help text of the review status command), plan-writer (the skill and its references), readme, and ceilings, which runs last because its numbers are the measured sizes of what the others wrote.

Any language. Every example of a test, lint or build command these texts give on a generic surface names at least three ecosystems; contract `check-concurrency-doctrine-states-the-mark-and-the-limits` requires three runners within the paragraph that teaches the mark.

Ceilings the stage raises: the orchestration skill grows by about 1.2 KB (27,730 B at its ceiling at 1d0bfb57d; the edits of `review-orchestration.md` applied to that text give 28,906 B) and the standard stable prefix by 14 bytes. Both surfaces are at their ceiling, so the bytes come from the raise, which the `ceilings` worker writes; nothing else in the skill is trimmed for them. The pin test's own comment says a raise is an operator decision; this plan states the raise here, as plan 1 states its own. `CLAUDE.md.template` gets no raise: its one edit replaces a clause by one 17 bytes shorter (21,767 B to 21,750 B). The preamble does not grow (765 bytes before and after), and the rules file for Codex and agy and the agent bodies shrink or stay equal.

Risk-checklist walk: the stage edits text and test constants; it spawns no process and opens no path at run time.

- Reachability: the contracts read the text through the real generators (`generate_stable_prefix`, `append_v2_section`, the handback section) and the files the binary embeds.
- External data correctness: command spellings belong to the merged binary; the doctrine command test resolves every subcommand, and `loom-test-report-lines-match-the-code` requires each quoted report line and exit code to occur in the code.
- Check-then-use and rule scope: one rule on several surfaces; each of the seven contracts asserts the new text on every surface that carries the rule and the retired phrase on none.
- Configuration propagation: the byte ceilings hold the measured sizes; the existing size tests are set by the ceilings worker and run in the gate.

Planned edits of pinned tests (none is a frozen contract of an earlier plan at 3d7d3271f; plan 1's doctrine contracts are searched at the stage base): the block literal and the retired-phrase list in `tests_doctrine_blocks.rs`, one needle each in `cache/tests.rs`, `tests_doctrine.rs` and `generate_feedback_tests.rs`, the prompt digest in `prompt_tests.rs`, the ceilings in `tests_size.rs`, `delegation_doctrine_contract_tests.rs` and `exit_doctrine_contract_tests.rs`.

Estimated critical path: about 90 minutes (the wave 30, ceilings 10, one review round 20, fixes 10, gate and completion 20).

For plan 5: the retired phrases are the three negated searches of this stage's acceptance; the preamble block as this stage leaves it is in `doc/plans/briefs/verification-core/doctrine/blocks.md`; the contract file asserts two things in `CLAUDE.md.template`, the needle `loom test -- <command>` in rule 5 and the absence of the old sentence.

Left open and stated: whether `loom test` lifts the rule that a Codex unit runs no fixture-backed tests is a lane decision this plan does not take; the preamble header that says verification is the main agent's job stays, because it names the gate.

Install. The changed assets take effect for later runs only after the operator installs them once this plan has merged.

### integration-verify

**Stage type: bookend.** It runs after `doctrine` on the merged tree and holds the whole-codebase checks: every test target, the doc tests, the lint, the format check, the documentation build, the build, and the web suite with its typecheck, lint and format check. The session and its gate run the installed loom, so the acceptance proves each stage's change through a test it names in the full suite's `stdout_contains`, or through `cargo run` of the worktree's own binary. Two searches prove what the plan replaces is gone: no stub of the skeleton (`replaced by stage` followed by the name of one of the three stages that replace them) and none of `VERIFY_PROGRAMS`, `DEFAULT_SLOTS`, `counts_for_gate` under `loom/src`; the second leaves out the doctrine contract files, which assert the absence of such names and build them from two pieces. A third finds the capture session's path in no recorded run under the fixture root (49 files in 10 directories at 62beb743c). The session runs the test that launches a confined command once and reports whether it ran or skipped. Its reviewers cover concurrency, security, doctrine against code, and one reviewer walks each mechanism through a single-package project in another language. The session measures lines added and deleted outside tests with the command in its description and reports both numbers; no bar binds them.

### knowledge-distill

**Stage type: bookend.** It curates the stage memories into `doc/loom/knowledge/`, applying every `stale-knowledge:` memory first; its description lists the sections the stages named as stale. It checks the `README.md` rows the doctrine stage wrote against the merged binary.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: verification-skeleton
      name: "Shared types, registrations and stubs for the verification core"
      summary: "Merges what the four stages behind it share: the test job kind and its store, the exclusive mark on a criterion, the check-ceiling key (settable from this merge on every settings surface), the loom test and loom stats export command entries, and stubs that the later stages replace."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decisions D2.2, D2.3, D2.4 and D2.6 of doc/plans/briefs/verification-core/common.md, as far as they need a shared type, signature, registration line or stub. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: verification-skeleton").
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES. This stage merges what more than one later stage touches, so worker-tests, check-concurrency, check-settings and stats-export run side by side behind it. (1) TruthCheck gains exclusive: bool, serde default, absent from the serialised form when false, outside the criterion's contract digest; every struct literal of TruthCheck gains the field. (2) The configuration key ceilings.check_commands (number, minimum 1, maximum 256, default 4, user value and project override) in a new last section [ceilings], with UserConfig::ceiling_check_commands() and user_config::ceilings::check_commands_in_force(work_dir) -> usize (project over user over 4, never failing, read at every call); the web fixture is regenerated and the section lists follow, so the key is settable with loom config, in the settings screen and in the web dialog from this merge. (3) JobKind::Test with its arms; a test job is a JobRecord of kind Test under <state root>/verification/<stage>/tests/<job>/; store::live_record lets the runner, the job child, its watchdog and restart recovery reach it at the six sites where the runner and the job child read current.json, the store's path function resolves a test job's files to its own directory, the runner's queued-records step appends test_jobs::queued, and restart recovery ends a running test job Interrupted. The types and the store of host_verify::test_jobs and host_verify::slot_wait are real. (4) The command entries loom test [--timeout-secs <n>] -- <command>... and loom stats export --out <file>. (5) plan_stats declares the modules waits and export. (6) The mark of an unproven parser, real code: TestRunnerAdapter::failed_tests_proven() (default: not in testrun::UNPROVEN_FAILED_PARSERS, the eight adapters whose failed-test parser this plan writes from documented output alone), the constant testrun::UNPROVEN_RERUN_MARK, the bit CriterionFact.unproven in a job's run facts, the bit GateCriterionRun.unproven that history::record_ended copies from it, and the counter GateStats.reruns_unproven: Option<u32>, None in a record written before it existed. Stage check-concurrency sets the fact and writes the note into the report; stage stats-export exports the counter. STUBS, each todo!("replaced by stage <id>") behind an entry point nothing reaches until that stage merges: test_jobs::submit, test_jobs::load_result, test_jobs::read_log_tail, child_test::run and commands::test::run (worker-tests); plan_stats::waits::figure_line and figure_for (check-settings); plan_stats::export_stats (stats-export). No stub sits on a path an existing test drives; the plan's integration-verify searches for "replaced by stage" and finds nothing.

        PUBLIC SURFACE (the contract session writes against these): `TruthCheck.exclusive: bool` (`crate::models::stage::TruthCheck`); `UserConfig::ceiling_check_commands() -> u32`; `user_config::ceilings::check_commands_in_force(work_dir: &Path) -> usize` (pub(crate), `work_dir` = the `.loom/work` directory); key `ceilings.check_commands` in `user_config::keys::KEYS`, `keys::{number_min, number_max}`, `user_config::ceilings::MAX_CHECK_COMMANDS` (256); `host_verify::{JobKind::Test, test_jobs::{TestRequest, TestSubmission, TestRefusal, RefusalKind, TestState, TestResult, TESTS_DIR, save_record, load_record, save_request, load_request, save_result, job_dir, queued, running, deadline_secs}, slot_wait::{SlotWait, SLOT_WAIT_FILE, save_slot_wait, load_slot_wait}, store::{live_record, job_ids, load_current}}`; `HostJobRunner::tick`, `recover_after_restart`; the built binary's `loom test --help` and `loom stats export --help`. The exact types of host_verify::test_jobs are the block "Pinned surface" of doc/plans/briefs/verification-core/worker-tests/t1-core.md, which the worker brief w4-test-jobs.md repeats.
        CONTRACT FILES and their plain module lines: loom/src/models/stage/exclusive_contract_tests.rs in models/stage/mod.rs; loom/src/user_config/ceilings_contract_tests.rs in user_config/mod.rs; loom/src/host_verify/skeleton_contract_tests.rs in host_verify/mod.rs; loom/tests/verification_skeleton_contracts.rs is an integration target that drives the built binary and never runs a stub. Each test function is named after its contract id with every hyphen replaced by an underscore.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | w1-exclusive | TruthCheck.exclusive and 41 struct literals in 23 files (20 min) | codex sol (why: operator's lane choice) | loom/src/models/stage/checks.rs, loom/src/host_verify/tests_runner_recovery.rs, loom/src/host_verify/rerun_rules_tests.rs, loom/src/verify/budget.rs, loom/src/models/stage/methods_tests.rs, loom/src/verify/contracts/format_gate_tests.rs, loom/src/commands/stage/contracts/freeze_tests.rs, loom/src/verify/criteria/tests/shared_assertion_tests.rs, loom/src/verify/criteria/tests/cache_input_runner_tests.rs, loom/src/verify/criteria/tests/cache_contract_tests.rs, loom/src/verify/criteria/tests/criterion_timeout_tests.rs, loom/src/verify/criteria/tests/runner_tests.rs, loom/src/verify/criteria/criterion_eval.rs, loom/src/verify/goal_backward/truths.rs, loom/src/verify/before_after_tests.rs, loom/src/plan/schema/host_paths/tests.rs, loom/src/plan/schema/tests/acceptance_tests.rs, loom/src/plan/schema/tests/base_tree_tests.rs, loom/src/plan/tests/amendment_wiring_tests.rs, loom/src/orchestrator/monitor/judge_watchdog_timeout_tests.rs, loom/src/orchestrator/core/provision_gate_tests.rs, loom/src/fs/tests_stage_loading_fields.rs, loom/src/fs/tests_stage_loading_round_trip.rs, loom/tests/token_optimization_contracts.rs, loom/src/models/stage/mod.rs | common.md | doc/plans/briefs/verification-core/verification-skeleton/w1-exclusive.md |
        | w2-ceiling-key | key ceilings.check_commands, three surfaces, fixture regeneration, web section list (30 min; the regeneration waits for a compiling crate) | agy neon (why: operator's lane choice) | loom/src/user_config/ceilings.rs, loom/src/user_config/ceilings_tests.rs, loom/src/user_config/keys.rs, loom/src/user_config/mod.rs, loom/src/user_config/loaded.rs, loom/src/user_config/render.rs, loom/src/user_config/workspace.rs, loom/src/user_config/value.rs, loom/src/user_config/parse.rs, loom/src/user_config/tests.rs, loom/src/commands/config/tests.rs, loom/src/commands/status/web/config_api/tests.rs, web/src/api/fixtures/config.json, web/src/components/settings-model.ts, web/src/components/settings-model.test.ts | common.md D2.4 | doc/plans/briefs/verification-core/verification-skeleton/w2-ceiling-key.md |
        | w3-cli-stubs | loom test and loom stats export entries, three stub files (15 min) | agy neon (why: operator's lane choice) | loom/src/cli/types.rs, loom/src/cli/types_stats.rs, loom/src/cli/mod.rs, loom/src/cli/dispatch.rs, loom/src/commands/test.rs, loom/src/commands/mod.rs, loom/src/plan_stats/mod.rs, loom/src/plan_stats/waits.rs, loom/src/plan_stats/export.rs | common.md | doc/plans/briefs/verification-core/verification-skeleton/w3-cli-stubs.md |
        | w4-test-jobs | test-job types and store, slot_wait, stubs for submit, load_result, read_log_tail, child_test::run (30 min) | codex sol (why: operator's lane choice) | loom/src/host_verify/test_jobs.rs, loom/src/host_verify/test_jobs/store_tests.rs, loom/src/host_verify/slot_wait.rs, loom/src/host_verify/child_test.rs | common.md D2.2, D2.3 d | doc/plans/briefs/verification-core/verification-skeleton/w4-test-jobs.md |
        | w5-job-routing | JobKind::Test, store::live_record, routing at six runner and child sites, arms, expanded_setup visibility (30 min) | codex sol (why: operator's lane choice; its edits sit on paths existing tests drive: the runner, the child, its watchdog, restart recovery and the store's path functions; a wrong edit changes every gate job) | loom/src/host_verify/mod.rs, loom/src/host_verify/store.rs, loom/src/host_verify/store/groups.rs, loom/src/host_verify/store/live_log.rs, loom/src/host_verify/store/slots.rs, loom/src/host_verify/runner.rs, loom/src/host_verify/runner_records.rs, loom/src/host_verify/child.rs, loom/src/host_verify/child_watchdog.rs, loom/src/host_verify/signals.rs, loom/src/host_verify/apply.rs, loom/src/host_verify/tests_test_routing.rs, loom/src/verify/criteria/runner.rs, loom/src/verify/criteria/mod.rs | common.md D2.2 | doc/plans/briefs/verification-core/verification-skeleton/w5-job-routing.md |
        | w6-unproven-mark | the adapter trait's proven method and the list of eight, the history line's unproven bit, the counter of reruns on an unproven parser, their literal sites; about 22 min | agy neon (why: operator's lane choice) | loom/src/testrun/mod.rs, loom/src/host_verify/results.rs, loom/src/host_verify/results_tests.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/history.rs, loom/src/host_verify/tests_history.rs, loom/src/host_verify/history_contract_tests.rs, loom/src/plan_stats/record.rs, loom/src/plan_stats/gates.rs, loom/src/plan_stats/tests_gates.rs, loom/src/plan_stats/gates_contract_tests.rs, loom/src/plan_stats/tests_files.rs, loom/src/commands/status/ui/tui/plan_overview_tests.rs, loom/src/commands/status/web/model_tests_plan_stats.rs, web/src/api/schema-gates.ts, web/src/api/fixtures/plan-stats-snapshot.json, web/src/components/plan-overview/sample-record.ts | none | doc/plans/briefs/verification-core/verification-skeleton/w6-unproven-mark.md |
        Briefs are in doc/plans/briefs/verification-core/verification-skeleton/. Before spawning, add the plain lines pub mod test_jobs; mod child_test; pub mod slot_wait; to loom/src/host_verify/mod.rs and write the three files as one doc comment line each, so w4 and w5 compile side by side. Start all 6 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: w1-exclusive, w4-test-jobs and w5-job-routing as codex units (gpt-6.2-sol); w2-ceiling-key, w3-cli-stubs and w6-unproven-mark as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's prompt file or brief. Compile seams: w1's new field breaks every struct literal until w1 returns; w4 needs JobKind::Test (w5's first step) and w5 needs w4's functions; w2's fixture regeneration and w3's cargo run need a compiling crate and run last; a unit that cannot run them reports them and the main agent runs them after all units return. Territories are disjoint; workers never spawn subagents. When the last worker returns, check git status --short for edits outside the files, run cargo check --manifest-path loom/Cargo.toml --lib --profile test, then loom check verification-skeleton --static.

        INVARIANTS: a gate job's path through the runner, the job child, the watchdog and restart recovery is unchanged; nothing of a test job is written to current.json, pending.json or a job directory a gate enumerator lists; a criterion without the exclusive key serialises and hashes exactly as before; the ceiling in force is never below 1 and never fails to resolve.

        INTEGRITY (w6): two files that were frozen contracts of plan 1, loom/src/host_verify/history_contract_tests.rs and loom/src/plan_stats/gates_contract_tests.rs, gain the new field in their struct literals (unproven: false, reruns_unproven: None, or Some(0) where a test compares the whole result of gate_stats); no assertion is removed.

        INTEGRITY: Expected events, none a deletion: TI-edit on test files that gain the `exclusive` field in a struct literal: `loom/src/host_verify/tests_runner_recovery.rs`, `loom/src/host_verify/rerun_rules_tests.rs`, `loom/src/models/stage/methods_tests.rs`, `loom/src/verify/contracts/format_gate_tests.rs`, `loom/src/commands/stage/contracts/freeze_tests.rs`, `loom/src/verify/criteria/tests/{shared_assertion,cache_input_runner,cache_contract,criterion_timeout,runner}_tests.rs`, `loom/src/verify/before_after_tests.rs`, `loom/src/plan/schema/host_paths/tests.rs`, `loom/src/plan/schema/tests/{acceptance,base_tree}_tests.rs`, `loom/src/plan/tests/amendment_wiring_tests.rs`, `loom/src/orchestrator/monitor/judge_watchdog_timeout_tests.rs`, `loom/src/orchestrator/core/provision_gate_tests.rs`, `loom/src/fs/tests_stage_loading_{fields,round_trip}.rs`, `loom/tests/token_optimization_contracts.rs`; TI-edit on `loom/src/user_config/tests.rs` (one `LITERAL_DEFAULTS` row, section order), `loom/src/commands/status/web/config_api/tests.rs` (two section lists), `web/src/components/settings-model.test.ts` (six sections become seven). Assertion counts rise, none falls. No TI-decl, no TI-ratchet row: `loom/maintainability-baseline.txt` is not touched by a shrinking file (`child.rs` 374, `runner.rs` 372 and `store.rs` 333 grow by under 30 lines; a worker that would pass 400 reports). Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'mod results;' loom/src/host_verify/mod.rs"
          description: "plan 1's record module is declared"
        - command: "rg -q 'fn job_rel' loom/src/host_verify/store.rs"
          description: "the store's path function is where the briefs place it"
        - command: "rg -qF 'DEFAULT_SLOTS' loom/src/host_verify/runner.rs"
          description: "the runner still has its job limit: stage check-concurrency has not run"
        - command: "rg -qF 'reruns_by_name' loom/src/plan_stats/record.rs"
          description: "plan 1's counter of reruns by name is in the record"
      after_stage:
        - command: "rg -qF 'replaced by stage worker-tests' loom/src/host_verify/child_test.rs"
          description: "the test job child is a stub for worker-tests"
        - command: "rg -qF 'replaced by stage check-settings' loom/src/plan_stats/waits.rs"
          description: "the figure function is a stub for check-settings"
        - command: "rg -qF 'replaced by stage stats-export' loom/src/plan_stats/export.rs"
          description: "the export is a stub for stats-export"
        - command: "rg -qF 'ceilings.check_commands' loom/src/user_config/keys.rs"
          description: "the ceiling key is registered"
        - command: "rg -qF 'pub exclusive: bool' loom/src/models/stage/checks.rs"
          description: "the exclusive mark exists"
        - command: "rg -qF 'fn live_record' loom/src/host_verify/store.rs"
          description: "the store routing for a test job exists"
        - command: "rg -qF 'fn failed_tests_proven' loom/src/testrun/mod.rs"
          description: "the adapter trait says whether its failed-test parser is proven"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage"
          timeout_secs: 1800
          stdout_contains: ["exclusive_is_optional_and_absent_when_false ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config"
          timeout_secs: 1800
          stdout_contains: ["check_commands_key_resolves_project_over_user ... ok", "the_maximum_is_accepted_and_one_more_is_not ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::config"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib config_api"
          timeout_secs: 1800
          stdout_contains: ["the_config_fixture_matches_a_real_payload ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
          stdout_contains: ["a_queued_test_job_is_listed_and_leaves_the_slots_alone ... ok", "a_queued_test_job_is_started_by_one_tick_and_a_restart_interrupts_it ... ok", "slot_wait_round_trips_for_gate_and_test_jobs ... ok", "an_unproven_rerun_is_marked_in_the_history_and_counted ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 1800
          stdout_contains: ["a_rerun_on_an_unproven_parser_is_counted_apart ... ok", "a_record_without_the_counter_reads_as_not_recorded ... ok"]
        - command: "bun run --cwd web test src/api"
          timeout_secs: 600
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria"
          timeout_secs: 1800
          stdout_contains: ["contract_digest_is_stable ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib cli::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test verification_skeleton_contracts"
          timeout_secs: 1800
          stdout_contains: ["loom_test_and_stats_export_resolve ... ok"]
        - "! rg -n '^\\s*slots[:,]|\\bshell\\(.*, ?[0-9]+\\)' loom/src/host_verify/skeleton_contract_tests.rs loom/src/host_verify/tests_test_routing.rs"
        - command: "bun run --cwd web test src/components/settings-model.test.ts src/components/settings-dialog.test.tsx"
          timeout_secs: 600
        - command: "bun run --cwd web typecheck"
          timeout_secs: 600
        - command: "bun run --cwd web lint"
          timeout_secs: 600
        - command: "bun run --cwd web format:check"
          timeout_secs: 600
      files:
        - "loom/src/models/stage/checks.rs"
        - "loom/src/host_verify/tests_runner_recovery.rs"
        - "loom/src/host_verify/rerun_rules_tests.rs"
        - "loom/src/verify/budget.rs"
        - "loom/src/models/stage/methods_tests.rs"
        - "loom/src/verify/contracts/format_gate_tests.rs"
        - "loom/src/commands/stage/contracts/freeze_tests.rs"
        - "loom/src/verify/criteria/tests/shared_assertion_tests.rs"
        - "loom/src/verify/criteria/tests/cache_input_runner_tests.rs"
        - "loom/src/verify/criteria/tests/cache_contract_tests.rs"
        - "loom/src/verify/criteria/tests/criterion_timeout_tests.rs"
        - "loom/src/verify/criteria/tests/runner_tests.rs"
        - "loom/src/verify/criteria/criterion_eval.rs"
        - "loom/src/verify/goal_backward/truths.rs"
        - "loom/src/verify/before_after_tests.rs"
        - "loom/src/plan/schema/host_paths/tests.rs"
        - "loom/src/plan/schema/tests/acceptance_tests.rs"
        - "loom/src/plan/schema/tests/base_tree_tests.rs"
        - "loom/src/plan/tests/amendment_wiring_tests.rs"
        - "loom/src/orchestrator/monitor/judge_watchdog_timeout_tests.rs"
        - "loom/src/orchestrator/core/provision_gate_tests.rs"
        - "loom/src/fs/tests_stage_loading_fields.rs"
        - "loom/src/fs/tests_stage_loading_round_trip.rs"
        - "loom/tests/token_optimization_contracts.rs"
        - "loom/src/models/stage/mod.rs"
        - "loom/src/user_config/ceilings.rs"
        - "loom/src/user_config/ceilings_tests.rs"
        - "loom/src/user_config/keys.rs"
        - "loom/src/user_config/mod.rs"
        - "loom/src/user_config/loaded.rs"
        - "loom/src/user_config/render.rs"
        - "loom/src/user_config/workspace.rs"
        - "loom/src/user_config/value.rs"
        - "loom/src/user_config/parse.rs"
        - "loom/src/user_config/tests.rs"
        - "loom/src/commands/config/tests.rs"
        - "loom/src/commands/status/web/config_api/tests.rs"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-model.ts"
        - "web/src/components/settings-model.test.ts"
        - "loom/src/cli/types.rs"
        - "loom/src/cli/types_stats.rs"
        - "loom/src/cli/mod.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/commands/test.rs"
        - "loom/src/commands/mod.rs"
        - "loom/src/plan_stats/mod.rs"
        - "loom/src/plan_stats/waits.rs"
        - "loom/src/plan_stats/export.rs"
        - "loom/src/host_verify/test_jobs.rs"
        - "loom/src/host_verify/test_jobs/store_tests.rs"
        - "loom/src/host_verify/slot_wait.rs"
        - "loom/src/host_verify/child_test.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/store.rs"
        - "loom/src/host_verify/store/groups.rs"
        - "loom/src/host_verify/store/live_log.rs"
        - "loom/src/host_verify/store/slots.rs"
        - "loom/src/host_verify/runner.rs"
        - "loom/src/host_verify/runner_records.rs"
        - "loom/src/host_verify/child.rs"
        - "loom/src/host_verify/child_watchdog.rs"
        - "loom/src/host_verify/signals.rs"
        - "loom/src/host_verify/apply.rs"
        - "loom/src/host_verify/tests_test_routing.rs"
        - "loom/src/verify/criteria/runner.rs"
        - "loom/src/verify/criteria/mod.rs"
        - "loom/tests/verification_skeleton_contracts.rs"
        - "loom/src/user_config/ceilings_contract_tests.rs"
        - "loom/src/models/stage/exclusive_contract_tests.rs"
        - "loom/src/host_verify/skeleton_contract_tests.rs"
        - "loom/src/testrun/mod.rs"
        - "loom/src/host_verify/results.rs"
        - "loom/src/host_verify/results_tests.rs"
        - "loom/src/host_verify/child_results.rs"
        - "loom/src/host_verify/history.rs"
        - "loom/src/host_verify/tests_history.rs"
        - "loom/src/host_verify/history_contract_tests.rs"
        - "loom/src/plan_stats/record.rs"
        - "loom/src/plan_stats/gates.rs"
        - "loom/src/plan_stats/tests_gates.rs"
        - "loom/src/plan_stats/gates_contract_tests.rs"
        - "loom/src/plan_stats/tests_files.rs"
        - "loom/src/commands/status/ui/tui/plan_overview_tests.rs"
        - "loom/src/commands/status/web/model_tests_plan_stats.rs"
        - "web/src/api/schema-gates.ts"
        - "web/src/api/fixtures/plan-stats-snapshot.json"
        - "web/src/components/plan-overview/sample-record.ts"
      artifacts:
        - "loom/src/host_verify/slot_wait.rs"
        - "loom/src/user_config/ceilings.rs"
      consumer_deferred: "the consumers of the stubs, of the slot-wait file, of the ceiling resolver and of the exclusive mark arrive in worker-tests, check-concurrency, check-settings and stats-export"
      reachable:
        - symbol: queued
          from: tick_host_jobs
          description: "the runner's queued-records step lists test jobs"
        - symbol: live_record
          from: run_job
          description: "the job child reaches a test job through the store routing"
      contracts:
        - id: loom-test-and-stats-export-resolve
          file: loom/tests/verification_skeleton_contracts.rs
          scenario: "Built binary via `env!(\"CARGO_BIN_EXE_loom\")`, cleared environment, empty temp cwd (pattern of `loom/tests/removed_commands_contracts.rs`): `loom test --help` exits 0 and names `--timeout-secs`; `loom test` with no command fails at parse; `loom stats export --help` names `--out`; `loom stats export` without `--out` fails at parse. Never runs a stub"
          rejects: "an entry missing from the command tree, a flag renamed, a stub reached by a parse failure"
        - id: check-commands-key-resolves-project-over-user
          file: loom/src/user_config/ceilings_contract_tests.rs
          scenario: "`redirect_user_config` to a temp file, a temp `work_dir`: default 4; user 6 gives 6; project 2 with user 6 gives 2; project 256 gives 256; project 0, project 257 and an unparsable project file fall to the user value; `keys::spec(\"ceilings.check_commands\")` parses `\"0\"` and `\"257\"` to an error that names the key and `\"256\"` to a value; the key is last in `KEYS`"
          rejects: "project not winning, default other than 4, minimum 0 accepted, a value shown that the pool does not enforce, a failing read"
        - id: exclusive-is-optional-and-absent-when-false
          file: loom/src/models/stage/exclusive_contract_tests.rs
          scenario: "a criterion written in YAML as an object with only command: x parses with exclusive == false and serialises without the word exclusive; the same with exclusive: true parses, round-trips through the stage file form and serialises with it; a before_stage or after_stage check accepts the key the same way. Precondition: the YAML goes through the same deserialiser a plan criterion does (the untagged AcceptanceCriterion), so an unknown key would be an error"
          rejects: "a field that always serialises (it would change the hash every existing attestation holds over the acceptance list), or one accepted only on acceptance criteria"
        - id: a-queued-test-job-is-listed-and-leaves-the-slots-alone
          file: loom/src/host_verify/skeleton_contract_tests.rs
          scenario: "temp state root; a Test record in state Queued saved with `test_jobs::save_record`: `test_jobs::queued` lists it; `store::load_current` is `None`; no `current.json` or `pending.json`; `store::job_ids` is empty"
          rejects: "a test job written to a slot or to a 32-hex directory"
        - id: a-queued-test-job-is-started-by-one-tick-and-a-restart-interrupts-it
          file: loom/src/host_verify/skeleton_contract_tests.rs
          scenario: "stand-in child in the manner of `tests_runner.rs` (`require_guardians!`). Build the runner's configuration as `let mut config = RunnerConfig::daemon_default()?; config.program = \"/bin/sh\".into(); config.args_prefix = vec![\"-c\".into(), script.into(), \"sh\".into()];`, never through `tests_runner::shell` and never as a `RunnerConfig` literal: stage check-concurrency deletes the job count both carry, and a file it does not own must compile afterwards. The Test job is saved with `test_jobs::save_record` and `test_jobs::save_request` (timeout_secs 60; without a request the runner fails the job, because its deadline comes from it). One `HostJobRunner::tick` makes the Test record Running with a pid; a gate job of the same stage in `current.json` is unchanged and still runs; `recover_after_restart` then returns the test record Interrupted; a queued one is untouched"
          rejects: "a runner that ignores test jobs, one that retires them as \"not current\", one that restarts them"
        - id: slot-wait-round-trips-for-gate-and-test-jobs
          file: loom/src/host_verify/skeleton_contract_tests.rs
          scenario: "`save_slot_wait`/`load_slot_wait` for `JobKind::Check` and `JobKind::Test` (the Test record saved first); absent is `None`; a corrupt file is an error"
          rejects: "one kind written to the other's directory"
        - id: an-unproven-rerun-is-marked-in-the-history-and-counted
          file: loom/src/host_verify/skeleton_contract_tests.rs
          scenario: "three parts in one test. (a) Through testrun::registry::by_name: failed_tests_proven() is false for rspec, gradle, maven, sbt, phpunit, pest, swift-test and mix-test and true for every other registered adapter. (b) history::record_ended for an ended check job whose run fact has by_name Some(2) and unproven true (written with save_run_facts): the history line's criterion has unproven true whatever its summary holds; the same job with unproven false in the fact and a summary that quotes testrun::UNPROVEN_RERUN_MARK has false. Precondition: record_ended reads the job's run-facts.json and its result; build both through the store as plan 1's history tests do. (c) plan_stats::gates::gate_stats over those two lines: reruns_by_name 2 and reruns_unproven Some(1); the JSON text of a GateStats without the key parses with reruns_unproven None"
          rejects: "a mark kept as a comment only, a history line that marks every rerun by name or none or reads the mark out of a summary, or a counter that reads 0 for a record that never recorded it"

    - id: adapters-scripted
      name: "Failed-test names for bun-test, mocha, node-test, minitest, rspec and unittest"
      summary: "Six test-runner adapters learn to name the failed tests of a run and to narrow a check command to them, so a failed check of a project on one of these runners reruns its failed tests by name. Each parser is written against recorded output of its own runner; rspec stays marked unproven."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decision D2.5 of doc/plans/briefs/verification-core/common.md. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: adapters-scripted").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. Six test-runner adapters gain the two methods of rule G4: bun-test, mocha, node-test, minitest, rspec, unittest. For adapter <a> with file stem <stem> (bun-test is bun_test): a new submodule loom/src/testrun/adapters/<stem>/failed.rs holds the parser (it names the failed tests of a run from its console output) and the narrowing rule (it narrows the criterion's own argv to those tests and keeps every other argument); its tests go in loom/src/testrun/adapters/<stem>/failed_tests.rs; the adapter file gains the mod line and the bodies of TestRunnerAdapter::failed_tests and TestRunnerAdapter::failed_only_argv that call the submodule. failed_tests returns None for output that shows none of its runner's failure lines, for a build or load failure, and when its distinct names do not number the failures the adapter's own parse counts in the same output. failed_only_argv returns None for an argv the adapter does not recognise, for a name it cannot select unambiguously, for an argv that already carries a selection it cannot merge with and for a command that may end its run before every test ran and that plan 1's stops_early does not refuse (unittest -f, mocha -b, rspec -n): the names then account for every failure shown while other tests never ran, and a rerun by name would pass the criterion without them; a name holding the runner's pattern characters selects only itself. No file is shared between adapters: loom/src/testrun/failed.rs, failed_tests.rs, mod.rs, tests.rs and rerun_argv.rs are not edited.

        PUBLIC SURFACE (the contract session writes against these; loom::testrun is public):
        - loom::testrun::registry::by_name(name: &str) -> Option<&'static dyn TestRunnerAdapter>, with the adapter names bun-test, mocha, node-test, minitest, rspec, unittest.
        - loom::testrun::RunOutput { stdout: &str, stderr: &str, exit_code: Option<i32> }.
        - TestRunnerAdapter::failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>>.
        - TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> (the trait method plan 1 adds; default None).
        - loom::testrun::rerun::{sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>, narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>} (plan 1).
        - Recorded runs: loom/src/testrun/fixtures/<adapter>/failed/<scenario>.stdout, .stderr and .meta (its exit: line), read at run time from CARGO_MANIFEST_DIR; the expected names of each scenario are in the adapter's brief.
        - The contract file loom/tests/scripted_rerun_contracts.rs is an integration target of its own and needs no module declaration. It holds only contract tests; each test function is named after its contract id with every hyphen replaced by an underscore.
        CONTRACT SESSION: before writing the tests, copy the recorded runs byte for byte from doc/plans/briefs/verification-core/fixtures/<adapter>/failed/ and doc/plans/briefs/verification-core/fixtures/<adapter>/project/ to the same directory names under loom/src/testrun/fixtures/<adapter>/ for each adapter of this stage (cp -R, then diff -r). They are harness files and are frozen with the contracts: the recorded runs are evidence and no worker edits them. Copy nothing else: PROVENANCE.md belongs to the workers.

        WORKERS (one per adapter):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | bun-test | failed_tests and failed_only_argv for bun-test; about 20 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/bun_test.rs, loom/src/testrun/adapters/bun_test/failed.rs, loom/src/testrun/adapters/bun_test/failed_tests.rs, loom/src/testrun/fixtures/bun-test/PROVENANCE.md, loom/src/testrun/fixtures/bun-test/one-fail.stderr, loom/src/testrun/fixtures/bun-test/one-fail.nocolor.stderr, loom/src/testrun/fixtures/bun-test/suite.stderr, loom/src/testrun/fixtures/bun-test/suite.nocolor.stderr | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/bun-test.md |
        | mocha | failed_tests and failed_only_argv for mocha; about 28 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/mocha.rs, loom/src/testrun/adapters/mocha/failed.rs, loom/src/testrun/adapters/mocha/failed_tests.rs, loom/src/testrun/fixtures/mocha/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/mocha.md |
        | node-test | failed_tests and failed_only_argv for node-test; about 30 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/node_test.rs, loom/src/testrun/adapters/node_test/failed.rs, loom/src/testrun/adapters/node_test/failed_tests.rs, loom/src/testrun/fixtures/node-test/PROVENANCE.md, loom/src/testrun/fixtures/node-test/one-fail.stdout, loom/src/testrun/fixtures/node-test/one-fail.nocolor.stdout, loom/src/testrun/fixtures/node-test/suite.stdout, loom/src/testrun/fixtures/node-test/suite.nocolor.stdout | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/node-test.md |
        | minitest | failed_tests and failed_only_argv for minitest; about 25 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/minitest.rs, loom/src/testrun/adapters/minitest/failed.rs, loom/src/testrun/adapters/minitest/failed_tests.rs, loom/src/testrun/fixtures/minitest/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/minitest.md |
        | rspec | failed_tests and failed_only_argv for rspec, unproven; about 22 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/rspec.rs, loom/src/testrun/adapters/rspec/failed.rs, loom/src/testrun/adapters/rspec/failed_tests.rs, loom/src/testrun/fixtures/rspec/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/rspec.md |
        | unittest | failed_tests and failed_only_argv for unittest; about 25 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/unittest.rs, loom/src/testrun/adapters/unittest/failed.rs, loom/src/testrun/adapters/unittest/failed_tests.rs, loom/src/testrun/fixtures/unittest/PROVENANCE.md, loom/src/testrun/fixtures/unittest/one-fail.stderr, loom/src/testrun/fixtures/unittest/suite.stderr | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-scripted/unittest.md |
        Start all 6 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: bun-test, node-test and unittest as codex units (gpt-6.2-sol); mocha, minitest and rspec as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Territories are disjoint; workers never spawn subagents. Name the frozen contract file and the frozen recorded runs read-only in every unit's prompt file or brief. Each worker writes its submodule and tests, edits its adapter file, extends or creates its PROVENANCE.md (and TESTS.md where its row lists it), and runs only its own module's tests. Where a brief tells its worker to copy the recorded runs, the contract session has already copied and frozen them: the worker compares them with diff -r against the plan's copy, reports a difference and writes nothing under failed/ or project/. When the last worker returns, check git status --short for edits outside the files, then cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        EXISTING FIXTURES: the recorded runs at the top of fixtures/bun-test, fixtures/node-test, fixtures/unittest hold the working directory of the session that captured them (a temporary path with a numeric user id and a session id). The worker of each of those adapters replaces that path prefix with /home/user/project in the files its row lists and changes nothing else; the adapter's existing tests still pass. These files are no harness and no assertion changes, so no test-integrity event is expected from them.

        INTEGRITY: no expected event. The adapter files whose names end in _test.rs are read by the test-integrity scan as test files; this stage adds lines to them and removes no assertion. Paste this paragraph into every reviewer prompt.

        REVIEW: the first-round reviewer judges each parser against the recorded runs of its own runner and never against another runner's, and each narrowing rule against the flag documentation its brief cites.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn failed_only_argv' loom/src/testrun/mod.rs"
          description: "plan 1's adapter trait carries failed_only_argv"
      after_stage:
        - command: "rg -qF \"fn failed_only_argv\" loom/src/testrun/adapters/bun_test.rs"
          description: "the first adapter of the stage narrows its own command"
        - command: "test -f loom/src/testrun/adapters/bun_test/failed.rs"
          description: "its failed-test module exists"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::bun_test"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_keeps_the_other_arguments ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::mocha"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::node_test"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_puts_the_flags_right_after_test_and_keeps_the_rest ... ok", "a_reporter_that_hides_an_empty_selection_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::minitest"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::rspec"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::unittest"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_gives_none ... ok", "narrowing_replaces_the_operands_and_keeps_the_options ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok", "an_unexpected_success_names_nothing ... ok", "expected_failures_are_not_counted_as_failures ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test scripted_rerun_contracts"
          timeout_secs: 1200
          stdout_contains: ["scripted_foreign_failures_name_nothing ... ok", "scripted_names_with_pattern_characters_select_only_themselves ... ok", "unittest_failed_test_reruns_by_name_through_a_stub ... ok", "scripted_early_stop_commands_are_never_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "test $(rg -lF \"fn failed_tests\" loom/src/testrun/adapters/bun_test.rs loom/src/testrun/adapters/mocha.rs loom/src/testrun/adapters/node_test.rs loom/src/testrun/adapters/minitest.rs loom/src/testrun/adapters/rspec.rs loom/src/testrun/adapters/unittest.rs | wc -l) -eq 6"
        - "test $(rg -lF \"fn failed_only_argv\" loom/src/testrun/adapters/bun_test.rs loom/src/testrun/adapters/mocha.rs loom/src/testrun/adapters/node_test.rs loom/src/testrun/adapters/minitest.rs loom/src/testrun/adapters/rspec.rs loom/src/testrun/adapters/unittest.rs | wc -l) -eq 6"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/rspec/failed.rs"
        - "! rg -qF '/runner-projects/' loom/src/testrun/fixtures/bun-test loom/src/testrun/fixtures/node-test loom/src/testrun/fixtures/unittest"
      files:
        - "loom/src/testrun/adapters/bun_test.rs"
        - "loom/src/testrun/adapters/bun_test/failed.rs"
        - "loom/src/testrun/adapters/bun_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/bun-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/bun-test/failed/**"
        - "loom/src/testrun/fixtures/bun-test/project/**"
        - "loom/src/testrun/adapters/mocha.rs"
        - "loom/src/testrun/adapters/mocha/failed.rs"
        - "loom/src/testrun/adapters/mocha/failed_tests.rs"
        - "loom/src/testrun/fixtures/mocha/PROVENANCE.md"
        - "loom/src/testrun/fixtures/mocha/failed/**"
        - "loom/src/testrun/fixtures/mocha/project/**"
        - "loom/src/testrun/adapters/node_test.rs"
        - "loom/src/testrun/adapters/node_test/failed.rs"
        - "loom/src/testrun/adapters/node_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/node-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/node-test/failed/**"
        - "loom/src/testrun/fixtures/node-test/project/**"
        - "loom/src/testrun/adapters/minitest.rs"
        - "loom/src/testrun/adapters/minitest/failed.rs"
        - "loom/src/testrun/adapters/minitest/failed_tests.rs"
        - "loom/src/testrun/fixtures/minitest/PROVENANCE.md"
        - "loom/src/testrun/fixtures/minitest/failed/**"
        - "loom/src/testrun/fixtures/minitest/project/**"
        - "loom/src/testrun/adapters/rspec.rs"
        - "loom/src/testrun/adapters/rspec/failed.rs"
        - "loom/src/testrun/adapters/rspec/failed_tests.rs"
        - "loom/src/testrun/fixtures/rspec/PROVENANCE.md"
        - "loom/src/testrun/fixtures/rspec/failed/**"
        - "loom/src/testrun/fixtures/rspec/project/**"
        - "loom/src/testrun/adapters/unittest.rs"
        - "loom/src/testrun/adapters/unittest/failed.rs"
        - "loom/src/testrun/adapters/unittest/failed_tests.rs"
        - "loom/src/testrun/fixtures/unittest/PROVENANCE.md"
        - "loom/src/testrun/fixtures/unittest/failed/**"
        - "loom/src/testrun/fixtures/unittest/project/**"
        - "loom/tests/scripted_rerun_contracts.rs"
        - "loom/src/testrun/fixtures/bun-test/one-fail.stderr"
        - "loom/src/testrun/fixtures/bun-test/one-fail.nocolor.stderr"
        - "loom/src/testrun/fixtures/bun-test/suite.stderr"
        - "loom/src/testrun/fixtures/bun-test/suite.nocolor.stderr"
        - "loom/src/testrun/fixtures/node-test/one-fail.stdout"
        - "loom/src/testrun/fixtures/node-test/one-fail.nocolor.stdout"
        - "loom/src/testrun/fixtures/node-test/suite.stdout"
        - "loom/src/testrun/fixtures/node-test/suite.nocolor.stdout"
        - "loom/src/testrun/fixtures/unittest/one-fail.stderr"
        - "loom/src/testrun/fixtures/unittest/suite.stderr"
      harness:
        - "loom/src/testrun/fixtures/bun-test/failed/**"
        - "loom/src/testrun/fixtures/bun-test/project/**"
        - "loom/src/testrun/fixtures/mocha/failed/**"
        - "loom/src/testrun/fixtures/mocha/project/**"
        - "loom/src/testrun/fixtures/node-test/failed/**"
        - "loom/src/testrun/fixtures/node-test/project/**"
        - "loom/src/testrun/fixtures/minitest/failed/**"
        - "loom/src/testrun/fixtures/minitest/project/**"
        - "loom/src/testrun/fixtures/rspec/failed/**"
        - "loom/src/testrun/fixtures/rspec/project/**"
        - "loom/src/testrun/fixtures/unittest/failed/**"
        - "loom/src/testrun/fixtures/unittest/project/**"
      artifacts:
        - "loom/src/testrun/adapters/bun_test/failed.rs"
        - "loom/src/testrun/adapters/mocha/failed.rs"
        - "loom/src/testrun/adapters/node_test/failed.rs"
        - "loom/src/testrun/adapters/minitest/failed.rs"
        - "loom/src/testrun/adapters/rspec/failed.rs"
        - "loom/src/testrun/adapters/unittest/failed.rs"
      wiring:
        - source: "loom/src/testrun/adapters/bun_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the bun-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/mocha.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the mocha adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/node_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the node-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/minitest.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the minitest adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/rspec.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the rspec adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/unittest.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the unittest adapter's trait method calls its narrowing rule"
      contracts:
        - id: scripted-foreign-failures-name-nothing
          file: loom/tests/scripted_rerun_contracts.rs
          scenario: "For each of bun-test, mocha, node-test, minitest, rspec, unittest (registry::by_name), call failed_tests on the `one-fail` and `suite` scenarios of cargo-test, cargo-nextest, go-test, pytest, vitest, jest and of the other five. Preconditions: the line rule must find a header of its own runner, then `parse` count agreement must hold; both fail on foreign text. Every call must be None."
          rejects: "a line rule loose enough to read another runner's failure line (`not ok`, `FAIL:`, `1) `, `FAILED`) as a failed test"
        - id: scripted-names-with-pattern-characters-select-only-themselves
          file: loom/tests/scripted_rerun_contracts.rs
          scenario: "For bun-test, mocha, node-test, minitest and rspec, failed_tests on the recorded `failed/pattern` run gives a list that holds the target name: `adds (2 + 2) [x] $1 ^a|b.c*` for bun-test, mocha and node-test, `NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*` for minitest, `Names adds (2 + 2) [x] $1 ^a|b.c*` for rspec (the bun-test, node-test and minitest runs hold a second failed test, so the list has two names there); with the target name alone, failed_only_argv of the adapter's own argv (`bun test names.test.js`, `node --test names.test.js`, `mocha names.test.js`, `ruby -Itest test/names_test.rb`, `rspec spec/names_spec.rb`) returns Some; the word that carries the pattern (the word after `-t`, the `--test-name-pattern=` word, the word after `--grep`, `-n` or `-E`, stripped of `/` for minitest) is compiled with the regex crate and tested against the failing name, `plain words pass` and the name plus ` suffix`: it matches the first only. For bun-test also the name `outer > item` of the recorded `failed/ambiguous` run: its pattern matches `outer > item` and `outer item`, the two titles bun prints alike, and not `outer items`; the recorded `failed/selected-ambiguous` run of that pattern classifies as failed. For unittest the same fixture gives failed_tests None. Preconditions: sole count agreement; the argv must be recognised by the adapter."
          rejects: "an escaped-but-unanchored selector, an unescaped one, a pattern word that selects the name's siblings, or one that leaves out the failed test and passes on a neighbour"
        - id: unittest-failed-test-reruns-by-name-through-a-stub
          file: loom/tests/scripted_rerun_contracts.rs
          scenario: "In a TempDir write an executable `bin/python3` (sh script, mode 0755, unix only) that appends its argv to a marker file in a second TempDir and prints the recorded `one-fail` of unittest (stderr, exit 1) unless its argv holds `test_fixture.FixtureTests.test_beta_fails`, when it prints the recorded `one-pass` (exit 0). Command `./bin/python3 -m unittest test_fixture -v`. Preconditions named in the test: no shell metacharacter in the command, exactly one simple command, `located_invocations` argv equals the raw argv, the adapter recognises it (sole_runner_invocation), the narrowed dir equals cwd (narrowed_command). Run the command with `sh -c` in cwd, build RunOutput from the captured streams, failed_tests is Some([\"test_fixture.FixtureTests.test_beta_fails\"]), narrowed_command is `./bin/python3 -m unittest -v test_fixture.FixtureTests.test_beta_fails`, run it: exit 0, the marker holds two lines, the second equals the narrowed argv. Second half: the stub prints `error` and exits 1: failed_tests is None and no narrowed command exists."
          rejects: "a rerun that keeps the module operand (runs the whole file again), drops `-v` or another flag, narrows when no test was named, or names a test through `-k`"
        - id: scripted-early-stop-commands-are-never-narrowed
          file: loom/tests/scripted_rerun_contracts.rs
          scenario: "In a TempDir, through sole_runner_invocation and narrowed_command, each with one name its rule accepts. Some for `python3 -m unittest test_a -v`, `mocha a.test.js`, `rspec spec/a_spec.rb`, `ruby -Itest test/a_test.rb`, `bun test a.test.js`. None for the same commands with, in turn: `-f`, `-vf`, `--failfast` (unittest); `-b`, `--bail` (mocha); `--fail-fast`, `--fail-fast=2`, `-n` (rspec); `--fail-fast` (minitest); `--bail`, `--bail=2` (bun). Preconditions: one simple command without shell metacharacters, recognised by the adapter; the Some half fails while an adapter keeps the trait's default None"
          rejects: "a rerun by name of a run that ended at its first failure: the tests after it never ran, the count of failures agrees with the names, and the criterion passes without them"

    - id: adapters-jvm-php-dotnet
      name: "Failed-test names for gradle, maven, sbt, phpunit, pest and dotnet-test"
      summary: "Six test-runner adapters learn to name the failed tests of a run and to narrow a check command to them. dotnet-test is written against captured runs; gradle, maven, sbt, phpunit and pest are written against their documented formats and stay marked unproven until a real run is recorded."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decision D2.5 of doc/plans/briefs/verification-core/common.md. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: adapters-jvm-php-dotnet").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. Six test-runner adapters gain the two methods of rule G4: dotnet-test, gradle, maven, sbt, phpunit, pest. For adapter <a> with file stem <stem> (bun-test is bun_test): a new submodule loom/src/testrun/adapters/<stem>/failed.rs holds the parser (it names the failed tests of a run from its console output) and the narrowing rule (it narrows the criterion's own argv to those tests and keeps every other argument); its tests go in loom/src/testrun/adapters/<stem>/failed_tests.rs; the adapter file gains the mod line and the bodies of TestRunnerAdapter::failed_tests and TestRunnerAdapter::failed_only_argv that call the submodule. failed_tests returns None for output that shows none of its runner's failure lines, for a build or load failure, and when its distinct names do not number the failures the adapter's own parse counts in the same output. failed_only_argv returns None for an argv the adapter does not recognise, for a name it cannot select unambiguously, for an argv that already carries a selection it cannot merge with and for a command that may end its run before every test ran and that plan 1's stops_early does not refuse (phpunit and pest --stop-on-*, pest --retry, a bare gradle test without --continue, sbt with a second command, the dotnet run settings that stop on a failure, maven's skipAfterFailureCount): the names then account for every failure shown while other tests never ran, and a rerun by name would pass the criterion without them. Maven stops its reactor at the first failing module with no flag, so its adapter also overrides TestRunnerAdapter::names_every_failure (plan 1's method): false when the reactor summary shows a SKIPPED module, a forked test JVM died or the output does not show the end of the build; dotnet-test overrides it too: false when the test host crashed; a name holding the runner's pattern characters selects only itself. No file is shared between adapters: loom/src/testrun/failed.rs, failed_tests.rs, mod.rs, tests.rs and rerun_argv.rs are not edited.

        PUBLIC SURFACE (the contract session writes against these; loom::testrun is public):
        - loom::testrun::registry::by_name(name: &str) -> Option<&'static dyn TestRunnerAdapter>, with the adapter names dotnet-test, gradle, maven, sbt, phpunit, pest.
        - loom::testrun::RunOutput { stdout: &str, stderr: &str, exit_code: Option<i32> }.
        - TestRunnerAdapter::failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>>.
        - TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> (the trait method plan 1 adds; default None).
        - loom::testrun::rerun::{sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>, narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>} (plan 1).
        - Recorded runs: loom/src/testrun/fixtures/<adapter>/failed/<scenario>.stdout, .stderr and .meta (its exit: line), read at run time from CARGO_MANIFEST_DIR; the expected names of each scenario are in the adapter's brief.
        - The contract file loom/tests/adapters_jvm_php_dotnet_contracts.rs is an integration target of its own and needs no module declaration. It holds only contract tests; each test function is named after its contract id with every hyphen replaced by an underscore.
        CONTRACT SESSION: before writing the tests, copy the recorded runs byte for byte from doc/plans/briefs/verification-core/fixtures/<adapter>/failed/ to the same directory names under loom/src/testrun/fixtures/<adapter>/ for each adapter of this stage (cp -R, then diff -r). They are harness files and are frozen with the contracts: the recorded runs are evidence and no worker edits them. Copy nothing else: PROVENANCE.md belongs to the workers.

        WORKERS (one per adapter):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | dotnet-test | failed_tests and failed_only_argv for dotnet-test; about 25 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/dotnet_test.rs, loom/src/testrun/adapters/dotnet_test/failed.rs, loom/src/testrun/adapters/dotnet_test/failed_tests.rs, loom/src/testrun/fixtures/dotnet-test/PROVENANCE.md, loom/src/testrun/fixtures/dotnet-test/TESTS.md, loom/src/testrun/fixtures/dotnet-test/build-error.stdout, loom/src/testrun/fixtures/dotnet-test/no-match.stdout, loom/src/testrun/fixtures/dotnet-test/no-match.nocolor.stdout, loom/src/testrun/fixtures/dotnet-test/one-fail.stdout, loom/src/testrun/fixtures/dotnet-test/one-fail.nocolor.stdout, loom/src/testrun/fixtures/dotnet-test/one-pass.stdout, loom/src/testrun/fixtures/dotnet-test/one-pass.nocolor.stdout, loom/src/testrun/fixtures/dotnet-test/suite.stdout, loom/src/testrun/fixtures/dotnet-test/suite.nocolor.stdout | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/dotnet-test.md |
        | gradle | failed_tests and failed_only_argv for gradle, unproven; about 25 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/gradle.rs, loom/src/testrun/adapters/gradle/failed.rs, loom/src/testrun/adapters/gradle/failed_tests.rs, loom/src/testrun/fixtures/gradle/PROVENANCE.md, loom/src/testrun/fixtures/gradle/TESTS.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/gradle.md |
        | maven | failed_tests and failed_only_argv for maven, unproven; about 20 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/maven.rs, loom/src/testrun/adapters/maven/failed.rs, loom/src/testrun/adapters/maven/failed_tests.rs, loom/src/testrun/fixtures/maven/PROVENANCE.md, loom/src/testrun/fixtures/maven/TESTS.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/maven.md |
        | sbt | failed_tests and failed_only_argv for sbt, unproven; about 30 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/sbt.rs, loom/src/testrun/adapters/sbt/failed.rs, loom/src/testrun/adapters/sbt/failed_tests.rs, loom/src/testrun/fixtures/sbt/PROVENANCE.md, loom/src/testrun/fixtures/sbt/TESTS.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/sbt.md |
        | phpunit | failed_tests and failed_only_argv for phpunit, unproven; about 20 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/phpunit.rs, loom/src/testrun/adapters/phpunit/failed.rs, loom/src/testrun/adapters/phpunit/failed_tests.rs, loom/src/testrun/fixtures/phpunit/PROVENANCE.md, loom/src/testrun/fixtures/phpunit/TESTS.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/phpunit.md |
        | pest | failed_tests and failed_only_argv for pest, unproven; about 20 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/pest.rs, loom/src/testrun/adapters/pest/failed.rs, loom/src/testrun/adapters/pest/failed_tests.rs, loom/src/testrun/fixtures/pest/PROVENANCE.md, loom/src/testrun/fixtures/pest/TESTS.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-jvm-php-dotnet/pest.md |
        Start all 6 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: dotnet-test, gradle and maven as codex units (gpt-6.2-sol); sbt, phpunit and pest as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Territories are disjoint; workers never spawn subagents. Name the frozen contract file and the frozen recorded runs read-only in every unit's prompt file or brief. Each worker writes its submodule and tests, edits its adapter file, extends or creates its PROVENANCE.md (and TESTS.md where its row lists it), and runs only its own module's tests. Where a brief tells its worker to copy the recorded runs, the contract session has already copied and frozen them: the worker compares them with diff -r against the plan's copy, reports a difference and writes nothing under failed/ or project/. When the last worker returns, check git status --short for edits outside the files, then cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        EXISTING FIXTURES: the recorded runs at the top of fixtures/dotnet-test hold the working directory of the session that captured them (a temporary path with a numeric user id and a session id). The worker of each of those adapters replaces that path prefix with /home/user/project in the files its row lists and changes nothing else; the adapter's existing tests still pass. These files are no harness and no assertion changes, so no test-integrity event is expected from them.

        INTEGRITY: no expected event. The adapter files whose names end in _test.rs are read by the test-integrity scan as test files; this stage adds lines to them and removes no assertion. Paste this paragraph into every reviewer prompt.

        REVIEW: the first-round reviewer judges each parser against the recorded runs of its own runner and never against another runner's, and each narrowing rule against the flag documentation its brief cites.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn failed_only_argv' loom/src/testrun/mod.rs"
          description: "plan 1's adapter trait carries failed_only_argv"
      after_stage:
        - command: "rg -qF \"fn failed_only_argv\" loom/src/testrun/adapters/dotnet_test.rs"
          description: "the first adapter of the stage narrows its own command"
        - command: "test -f loom/src/testrun/adapters/dotnet_test/failed.rs"
          description: "its failed-test module exists"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::dotnet_test"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok", "a_crashed_test_host_does_not_name_every_failure ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::gradle"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok", "two_names_are_not_narrowed_because_a_pass_prints_no_count ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::maven"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok", "a_reactor_that_skipped_a_module_does_not_name_every_failure ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::sbt"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok", "a_passing_suite_beside_the_failed_one_is_ignored ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::phpunit"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::pest"
          timeout_secs: 1200
          stdout_contains: ["each_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test adapters_jvm_php_dotnet_contracts"
          timeout_secs: 1200
          stdout_contains: ["jvm_php_dotnet_adapters_name_their_failed_tests ... ok", "a_count_that_disagrees_with_the_names_narrows_nothing ... ok", "a_narrowed_argv_keeps_the_criterions_arguments_and_refuses_a_second_selection ... ok", "jvm_php_dotnet_early_stops_are_never_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "test $(rg -lF \"fn failed_tests\" loom/src/testrun/adapters/dotnet_test.rs loom/src/testrun/adapters/gradle.rs loom/src/testrun/adapters/maven.rs loom/src/testrun/adapters/sbt.rs loom/src/testrun/adapters/phpunit.rs loom/src/testrun/adapters/pest.rs | wc -l) -eq 6"
        - "test $(rg -lF \"fn failed_only_argv\" loom/src/testrun/adapters/dotnet_test.rs loom/src/testrun/adapters/gradle.rs loom/src/testrun/adapters/maven.rs loom/src/testrun/adapters/sbt.rs loom/src/testrun/adapters/phpunit.rs loom/src/testrun/adapters/pest.rs | wc -l) -eq 6"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/gradle/failed.rs"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/maven/failed.rs"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/sbt/failed.rs"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/phpunit/failed.rs"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/pest/failed.rs"
        - "! rg -qF '/runner-projects/' loom/src/testrun/fixtures/dotnet-test"
      files:
        - "loom/src/testrun/adapters/dotnet_test.rs"
        - "loom/src/testrun/adapters/dotnet_test/failed.rs"
        - "loom/src/testrun/adapters/dotnet_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/dotnet-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/dotnet-test/TESTS.md"
        - "loom/src/testrun/fixtures/dotnet-test/failed/**"
        - "loom/src/testrun/adapters/gradle.rs"
        - "loom/src/testrun/adapters/gradle/failed.rs"
        - "loom/src/testrun/adapters/gradle/failed_tests.rs"
        - "loom/src/testrun/fixtures/gradle/PROVENANCE.md"
        - "loom/src/testrun/fixtures/gradle/TESTS.md"
        - "loom/src/testrun/fixtures/gradle/failed/**"
        - "loom/src/testrun/adapters/maven.rs"
        - "loom/src/testrun/adapters/maven/failed.rs"
        - "loom/src/testrun/adapters/maven/failed_tests.rs"
        - "loom/src/testrun/fixtures/maven/PROVENANCE.md"
        - "loom/src/testrun/fixtures/maven/TESTS.md"
        - "loom/src/testrun/fixtures/maven/failed/**"
        - "loom/src/testrun/adapters/sbt.rs"
        - "loom/src/testrun/adapters/sbt/failed.rs"
        - "loom/src/testrun/adapters/sbt/failed_tests.rs"
        - "loom/src/testrun/fixtures/sbt/PROVENANCE.md"
        - "loom/src/testrun/fixtures/sbt/TESTS.md"
        - "loom/src/testrun/fixtures/sbt/failed/**"
        - "loom/src/testrun/adapters/phpunit.rs"
        - "loom/src/testrun/adapters/phpunit/failed.rs"
        - "loom/src/testrun/adapters/phpunit/failed_tests.rs"
        - "loom/src/testrun/fixtures/phpunit/PROVENANCE.md"
        - "loom/src/testrun/fixtures/phpunit/TESTS.md"
        - "loom/src/testrun/fixtures/phpunit/failed/**"
        - "loom/src/testrun/adapters/pest.rs"
        - "loom/src/testrun/adapters/pest/failed.rs"
        - "loom/src/testrun/adapters/pest/failed_tests.rs"
        - "loom/src/testrun/fixtures/pest/PROVENANCE.md"
        - "loom/src/testrun/fixtures/pest/TESTS.md"
        - "loom/src/testrun/fixtures/pest/failed/**"
        - "loom/tests/adapters_jvm_php_dotnet_contracts.rs"
        - "loom/src/testrun/fixtures/dotnet-test/build-error.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/no-match.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/no-match.nocolor.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/one-fail.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/one-fail.nocolor.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/one-pass.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/one-pass.nocolor.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/suite.stdout"
        - "loom/src/testrun/fixtures/dotnet-test/suite.nocolor.stdout"
      harness:
        - "loom/src/testrun/fixtures/dotnet-test/failed/**"
        - "loom/src/testrun/fixtures/gradle/failed/**"
        - "loom/src/testrun/fixtures/maven/failed/**"
        - "loom/src/testrun/fixtures/sbt/failed/**"
        - "loom/src/testrun/fixtures/phpunit/failed/**"
        - "loom/src/testrun/fixtures/pest/failed/**"
      artifacts:
        - "loom/src/testrun/adapters/dotnet_test/failed.rs"
        - "loom/src/testrun/adapters/gradle/failed.rs"
        - "loom/src/testrun/adapters/maven/failed.rs"
        - "loom/src/testrun/adapters/sbt/failed.rs"
        - "loom/src/testrun/adapters/phpunit/failed.rs"
        - "loom/src/testrun/adapters/pest/failed.rs"
      wiring:
        - source: "loom/src/testrun/adapters/dotnet_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the dotnet-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/gradle.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the gradle adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/maven.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the maven adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/sbt.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the sbt adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/phpunit.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the phpunit adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/pest.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the pest adapter's trait method calls its narrowing rule"
      contracts:
        - id: jvm-php-dotnet-adapters-name-their-failed-tests
          file: loom/tests/adapters_jvm_php_dotnet_contracts.rs
          scenario: "For each of dotnet-test (failed/one-fail.multi, 7 names), gradle (one-fail.multi, 3), maven (one-fail.methods, 2), sbt (one-fail.scalatest, 2), phpunit (one-fail.multi, 2), pest (one-fail.multi, 2): read the fixture, call registry::by_name(<adapter>).failed_tests with its stdout, stderr and exit 1; checks the returned names equal the expected set. Preconditions named: the adapter's own parse must report a failed count equal to the number of distinct names and build_failed false (else None); the output must hold the runner's own failure lines (else None); passing and no-match root fixtures of each adapter give None"
          rejects: "an adapter that names no test in one of the six runners, or names tests its own count does not confirm"
        - id: a-count-that-disagrees-with-the-names-narrows-nothing
          file: loom/tests/adapters_jvm_php_dotnet_contracts.rs
          scenario: "Same six fixtures with the count the adapter's parse reads raised by one in the text (dotnet `Failed:     7` to 8, gradle `3 failed` to 4, maven `Failures: 1, Errors: 1` to `Errors: 2`, sbt `Failed 2` to 3, phpunit `Failures: 1` to 2, pest `2 failed` to 3): failed_tests returns None for each. Precondition: the unedited fixture names its tests (contract 1), so None comes from the count rule alone"
          rejects: "a parser that returns the names it found when fewer than the run failed, which would let a narrowed rerun pass over a test that still fails"
        - id: a-narrowed-argv-keeps-the-criterions-arguments-and-refuses-a-second-selection
          file: loom/tests/adapters_jvm_php_dotnet_contracts.rs
          scenario: "For each adapter, the names of contract 1 (gradle: the one name `sample.AlphaTest > fails()`; its other names, two names at once and a display name with spaces are refused by its rule) and a criterion argv with an extra flag (dotnet `dotnet test -v q`, gradle `./gradlew :test --info`, maven `mvn test -pl core`, sbt `sbt -Dx=y test`, phpunit `vendor/bin/phpunit --colors=always`, pest `vendor/bin/pest --compact`; names must pass each rule's name-form check) give an argv that still holds the extra flag, the runner word and the selector built from exactly those names; the same argv with a selection of its own gives None for phpunit and pest (`--filter x`), gradle (`--tests X`), maven (`-Dtest=Foo`) and sbt (`testOnly example.FailSpec`). dotnet-test alone can intersect: `dotnet test --filter Category=Unit` with the name `A.B.C` gives the word `(Category=Unit)&(DisplayName=A.B.C)` after `--filter`, `--filter=Category=Unit` the same in one word, and two `--filter` give None. Preconditions: failed non-empty, argv recognised by the adapter, names pass the identifier rules (gradle and maven refuse names outside them). For gradle also: `sample.AlphaTest > fails()` with `sample.AlphaTest > boom()` on the same argv gives None"
          rejects: "a narrowing that drops the criterion's flags, widens or replaces a selection the criterion already carries, or builds an unanchored pattern"
        - id: jvm-php-dotnet-early-stops-are-never-narrowed
          file: loom/tests/adapters_jvm_php_dotnet_contracts.rs
          scenario: "failed_only_argv through the registry, each with one name its rule accepts. Some for `gradle :test`, `gradle test --continue`, `mvn test`, `sbt a/test`, `vendor/bin/phpunit tests`, `vendor/bin/pest tests`, `dotnet test`. None for `gradle test`, `mvn test -Dsurefire.skipAfterFailureCount=1`, `sbt a/test b/test`, `vendor/bin/phpunit --stop-on-failure tests`, `vendor/bin/pest --stop-on-defect tests`, `vendor/bin/pest --retry tests`, `dotnet test -- xUnit.StopOnFail=true`. Then maven's names_every_failure for `mvn test`, failed/one-fail.methods and its two names: true; with the lines `[INFO] core .... FAILURE [  1.2 s]` and `[INFO] billing .... SKIPPED` added before `[INFO] BUILD FAILURE`: false; for failed/one-fail.methods-quiet: false. Preconditions: argv recognised, names pass the identifier rules, the text edit changed the text"
          rejects: "a rerun by name of a build that stopped at its first failing module, project, command or test: the modules after it never ran and the criterion passes without them"

    - id: adapters-native-mobile
      name: "Failed-test names for ctest, dart-test, flutter-test, swift-test and mix-test"
      summary: "Five test-runner adapters learn to name the failed tests of a run and to narrow a check command to them. ctest, dart-test and flutter-test are written against captured runs; swift-test and mix-test are written against their documented formats and stay marked unproven until a real run is recorded."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decision D2.5 of doc/plans/briefs/verification-core/common.md. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: adapters-native-mobile").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. Five test-runner adapters gain the two methods of rule G4: ctest, dart-test, flutter-test, swift-test, mix-test. For adapter <a> with file stem <stem> (bun-test is bun_test): a new submodule loom/src/testrun/adapters/<stem>/failed.rs holds the parser (it names the failed tests of a run from its console output) and the narrowing rule (it narrows the criterion's own argv to those tests and keeps every other argument); its tests go in loom/src/testrun/adapters/<stem>/failed_tests.rs; the adapter file gains the mod line and the bodies of TestRunnerAdapter::failed_tests and TestRunnerAdapter::failed_only_argv that call the submodule. failed_tests returns None for output that shows none of its runner's failure lines, for a build or load failure, and when its distinct names do not number the failures the adapter's own parse counts in the same output. failed_only_argv returns None for an argv the adapter does not recognise, for a name it cannot select unambiguously, for an argv that already carries a selection it cannot merge with and for a command that may end its run before every test ran and that plan 1's stops_early does not refuse (ctest --stop-on-failure, --stop-time and --preset, mix test --max-failures): the names then account for every failure shown while other tests never ran, and a rerun by name would pass the criterion without them. ExUnit can take max_failures from its configuration, so the mix-test adapter also overrides TestRunnerAdapter::names_every_failure (plan 1's method): false when the output says the suite was aborted; a name holding the runner's pattern characters selects only itself. No file is shared between adapters: loom/src/testrun/failed.rs, failed_tests.rs, mod.rs, tests.rs and rerun_argv.rs are not edited.

        PUBLIC SURFACE (the contract session writes against these; loom::testrun is public):
        - loom::testrun::registry::by_name(name: &str) -> Option<&'static dyn TestRunnerAdapter>, with the adapter names ctest, dart-test, flutter-test, swift-test, mix-test.
        - loom::testrun::RunOutput { stdout: &str, stderr: &str, exit_code: Option<i32> }.
        - TestRunnerAdapter::failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>>.
        - TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> (the trait method plan 1 adds; default None).
        - loom::testrun::rerun::{sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>, narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>} (plan 1).
        - Recorded runs: loom/src/testrun/fixtures/<adapter>/failed/<scenario>.stdout, .stderr and .meta (its exit: line), read at run time from CARGO_MANIFEST_DIR; the expected names of each scenario are in the adapter's brief.
        - The contract file loom/tests/native_mobile_failed_contracts.rs is an integration target of its own and needs no module declaration. It holds only contract tests; each test function is named after its contract id with every hyphen replaced by an underscore.
        CONTRACT SESSION: before writing the tests, copy the recorded runs byte for byte from doc/plans/briefs/verification-core/fixtures/<adapter>/failed/ to the same directory names under loom/src/testrun/fixtures/<adapter>/ for each adapter of this stage (cp -R, then diff -r). They are harness files and are frozen with the contracts: the recorded runs are evidence and no worker edits them. Copy nothing else: PROVENANCE.md belongs to the workers.

        WORKERS (one per adapter):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | ctest | failed_tests and failed_only_argv for ctest; about 25 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/ctest.rs, loom/src/testrun/adapters/ctest/failed.rs, loom/src/testrun/adapters/ctest/failed_tests.rs, loom/src/testrun/fixtures/ctest/PROVENANCE.md, loom/src/testrun/fixtures/ctest/build-error.stderr, loom/src/testrun/fixtures/ctest/no-match.stdout, loom/src/testrun/fixtures/ctest/one-fail.stdout, loom/src/testrun/fixtures/ctest/one-pass.stdout, loom/src/testrun/fixtures/ctest/suite.stdout | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-native-mobile/ctest.md |
        | dart-test | failed_tests and failed_only_argv for dart-test; about 25 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/dart_test.rs, loom/src/testrun/adapters/dart_test/failed.rs, loom/src/testrun/adapters/dart_test/failed_tests.rs, loom/src/testrun/fixtures/dart-test/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-native-mobile/dart-test.md |
        | flutter-test | failed_tests and failed_only_argv for flutter-test; about 25 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/flutter_test.rs, loom/src/testrun/adapters/flutter_test/failed.rs, loom/src/testrun/adapters/flutter_test/failed_tests.rs, loom/src/testrun/fixtures/flutter-test/PROVENANCE.md, loom/src/testrun/fixtures/flutter-test/build-error.stdout, loom/src/testrun/fixtures/flutter-test/no-match.stdout, loom/src/testrun/fixtures/flutter-test/no-match.nocolor.stdout, loom/src/testrun/fixtures/flutter-test/one-fail.stdout, loom/src/testrun/fixtures/flutter-test/one-fail.nocolor.stdout, loom/src/testrun/fixtures/flutter-test/one-pass.stdout, loom/src/testrun/fixtures/flutter-test/one-pass.nocolor.stdout, loom/src/testrun/fixtures/flutter-test/suite.stdout, loom/src/testrun/fixtures/flutter-test/suite.nocolor.stdout | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-native-mobile/flutter-test.md |
        | swift-test | failed_tests and failed_only_argv for swift-test, unproven; about 25 min | codex sol (why: operator's lane choice) | loom/src/testrun/adapters/swift_test.rs, loom/src/testrun/adapters/swift_test/failed.rs, loom/src/testrun/adapters/swift_test/failed_tests.rs, loom/src/testrun/fixtures/swift-test/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-native-mobile/swift-test.md |
        | mix-test | failed_tests and failed_only_argv for mix-test, unproven; about 25 min | agy neon (why: operator's lane choice) | loom/src/testrun/adapters/mix_test.rs, loom/src/testrun/adapters/mix_test/failed.rs, loom/src/testrun/adapters/mix_test/failed_tests.rs, loom/src/testrun/fixtures/mix-test/PROVENANCE.md | failed_only_argv on the adapter trait (plan 1); common.md D2.5 | doc/plans/briefs/verification-core/adapters-native-mobile/mix-test.md |
        | fixture-paths | the capture directory's path replaced in the recorded runs of four adapters this plan does not otherwise touch, their existing tests run on the result; about 10 min | codex sol (why: operator's lane choice) | loom/src/testrun/fixtures/cargo-test/build-error.stderr, loom/src/testrun/fixtures/go-test/build-error.meta, loom/src/testrun/fixtures/go-test/no-match.meta, loom/src/testrun/fixtures/go-test/one-fail.meta, loom/src/testrun/fixtures/go-test/one-pass.meta, loom/src/testrun/fixtures/go-test/suite.meta, loom/src/testrun/fixtures/pytest/no-match.nocolor.stderr, loom/src/testrun/fixtures/pytest/no-match.stderr, loom/src/testrun/fixtures/vitest/no-match.nocolor.stdout, loom/src/testrun/fixtures/vitest/no-match.stdout, loom/src/testrun/fixtures/vitest/one-fail.nocolor.stdout, loom/src/testrun/fixtures/vitest/one-fail.stdout, loom/src/testrun/fixtures/vitest/one-pass.nocolor.stdout, loom/src/testrun/fixtures/vitest/one-pass.stdout, loom/src/testrun/fixtures/vitest/suite.nocolor.stdout, loom/src/testrun/fixtures/vitest/suite.stdout | none | doc/plans/briefs/verification-core/adapters-native-mobile/fixture-paths.md |
        Start all 6 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: ctest, swift-test and fixture-paths as codex units (gpt-6.2-sol); dart-test, flutter-test and mix-test as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Territories are disjoint; workers never spawn subagents. Name the frozen contract file and the frozen recorded runs read-only in every unit's prompt file or brief. Each worker writes its submodule and tests, edits its adapter file, extends or creates its PROVENANCE.md (and TESTS.md where its row lists it), and runs only its own module's tests. Where a brief tells its worker to copy the recorded runs, the contract session has already copied and frozen them: the worker compares them with diff -r against the plan's copy, reports a difference and writes nothing under failed/ or project/. When the last worker returns, check git status --short for edits outside the files, then cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        EXISTING FIXTURES: the recorded runs at the top of fixtures/ctest, fixtures/flutter-test and, for worker fixture-paths, of fixtures/cargo-test, fixtures/go-test, fixtures/pytest and fixtures/vitest hold the working directory of the session that captured them (a temporary path with a numeric user id and a session id). The worker of each of those adapters, and fixture-paths for the four adapters no worker of this plan otherwise touches, replaces that path prefix with /home/user/project in the files its row lists and changes nothing else; the adapter's existing tests still pass. These files are no harness and no assertion changes, so no test-integrity event is expected from them.

        INTEGRITY: no expected event. The adapter files whose names end in _test.rs are read by the test-integrity scan as test files; this stage adds lines to them and removes no assertion. Paste this paragraph into every reviewer prompt.

        REVIEW: the first-round reviewer judges each parser against the recorded runs of its own runner and never against another runner's, and each narrowing rule against the flag documentation its brief cites.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn failed_only_argv' loom/src/testrun/mod.rs"
          description: "plan 1's adapter trait carries failed_only_argv"
      after_stage:
        - command: "rg -qF \"fn failed_only_argv\" loom/src/testrun/adapters/ctest.rs"
          description: "the first adapter of the stage narrows its own command"
        - command: "test -f loom/src/testrun/adapters/ctest/failed.rs"
          description: "its failed-test module exists"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::ctest"
          timeout_secs: 1200
          stdout_contains: ["a_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::dart_test"
          timeout_secs: 1200
          stdout_contains: ["a_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::flutter_test"
          timeout_secs: 1200
          stdout_contains: ["a_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::swift_test"
          timeout_secs: 1200
          stdout_contains: ["a_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::mix_test"
          timeout_secs: 1200
          stdout_contains: ["a_failing_fixture_names_its_failed_tests ... ok", "a_count_mismatch_names_none ... ok", "narrowing_keeps_the_other_arguments ... ok", "a_command_that_may_stop_early_is_not_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test native_mobile_failed_contracts"
          timeout_secs: 1200
          stdout_contains: ["failed_tests_of_five_native_runners_rerun_by_name ... ok", "a_name_with_pattern_characters_selects_only_itself_in_native_runners ... ok", "an_output_that_names_fewer_tests_than_failed_narrows_nothing ... ok", "native_early_stop_commands_are_never_narrowed ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "test $(rg -lF \"fn failed_tests\" loom/src/testrun/adapters/ctest.rs loom/src/testrun/adapters/dart_test.rs loom/src/testrun/adapters/flutter_test.rs loom/src/testrun/adapters/swift_test.rs loom/src/testrun/adapters/mix_test.rs | wc -l) -eq 5"
        - "test $(rg -lF \"fn failed_only_argv\" loom/src/testrun/adapters/ctest.rs loom/src/testrun/adapters/dart_test.rs loom/src/testrun/adapters/flutter_test.rs loom/src/testrun/adapters/swift_test.rs loom/src/testrun/adapters/mix_test.rs | wc -l) -eq 5"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/swift_test/failed.rs"
        - "rg -qF \"Unproven: written from the documented format\" loom/src/testrun/adapters/mix_test/failed.rs"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::cargo_test"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::go_test"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::pytest"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::vitest"
          timeout_secs: 1800
        - "test $(cat loom/src/testrun/fixtures/flutter-test/*.stdout | tr -cd '\\r' | wc -c) -eq 47"
        - "! rg -qF '/runner-projects/' loom/src/testrun/fixtures/ctest loom/src/testrun/fixtures/flutter-test loom/src/testrun/fixtures/cargo-test loom/src/testrun/fixtures/go-test loom/src/testrun/fixtures/pytest loom/src/testrun/fixtures/vitest"
      files:
        - "loom/src/testrun/adapters/ctest.rs"
        - "loom/src/testrun/adapters/ctest/failed.rs"
        - "loom/src/testrun/adapters/ctest/failed_tests.rs"
        - "loom/src/testrun/fixtures/ctest/PROVENANCE.md"
        - "loom/src/testrun/fixtures/ctest/failed/**"
        - "loom/src/testrun/adapters/dart_test.rs"
        - "loom/src/testrun/adapters/dart_test/failed.rs"
        - "loom/src/testrun/adapters/dart_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/dart-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/dart-test/failed/**"
        - "loom/src/testrun/adapters/flutter_test.rs"
        - "loom/src/testrun/adapters/flutter_test/failed.rs"
        - "loom/src/testrun/adapters/flutter_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/flutter-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/flutter-test/failed/**"
        - "loom/src/testrun/adapters/swift_test.rs"
        - "loom/src/testrun/adapters/swift_test/failed.rs"
        - "loom/src/testrun/adapters/swift_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/swift-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/swift-test/failed/**"
        - "loom/src/testrun/adapters/mix_test.rs"
        - "loom/src/testrun/adapters/mix_test/failed.rs"
        - "loom/src/testrun/adapters/mix_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/mix-test/PROVENANCE.md"
        - "loom/src/testrun/fixtures/mix-test/failed/**"
        - "loom/tests/native_mobile_failed_contracts.rs"
        - "loom/src/testrun/fixtures/ctest/build-error.stderr"
        - "loom/src/testrun/fixtures/ctest/no-match.stdout"
        - "loom/src/testrun/fixtures/ctest/one-fail.stdout"
        - "loom/src/testrun/fixtures/ctest/one-pass.stdout"
        - "loom/src/testrun/fixtures/ctest/suite.stdout"
        - "loom/src/testrun/fixtures/flutter-test/build-error.stdout"
        - "loom/src/testrun/fixtures/flutter-test/no-match.stdout"
        - "loom/src/testrun/fixtures/flutter-test/no-match.nocolor.stdout"
        - "loom/src/testrun/fixtures/flutter-test/one-fail.stdout"
        - "loom/src/testrun/fixtures/flutter-test/one-fail.nocolor.stdout"
        - "loom/src/testrun/fixtures/flutter-test/one-pass.stdout"
        - "loom/src/testrun/fixtures/flutter-test/one-pass.nocolor.stdout"
        - "loom/src/testrun/fixtures/flutter-test/suite.stdout"
        - "loom/src/testrun/fixtures/flutter-test/suite.nocolor.stdout"
        - "loom/src/testrun/fixtures/cargo-test/build-error.stderr"
        - "loom/src/testrun/fixtures/go-test/build-error.meta"
        - "loom/src/testrun/fixtures/go-test/no-match.meta"
        - "loom/src/testrun/fixtures/go-test/one-fail.meta"
        - "loom/src/testrun/fixtures/go-test/one-pass.meta"
        - "loom/src/testrun/fixtures/go-test/suite.meta"
        - "loom/src/testrun/fixtures/pytest/no-match.nocolor.stderr"
        - "loom/src/testrun/fixtures/pytest/no-match.stderr"
        - "loom/src/testrun/fixtures/vitest/no-match.nocolor.stdout"
        - "loom/src/testrun/fixtures/vitest/no-match.stdout"
        - "loom/src/testrun/fixtures/vitest/one-fail.nocolor.stdout"
        - "loom/src/testrun/fixtures/vitest/one-fail.stdout"
        - "loom/src/testrun/fixtures/vitest/one-pass.nocolor.stdout"
        - "loom/src/testrun/fixtures/vitest/one-pass.stdout"
        - "loom/src/testrun/fixtures/vitest/suite.nocolor.stdout"
        - "loom/src/testrun/fixtures/vitest/suite.stdout"
      harness:
        - "loom/src/testrun/fixtures/ctest/failed/**"
        - "loom/src/testrun/fixtures/dart-test/failed/**"
        - "loom/src/testrun/fixtures/flutter-test/failed/**"
        - "loom/src/testrun/fixtures/swift-test/failed/**"
        - "loom/src/testrun/fixtures/mix-test/failed/**"
      artifacts:
        - "loom/src/testrun/adapters/ctest/failed.rs"
        - "loom/src/testrun/adapters/dart_test/failed.rs"
        - "loom/src/testrun/adapters/flutter_test/failed.rs"
        - "loom/src/testrun/adapters/swift_test/failed.rs"
        - "loom/src/testrun/adapters/mix_test/failed.rs"
      wiring:
        - source: "loom/src/testrun/adapters/ctest.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the ctest adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/dart_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the dart-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/flutter_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the flutter-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/swift_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the swift-test adapter's trait method calls its narrowing rule"
        - source: "loom/src/testrun/adapters/mix_test.rs"
          pattern: "failed::failed_only_argv("
          literal: true
          description: "the mix-test adapter's trait method calls its narrowing rule"
      contracts:
        - id: failed-tests-of-five-native-runners-rerun-by-name
          file: loom/tests/native_mobile_failed_contracts.rs
          scenario: "For ctest (failed/forms-plain, 9 names), dart-test and flutter-test (failed/forms-compact, 5), swift-test (failed/two-failures, 3), mix-test (failed/two-failures, 4): `registry::by_name`, `failed_tests` on the recorded output returns the expected count; then in a TempDir (preconditions of `sole_runner_invocation`: no shell metacharacter, one simple command, no package.json script, a recognising adapter) the commands `ctest --test-dir build`, `dart test test/forms_test.dart`, `flutter test test/forms_test.dart`, `swift test --parallel`, `mix test --trace` go through `narrowed_command`; the result keeps `--test-dir build`, the test file, `--parallel`, `--trace` and holds `-R`, `--name`, `--name`, `--filter`, `test/alpha_test.exs:10`"
          rejects: "an adapter left on the default `None` (G4 reruns whole), a narrowing that drops the criterion's own arguments"
        - id: a-name-with-pattern-characters-selects-only-itself-in-native-runners
          file: loom/tests/native_mobile_failed_contracts.rs
          scenario: "`failed_only_argv` through the registry: ctest names `x+y`, `a|b`, `q[2]` give the last word `^(x\\+y|a\\|b|q\\[2\\])$` after `-R`; dart-test and flutter-test names `pipe a|b fails`, `curly {x} {1,2} fails` give an escaped anchored `--name` word; swift `M.C.a|b` gives `^(M\\.C/a\\|b)$`. Preconditions: non-empty failed list, no newline, no `--`"
          rejects: "a name pasted into the pattern unescaped (ctest `x+y` then selects `xxy`), a substring filter that selects siblings"
        - id: an-output-that-names-fewer-tests-than-failed-narrows-nothing
          file: loom/tests/native_mobile_failed_contracts.rs
          scenario: "`failed_tests` is `None` for: ctest forms-plain with one `N - name (reason)` line deleted; dart-test forms-compact with one rerun line deleted; mix-test two-failures with `4 failures` changed to `5 failures`; swift-test multi-assertion; swift-test xctest-and-swift-testing; dart-test setup-fails. Each text edit is asserted to have changed the text"
          rejects: "a parser that names fewer tests than failed, which would let a narrowed rerun pass over a test that still fails"
        - id: native-early-stop-commands-are-never-narrowed
          file: loom/tests/native_mobile_failed_contracts.rs
          scenario: "In a TempDir, through sole_runner_invocation and narrowed_command, each with one name its rule accepts. Some for `ctest --test-dir build`, `mix test`, `dart test`, `flutter test`. None for `ctest --test-dir build --stop-on-failure`, `ctest --preset ci`, `mix test --max-failures 1`, `mix test --max-failures=1`, `dart test --fail-fast`, `flutter test --fail-fast`. Then mix-test's names_every_failure for `mix test`, failed/two-failures and its four names: true; with `--max-failures reached, aborting test suite` added before the `Finished in` line: false. Preconditions: one simple command without shell metacharacters, recognised by the adapter; the text edit changed the text"
          rejects: "a rerun by name of a run that ended at its first failure: the tests after it never ran, the count of failures agrees with the names, and the criterion passes without them"

    - id: review-coverage
      name: "A review round over the files that are due counts for the gate"
      summary: "The review gate tracks coverage per file: a fix to one file needs a review round over that file, and one unscoped round per stage stays required. The park rule counts the rounds that reviewed one file, so scoped rounds can no longer evade it."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decision D2.1 of doc/plans/briefs/verification-core/common.md. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: review-coverage").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. The review gate reads coverage per file. A round reviewed a file when it was unscoped or listed the file in its scope; a changed file is covered at its current content hash when the last well-formed round that reviewed it recorded that hash (an earlier round never covers what a later one replaced); a file is due when it is changed and not covered, or when the last round that reviewed it recorded a change the stage no longer makes (one unscoped round clears that); unprotected prose and an intact frozen file are never due. The gate (verify/review/gate.rs, check) passes when no file is due, one well-formed unscoped round exists on the stage and no finding is open. ReviewRound::counts_for_gate and the whole-change rule (covers_review, round_covers, stale_review, no_gate_round) are deleted; ReviewRound::is_full() names a well-formed unscoped round where a caller means that. The park rule keeps its cap of 4 and counts, per file, the rounds since the last release that reviewed it (every unscoped round, and each scoped round that lists the file); ReviewChurn.counted is the largest such number and ReviewChurn.file names the file. loom stage review status prints the files due and the round that covers each other file. The harvest, the start snapshot and the round record are unchanged.

        PUBLIC SURFACE (the contract session writes against these):
        // crate::verify::review::coverage (new, pub mod)
        pub struct Exempt { pub frozen: BTreeMap<String, String>, pub moves: BTreeMap<String, Result<MovedBase, String>> } // Debug Clone Default PartialEq Eq
        pub struct MovedBase { pub between: BTreeSet<String>, pub held: BTreeMap<String, Option<String>> }
        impl Exempt { pub fn for_stage(stage: &Stage, work_dir: &Path, rounds: &[ReviewRound], current: &ChangeFingerprint) -> Exempt; }
        pub enum DueReason { Unreviewed, TargetChanged, NoLongerChanged }
        pub enum Coverage { Covered { round: u32 }, Prose, Frozen, Due(DueReason) }
        pub struct FileCoverage { pub path: String, pub coverage: Coverage }
        pub fn file_coverage(rounds: &[ReviewRound], current: &ChangeFingerprint, exempt: &Exempt) -> Vec<FileCoverage>;
        pub fn due_files(rounds: &[ReviewRound], current: &ChangeFingerprint, exempt: &Exempt) -> Vec<String>;
        pub fn consistent(round: &ReviewRound) -> bool;
        pub fn latest_full(rounds: &[ReviewRound]) -> Option<&ReviewRound>;
        // crate::verify::review::store
        impl ReviewRound { pub fn is_full(&self) -> bool; }
        pub fn write_round(work_dir: &Path, stage_id: &str, round: &ReviewRound) -> Result<()>;   // unchanged
        pub fn next_round(work_dir: &Path, stage_id: &str) -> Result<u32>;                        // unchanged
        pub fn load_rounds(work_dir: &Path, stage_id: &str) -> Result<Vec<ReviewRound>>;          // unchanged
        // ReviewRound literal: version (RECORD_VERSION), round, agent_id, harvested_at, fingerprint, base, behaviour, files, scope, malformed, findings, resolved, unresolved, suggestion_memory_ids
        // RecordedFinding { id, finding: models::review::Finding { severity, file, line, claim, scenario, rule } }, finding_id(round, k), Rulings::default(), Carried::default()
        // crate::verify::review::churn
        pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32>, pub file: Option<String> }
        pub fn review_churn(rounds: &[ReviewRound], rulings: &Rulings, carried: &Carried, released_at: Option<DateTime<Utc>>) -> ReviewChurn; // unchanged signature
        // crate::verify::review::gate::check(stage: &Stage, work_dir: &Path, current: &ChangeFingerprint) -> Result<()>; unchanged
        // fixtures (cfg(test), pub(crate)): verify::contracts::test_support::{contract_worktree, pinned, CONTRACT_FILE};
        //   git::target_guard::test_support::{commit_file, git}; fs::stage_store::save_stage;
        //   verify::review::fingerprint::{compute, compute_local, fingerprint_from}
        CONTRACT SESSION: one file, one writer, helpers inside the file; neither the string counts_for_gate nor the text "scoped round(s) do not count" occurs in it, comments included, because the acceptance searches loom/src for both and no worker may edit the frozen file; the contract file loom/src/verify/review/coverage_contract_tests.rs is declared by the derived scaffold as #[cfg(test)] mod coverage_contract_tests; in loom/src/verify/review/mod.rs (worker rc1 keeps the line). Each test function is named after its contract id with every hyphen replaced by an underscore. Preconditions shared by the gate contracts: `contract_worktree(tmp/repo, "s1")` (base commits `Cargo.toml`, `src/lib.rs` empty, `README.md`; untracked `tests/x_contract.rs`; writes `.loom/work/orchestrator.lock` so `fingerprint::compute` proves no daemon and computes locally); work dir `tmp/work`; `Stage { id: "s1", plan_version: 2, stage_type: Standard }` (`gate::check` itself makes no `covers` test; `check_at_completion` does); every round built from one `ChangeFingerprint` so it is `consistent`; every round on the fixture's base, so `Exempt::for_stage` makes no git call; rounds written with `next_round` and `write_round`, read back with `load_rounds`.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | rc1-coverage | the per-file rule: coverage.rs, Exempt::for_stage, base-move evidence, is_full replacing counts_for_gate; about 30 min | codex sol (why: operator's lane choice; the rule decides what unreviewed code can merge, across scoped rounds, moved bases and frozen files) | loom/src/verify/review/coverage.rs, loom/src/verify/review/coverage_tests.rs, loom/src/verify/review/base_move.rs, loom/src/verify/review/mod.rs, loom/src/verify/review/store_scope.rs, loom/src/verify/review/store.rs, loom/src/verify/review/store_tests.rs, loom/src/verify/review/fingerprint.rs, loom/src/verify/review/fingerprint_tests.rs | pinned coverage API, is_full | doc/plans/briefs/verification-core/review-coverage/rc1-coverage.md |
        | rc2-gate | the gate over coverage, its refusal texts, gate tests; about 25 min | codex sol (why: operator's lane choice) | loom/src/verify/review/gate.rs, loom/src/verify/review/gate_tests.rs, loom/src/verify/review/gate_base_move_tests.rs, loom/src/verify/review/gate_freshness_tests.rs, loom/src/daemon/server/observer.rs | coverage API (rc1) | doc/plans/briefs/verification-core/review-coverage/rc2-gate.md |
        | rc3-churn | the per-file park count, its texts, the monitor copy, the frozen retry-bounds edit; about 20 min | agy neon (why: operator's lane choice) | loom/src/verify/review/churn.rs, loom/src/verify/review/churn_tests.rs, loom/src/orchestrator/monitor/review_churn_watch.rs, loom/src/orchestrator/monitor/events.rs, loom/src/orchestrator/monitor/no_progress_scan_tests.rs, loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs, loom/tests/retry_bounds_contracts.rs | ReviewChurn shape | doc/plans/briefs/verification-core/review-coverage/rc3-churn.md |
        | rc4-status | the coverage block of loom stage review status, the reviewer model; about 20 min | agy neon (why: operator's lane choice) | loom/src/commands/stage/review_status.rs, loom/src/commands/stage/review_status_tests.rs, loom/src/commands/hook/reviewer_model.rs | coverage API (rc1), budget texts (rc3) | doc/plans/briefs/verification-core/review-coverage/rc4-status.md |
        Briefs are in doc/plans/briefs/verification-core/review-coverage/. Start all 4 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: rc1-coverage and rc2-gate as codex units (gpt-6.2-sol); rc3-churn and rc4-status as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract file read-only in every unit's prompt file or brief. rc3 needs nothing from the others; rc2 and rc4 write against the pinned API and compile once rc1 returns; rc1 deletes counts_for_gate as its last step and the others remove their calls in their first, so the library compiles when all four have returned. Territories are disjoint; workers never spawn subagents. When the last worker returns, check git status --short for edits outside the files, run cargo check --manifest-path loom/Cargo.toml --lib --profile test, then loom check review-coverage --static before the review: it runs the reachable checks.

        INVARIANTS: a changed file merges only at the content the last well-formed round that reviewed it (unscoped, or listing it in scope) recorded, on the current merge base or on one the target branch did not change it from; prose, and an intact frozen file while the latest full round is on the current base, are the only exemptions; a reviewed path the stage no longer changes, on any base, is due until the new base holds the reviewed content or a later unscoped round saw the change without it; the gate never passes without one well-formed unscoped round or with a finding open; a round with an empty base or whose files do not hash to its fingerprint covers nothing; rounds over one file reach the park cap as four unscoped rounds do.

        INTEGRITY: expected events, each because the rule a test pinned is replaced by D2.1. TI-edit on loom/tests/retry_bounds_contracts.rs (scoped_review_rounds_do_not_count becomes scoped_review_rounds_count_for_their_files, its counts change), loom/src/verify/review/gate_tests.rs (covers_review, round_covers and stale_review assertions become due_files assertions; missing_behaviour_needs_an_exact_fingerprint_match deleted, the behaviour map is no longer read), gate_freshness_tests.rs, gate_base_move_tests.rs (two assertions name the new texts), churn_tests.rs (counts and texts of the per-file rule), store_tests.rs (counts_for_gate becomes is_full), fingerprint_tests.rs (the test of the deleted changed_since goes, one assertion compares the maps directly), loom/src/commands/stage/review_status_tests.rs (the freshness block is replaced), loom/src/orchestrator/monitor/no_progress_scan_tests.rs and loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs (scoped rounds now count for their files). TI-decl-rust may fall by the deleted tests only if the added coverage tests and contracts do not outnumber them. Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF \"pub fn counts_for_gate\" loom/src/verify/review/store_scope.rs"
          description: "the predicate this stage deletes is where the briefs place it"
        - command: "rg -qF \"pub fn write_round(work_dir: &Path, stage_id: &str, round: &ReviewRound)\" loom/src/verify/review/store.rs"
          description: "the round store keeps the signature the frozen tests of plan 1 call"
        - command: "rg -qF \"pub(crate) fn only_intact_frozen(\" loom/src/verify/review/frozen_cover.rs"
          description: "the frozen-file exemption is where the briefs place it"
        - command: "rg -qF \"MAX_COUNTED_REVIEW_ROUNDS: u32 = 4\" loom/src/verify/review/churn.rs"
          description: "the park cap is 4"
      after_stage:
        - command: "rg -qF \"pub fn due_files(\" loom/src/verify/review/coverage.rs"
          description: "the per-file coverage function exists"
        - command: "rg -qF \"pub fn is_full(\" loom/src/verify/review/store_scope.rs"
          description: "a well-formed unscoped round has its own name"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::review::"
          timeout_secs: 1800
          stdout_contains: ["a_scoped_round_covers_the_file_it_reviewed ... ok", "nothing_is_due_without_an_edit ... ok", "a_scoped_round_alone_never_passes_the_gate ... ok", "a_scoped_round_covers_only_its_scope ... ok", "an_edit_after_a_scoped_round_is_due_again ... ok", "four_rounds_over_one_file_park_scoped_or_not ... ok", "one_scoped_round_per_unit_raises_no_file_above_one ... ok", "a_moved_base_keeps_coverage_only_where_proven ... ok", "a_file_deleted_or_renamed_after_its_round_is_due_once_and_then_covered ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::review_status::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_model::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::completion_blockers::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::loop_recovery::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::server::observer::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts --test review_cap_agreement_contracts --test review_severity_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "! rg -q counts_for_gate loom/src"
        - "! rg -qF \"scoped round(s) do not count\" loom/src"
      files:
        - "loom/src/verify/review/coverage.rs"
        - "loom/src/verify/review/coverage_tests.rs"
        - "loom/src/verify/review/coverage_contract_tests.rs"
        - "loom/src/verify/review/base_move.rs"
        - "loom/src/verify/review/mod.rs"
        - "loom/src/verify/review/store_scope.rs"
        - "loom/src/verify/review/store.rs"
        - "loom/src/verify/review/store_tests.rs"
        - "loom/src/verify/review/fingerprint.rs"
        - "loom/src/verify/review/fingerprint_tests.rs"
        - "loom/src/verify/review/gate.rs"
        - "loom/src/verify/review/gate_tests.rs"
        - "loom/src/verify/review/gate_base_move_tests.rs"
        - "loom/src/verify/review/gate_freshness_tests.rs"
        - "loom/src/verify/review/churn.rs"
        - "loom/src/verify/review/churn_tests.rs"
        - "loom/src/daemon/server/observer.rs"
        - "loom/src/orchestrator/monitor/review_churn_watch.rs"
        - "loom/src/orchestrator/monitor/events.rs"
        - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
        - "loom/src/commands/stage/review_status.rs"
        - "loom/src/commands/stage/review_status_tests.rs"
        - "loom/src/commands/hook/reviewer_model.rs"
        - "loom/tests/retry_bounds_contracts.rs"
      artifacts:
        - "loom/src/verify/review/coverage.rs"
      reachable:
        - symbol: due_files
          from: check_completion_gates
          description: "the daemon's completion gate reads per-file coverage"
        - symbol: file_coverage
          from: review_status
          description: "loom stage review status prints coverage per file"
      contracts:
        - id: a-scoped-round-covers-the-file-it-reviewed
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "write src/lib.rs v1, compute, unscoped round 1; write v2, compute: due_files == [src/lib.rs]; scoped round 2 (scope [src/lib.rs]) at that fingerprint: due_files empty, gate::check Ok"
          rejects: "a gate that still requires the latest unscoped round's fingerprint to equal the current one, or a due_files that reads only unscoped rounds"
        - id: nothing-is-due-without-an-edit
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "v1 and one unscoped round; compute again with no edit: due_files empty, gate::check Ok"
          rejects: "a due_files that returns every changed path whatever the rounds hold"
        - id: a-scoped-round-alone-never-passes-the-gate
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "v1; one scoped round whose scope is every path of the fingerprint: due_files empty; gate::check Err containing \"no well-formed review round is recorded\" and not \"do not count\""
          rejects: "a gate that passes once no file is due without one well-formed unscoped round"
        - id: a-scoped-round-covers-only-its-scope
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "unscoped round at v1; write src/lib.rs v2 and new src/b.rs; scoped round (scope [src/lib.rs]) whose files record src/b.rs's hash: due_files == [src/b.rs]; gate error names src/b.rs"
          rejects: "coverage that accepts any digest in round.files whatever the scope"
        - id: an-edit-after-a-scoped-round-is-due-again
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "after contract 1's rounds write v3: due_files == [src/lib.rs], gate error names it; write v2 back: due_files empty; write v1 back, the version round 1 recorded and round 2 replaced: due_files == [src/lib.rs]"
          rejects: "coverage keyed by path (once reviewed, always covered) or by the latest round per path without its digest, or coverage by any earlier round, which passes a version whose finding a later round closed"
        - id: four-rounds-over-one-file-park-scoped-or-not
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "pure review_churn, rounds with base \"\" and empty files: (a) four unscoped, round 1 with an open major on src/a.rs: counted 4, rounds [1,2,3,4], file None, exhausted; (b) round 1 unscoped with the finding, rounds 2-4 scoped [src/a.rs]: counted 4, file Some(src/a.rs), exhausted; (c) the first three of (b): not exhausted"
          rejects: "today's count of unscoped rounds only ((b) gives 1), or a count where an unscoped round counts only for paths in its files ((a) gives 0)"
        - id: one-scoped-round-per-unit-raises-no-file-above-one
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "rounds 1-6 each scoped to u1.rs..u6.rs, round 1 with an open finding on u1.rs: counted 1, not exhausted; add round 7 unscoped and rounds 8, 9 scoped [u3.rs]: counted 4, file Some(u3.rs), rounds [3,7,8,9], exhausted"
          rejects: "a stage-wide count of every well-formed round (parks after the units), or a per-file count that drops unscoped rounds"
        - id: a-moved-base-keeps-coverage-only-where-proven
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "project tmp/repo, contract_worktree, work dir repo/.loom/work, stage saved with save_stage (worktree Some(\"s1\"), Executing, v2, Standard: Exempt::for_stage resolves git through stage_worktree_and_target); commit_file on the stage src/stage.rs and src/shared.rs; current0 = compute_local(&pinned(&worktree), \"main\"); unscoped round 1; commit_file on main src/shared.rs (other text) and src/other.rs; git(worktree, merge -q --no-edit -X ours main); current1 base differs: file_coverage gives src/stage.rs Covered{round:1}, src/shared.rs Due(TargetChanged); due_files == [src/shared.rs]; gate error contains \"also changed on the target branch: src/shared.rs\""
          rejects: "digest comparison that ignores the base move (covers src/shared.rs, reverting the target's change), or one that lets no round on another base cover anything (lists src/stage.rs)"
        - id: a-file-deleted-or-renamed-after-its-round-is-due-once-and-then-covered
          file: loom/src/verify/review/coverage_contract_tests.rs
          scenario: "the base holds src/a.rs and src/b.rs; the stage edits both, compute, unscoped round 1; then delete src/a.rs and rename src/b.rs to src/c.rs with the same content, compute: due_files == [src/a.rs, src/b.rs, src/c.rs] (the fingerprint records a deleted entry, and a deletion is a change to review); a scoped round 2 with scope [src/a.rs, src/b.rs, src/c.rs] at that fingerprint: due_files empty and gate::check Ok; compute again with no edit: still empty. A second fixture adds src/n.rs in the stage and edits src/a.rs, has both reviewed by an unscoped round, then deletes src/n.rs and puts src/a.rs back to its base content, so both leave the fingerprint while another change stays: due_files == [src/a.rs, src/n.rs] and the gate error holds `no longer changed by the stage, which only an unscoped round covers`; an unscoped round at that fingerprint: due_files empty and gate::check Ok"
          rejects: "a coverage rule that keeps a deleted or renamed path due for ever because no later round can hash it, so the gate never opens; one that drops a deletion from review; or one that lets a reviewed fix be taken back out without a round"

    - id: gate-boundary
      name: "Host jobs cannot write a stage's control directories, and the test guard is deleted"
      summary: "Under the gate's confinement a stage worktree's .claude, .loom and .loom-test become read-only for every host job, on Linux and macOS, so a project's own checks and tests can no longer write the next session's settings, a stage's request spool or a test request. The guard that policed worker test runs by program name is deleted."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decision D2.2 (g) and (h) of doc/plans/briefs/verification-core/common.md, with the operator's ruling of 2026-12-20 (option A). Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: gate-boundary").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. (1) Under the gate's confinement a stage worktree's .claude, .loom and .loom-test are read-only on Linux and macOS for every host job (gate checks and completions, contract runs and freezes, before_stage and after_stage checks, test jobs), with .loom/cache granted writable; a command that writes there fails with "Read-only file system" (Linux) or "Operation not permitted" (macOS) in its output. A stage worktree is a checkout whose parent directory is named .worktrees, a path loom chose and no command can change; its .git file, which a command can replace, does not decide it, and a state root of its own under .loom/work adds that rule's restrictions and removes none of these; the scratch checkouts of the base comparison and of the plan dry run are not, and stay as they are. Each control directory that is absent is created by loom before the command starts, and one that is a symlink refuses the run. In terms any project has: a project's gate commands and tests can no longer write under those three directories of the stage checkout; everything else in the checkout stays writable. (2) The guard subagent-verify-guard is deleted with its two registrations and its tests; loom hook run of that name stays harmless (unknown hook, exit 0). Stage worker-tests, which depends on this one, builds loom test; the read-only directories merge first.

        PUBLIC SURFACE (the contract session writes against these): crate::verify::criteria::{confined_policy, ConfinedPolicy, CommandSpec, stage_cache_for}; hooks::guard::{registry::find, entry::run}; fs::permissions::hooks::loom_hooks_config and BASH_HOOKS. The contracts start no process: a contract runs inside the gate's confinement, where no nested sandbox starts, and a test that skips cannot be frozen red.
        CONTRACT FILE: loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs, one file for the three contracts, declared with the plain line #[cfg(test)] mod gate_boundary_contract_tests; in loom/src/fs/permissions/codex_hooks.rs (verify/criteria declares its confine modules by path, and its mod.rs belongs to the skeleton at this level). Each test function is named after its contract id with every hyphen replaced by an underscore.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | guard-removal | delete subagent-verify-guard, its registrations, its tests and the doctrine tie (about 25 min) | agy neon (why: operator's lane choice) | loom/src/hooks/guard/verify/mod.rs, loom/src/hooks/guard/verify/matchers/mod.rs, loom/src/hooks/guard/verify/matchers/cargo.rs, loom/src/hooks/guard/verify/matchers/go.rs, loom/src/hooks/guard/verify/matchers/node.rs, loom/src/hooks/guard/verify/matchers/runners.rs, loom/src/hooks/guard/verify/matchers/tests.rs, loom/src/hooks/guard/verify/subagent_verify/mod.rs, loom/src/hooks/guard/verify/subagent_verify/tests.rs, loom/src/hooks/guard/mod.rs, loom/src/hooks/guard/registry.rs, loom/src/hooks/guard/registry/interest.rs, loom/src/fs/permissions/hooks/config.rs, loom/src/fs/permissions/codex_hooks.rs, loom/src/fs/permissions/tests/hooks_tests.rs, loom/src/fs/permissions/codex_hooks_tests.rs, loom/src/orchestrator/signals/tests_doctrine.rs, loom/tests/integration/mod.rs, loom/tests/integration/hooks_subagent_verify_guard.rs, loom/tests/integration/hooks_subagent_verify_guard_cases.rs, loom/tests/integration/hooks_subagent_verify_guard_carveout.rs, loom/tests/integration/hooks_subagent_verify_guard_main.rs, loom/tests/hook_false_positive_contracts.rs, loom/tests/hook_false_positive_contracts/support.rs, loom/tests/gate_dedup_contracts.rs, loom/tests/gate_dedup_contracts/support.rs, loom-hooks/tests/subagent-gate-payload.sh, loom-hooks/tests/common-block-ledger.sh, loom/maintainability-baseline.txt | none | doc/plans/briefs/verification-core/gate-boundary/guard-removal.md |
        | protected-dirs | a stage worktree's .claude, .loom and .loom-test read-only for every host job, .loom/cache re-granted, Linux and Seatbelt (about 28 min) | opus (why: it changes the confinement of every gate job, contract run and test job on two platforms) | loom/src/verify/criteria/confine_protected.rs, loom/src/verify/criteria/confine_protected_tests.rs, loom/src/verify/criteria/confine_seatbelt.rs, loom/src/verify/criteria/confine_seatbelt_tests.rs, loom/src/verify/criteria/confine_host.rs | none | doc/plans/briefs/verification-core/gate-boundary/protected-dirs.md |
        Briefs are in doc/plans/briefs/verification-core/gate-boundary/. Start the 1 native unit in ONE message (loom subagents start) with its brief's absolute path in this worktree, at effort high: guard-removal as an agy unit (gemini-4-neon). In that same message spawn the 1 Claude worker, protected-dirs, BY AGENT TYPE loom-senior-software-engineer, run_in_background, each with "Your brief: <path>. Read it in full before anything else." and no name. Wait with one background loom subagents watch covering the units and the agents (claude:<agent-id>). When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract file read-only in every unit's prompt file or brief, and in every Claude worker's prompt. The two share no file and no symbol. Then the logic probe with the INVARIANTS line (the two confine files), and review.

        WHERE THE REAL LAUNCH HAPPENS: the two frozen contracts read the generated policy, one backend's branch per host, and start nothing; a policy generated right and applied wrong passes them. The worker test a_confined_criterion_cannot_write_worktree_control_files starts a real confined command and sees each write refused. It runs where a nested sandbox can start: a developer's shell outside any loom session, and CI's full-suite steps, which set LOOM_TEST_REQUIRE_SANDBOX_FREE=1 so a skip fails there. Inside this stage's gate and inside a stage session it prints a SKIP line and passes. Do not report the read-only directories as proved by this stage's gate: the proof of the launch is CI and the operator's check in the plan's section "After this plan is installed". The plan's integration-verify runs the test once and reports which line it printed.

        INVARIANTS: under the gate's confinement a stage worktree's .claude, .loom (except .loom/cache) and .loom-test are read-only on Linux and macOS, so no host job can plant settings, spool lines or test requests; the rest of the worktree and .loom/cache stay writable; a checkout that is not a stage worktree is confined exactly as before; a control entry that is a symlink or not a directory refuses the run and starts no command; nothing a confined command writes can switch the protection off for the next one; a removed guard name never blocks.

        INTEGRITY: expected events, each because the guard and its tests are deleted (common.md rule 3) or because the confinement of a stage worktree changes (option A). TI-decl-rust and TI-assert-rust fall (about 1,900 test lines of the guard and its integration target). TI-edit on loom/tests/hook_false_positive_contracts.rs, loom/tests/gate_dedup_contracts.rs, loom/src/fs/permissions/tests/hooks_tests.rs (count 42 to 41), loom/src/fs/permissions/codex_hooks_tests.rs, loom/src/hooks/guard/registry/interest.rs (two assertions of its tests), loom/src/verify/criteria/confine_protected_tests.rs (`a_tree_without_its_own_state_root_protects_nothing` split: a stage worktree now protects its control directories). tests_doctrine.rs loses one tuple of the surfaces a BLOCK-A assertion iterates; the assertion statement is unchanged. Paste this paragraph into every reviewer prompt.

        MINUTES: about 85 (contract session 15, the confinement worker 28, logic probe 8, one review round 15, fixes 10, gate 10).

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "test -f loom/src/hooks/guard/verify/mod.rs"
          description: "the guard this stage deletes is at the base"
        - command: "rg -q 'fn protected' loom/src/verify/criteria/confine_protected.rs"
          description: "the function this stage changes is where the brief places it"
      after_stage:
        - command: "test ! -e loom/src/hooks/guard/verify/mod.rs"
          description: "the guard is deleted"
        - command: "rg -qF '.loom-test' loom/src/verify/criteria/confine_protected.rs"
          description: "the confinement names the request directory"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions"
          timeout_secs: 1800
          stdout_contains: ["the_guard_is_gone ... ok", "a_stage_worktree_is_confined_with_read_only_control_directories ... ok", "a_confined_command_keeps_the_worktree_and_the_map_cache_writable ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::confine::host::protected"
          timeout_secs: 1800
          stdout_contains: ["a_stage_worktree_protects_its_control_directories_and_grants_the_cache ... ok", "a_symlinked_control_directory_refuses_the_run ... ok", "a_worktree_whose_git_file_was_replaced_keeps_its_protection ... ok", "a_stage_worktree_with_a_state_root_of_its_own_keeps_both_rules ... ok", "seatbelt_denies_the_control_directories_and_allows_the_cache_last ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::confine::host::seatbelt"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test hook_false_positive_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test gate_dedup_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1800
        - "bash loom-hooks/tests/subagent-gate-payload.sh"
        - "bash loom-hooks/tests/common-block-ledger.sh"
        - "! rg -n 'subagent-verify-guard|VERIFY_PROGRAMS|SUBAGENT_VERIFY_MESSAGE' loom/src loom/tests loom-hooks/tests -g '!loom/src/orchestrator/signals/**' -g '!loom/tests/fixtures/**' -g '!loom/src/fs/permissions/codex_hooks_tests.rs' -g '!loom/src/fs/permissions/codex_hooks/**'"
      files:
        - "loom/src/hooks/guard/verify/mod.rs"
        - "loom/src/hooks/guard/verify/matchers/mod.rs"
        - "loom/src/hooks/guard/verify/matchers/cargo.rs"
        - "loom/src/hooks/guard/verify/matchers/go.rs"
        - "loom/src/hooks/guard/verify/matchers/node.rs"
        - "loom/src/hooks/guard/verify/matchers/runners.rs"
        - "loom/src/hooks/guard/verify/matchers/tests.rs"
        - "loom/src/hooks/guard/verify/subagent_verify/mod.rs"
        - "loom/src/hooks/guard/verify/subagent_verify/tests.rs"
        - "loom/src/hooks/guard/mod.rs"
        - "loom/src/hooks/guard/registry.rs"
        - "loom/src/hooks/guard/registry/interest.rs"
        - "loom/src/fs/permissions/hooks/config.rs"
        - "loom/src/fs/permissions/codex_hooks.rs"
        - "loom/src/fs/permissions/tests/hooks_tests.rs"
        - "loom/src/fs/permissions/codex_hooks_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine.rs"
        - "loom/tests/integration/mod.rs"
        - "loom/tests/integration/hooks_subagent_verify_guard.rs"
        - "loom/tests/integration/hooks_subagent_verify_guard_cases.rs"
        - "loom/tests/integration/hooks_subagent_verify_guard_carveout.rs"
        - "loom/tests/integration/hooks_subagent_verify_guard_main.rs"
        - "loom/tests/hook_false_positive_contracts.rs"
        - "loom/tests/hook_false_positive_contracts/support.rs"
        - "loom/tests/gate_dedup_contracts.rs"
        - "loom/tests/gate_dedup_contracts/support.rs"
        - "loom-hooks/tests/subagent-gate-payload.sh"
        - "loom-hooks/tests/common-block-ledger.sh"
        - "loom/src/verify/criteria/confine_protected.rs"
        - "loom/src/verify/criteria/confine_protected_tests.rs"
        - "loom/src/verify/criteria/confine_seatbelt.rs"
        - "loom/src/verify/criteria/confine_seatbelt_tests.rs"
        - "loom/src/verify/criteria/confine_host.rs"
        - "loom/maintainability-baseline.txt"
        - "loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs"
      artifacts:
        - "loom/src/verify/criteria/confine_protected.rs"
        - "loom/src/verify/criteria/confine_seatbelt.rs"
        - "loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs"
      wiring:
        - source: "loom/src/verify/criteria/confine_protected.rs"
          pattern: ".loom-test"
          literal: true
          description: "the gate's confinement binds the request directory read-only"
      contracts:
        - id: the-guard-is-gone
          file: loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs
          scenario: "`registry::find(\"subagent-verify-guard\")` None; `entry::run` of that name with a Bash `cargo test` payload, LOOM env set: exit 0, stderr \"unknown hook\"; `loom_hooks_config()` and `BASH_HOOKS` name it nowhere"
          rejects: "a deletion that leaves a registration, or makes the removed name block or fail"
        - id: a-stage-worktree-is-confined-with-read-only-control-directories
          file: loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs
          scenario: "a temporary layout <root>/.worktrees/s/ holding a regular file .git and the directories .claude and .loom, with no .loom-test; a stage cache for it; call crate::verify::criteria::confined_policy(&CommandSpec::shell(\"true\"), &tree, &cache), which starts no process (precondition: the operating system's launcher is installed, as every confined criterion needs; the call creates the cache root and the command's scratch). Checks on Linux: the arguments hold a read-only bind of <tree>/.claude, of <tree>/.loom and of <tree>/.loom-test, each after the writable bind of the tree, and <tree>/.loom-test exists as a directory afterwards; on macOS: the profile argument denies file writes under the three directories after the rule that allows the tree. A second call with .claude replaced by a symlink into the tree returns an error naming .claude. A third layout holds a real directory .loom/work: the three read-only binds are there all the same, and the state root is read-only too"
          rejects: "a profile that protects only a tree holding the state root, one that binds .claude alone, one that skips a directory that does not exist yet so a confined command can create and fill it, or one that a directory at .loom/work turns back into the checkout's rule"
        - id: a-confined-command-keeps-the-worktree-and-the-map-cache-writable
          file: loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs
          scenario: "the same stage-worktree layout and call: the tree itself is still bound writable, and <tree>/.loom/cache is bound writable after the read-only bind of <tree>/.loom (Linux) or allowed after the deny (macOS); then the same call for a plain temporary directory that is not under a .worktrees parent: its arguments hold none of the three read-only binds"
          rejects: "a worktree bound read-only, a missing grant for the map cache a criterion refreshes, or the binds applied to every checkout such as the scratch checkout of the base comparison"

    - id: worker-tests
      name: "A worker runs its tests where the gate runs them"
      summary: "loom test -- <command> runs a worker's test command through the daemon in the stage worktree under the gate's confinement, for every lane, and prints what the gate would read. The daemon reads requests from one directory of the worktree, which the confinement merged before this stage keeps read-only for every host job."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["verification-skeleton", "gate-boundary"]
      description: |
        Decision D2.2 of doc/plans/briefs/verification-core/common.md, with the operator's ruling of 2026-12-20: one request directory for every lane and no relay kind. Stage gate-boundary, merged before this one, keeps that directory read-only for every host job. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: worker-tests").
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES. loom test [--timeout-secs <n>] -- <command>... run inside a stage worktree writes one request file into <worktree>/.loom-test/ and waits. Each tick the daemon lists that directory of every live stage through a handle opened without following links (capped), reads each request through a no-follow, single-link, regular-file, owner-checked, bounded read, claims it exactly once (a claim file holds the job id, the job is queued under that id, the request's name goes last) and queues a host job of kind Test, or answers with a refusal: a request older than the stage's attempt or unclaimed for 10 minutes; a stage whose command confinement resolves to inherit (asked again by the job child before anything runs); in a standard stage a command an adapter recognises as a full run; a working directory outside the worktree; a knowledge stage; a stage with no live session and no active native unit; more than 12 test jobs of the stage queued or running. The job child runs the one command where a criterion of that stage runs (the same confinement, network, stage cache and setup prefix; the worker's words stay literal, a host-side caller's command is expanded as criterion text), writes the log and the result under <state root>/verification/<stage>/tests/<job>/, and the daemon publishes the result and a capped log into the request directory by exclusive creation through its handle. The command prints "Test job: exited <code>" and the output a failed criterion would print, and exits with the command's code (124 on a timeout, 125 refused or cancelled, 75 pending; never 0 unless the command exited 0); the same command run again after a pending answer keeps waiting for the same job, one caller per pending answer. A test job never occupies current.json or pending.json, is bound to no HEAD or tree digest, writes no gate history and is charged to no budget. Plan 1's readers of current.json do not see one, so this stage decides them: the daemon's automatic gate check waits while a test job of the stage is queued or running, every takedown of the stage's agents cancels its test jobs, and the idle-stop hook goes on not counting one. test_jobs::submit and load_result serve a host-side caller without a request file. TestRequest.exclusive (a field the skeleton defines) is set only by such a caller: a job submitted with it takes every check slot while its command runs, which stage check-concurrency builds in the job child; the command loom test has no flag for it and the drain always sets false, so no worker can hold every slot of the project. The names loom gives in the request directory are worktree scaffold: no tree digest, review fingerprint or commit sees them, and patterns for exactly those names are in the exclude patterns loom writes to info/exclude, so git status never lists them. Any other file there is the project's: loom never removes or runs it, and a project that tracks .loom-test/ is told that loom test cannot run. The settled record decides every answer: load_result, the publication and the command report a job cancelled, timed out or interrupted as that, whatever exit code its child had saved. A command started by loom test cannot write a request itself: the confinement stage gate-boundary merged keeps .loom-test read-only for every host job.

        PUBLIC SURFACE (the contract session writes against these): the block "Pinned surface" at the top of doc/plans/briefs/verification-core/worker-tests/t1-core.md holds every signature (host_verify::test_jobs: TestRequest, TestSubmission, TestRefusal, RefusalKind, TestState, TestResult, submit, queue_test_job, Claim, load_result, read_log_tail, live, cancel_live, drain_request_dirs, publish_ended, the wire and directory types, refusals::{unconfined, allow_unconfined}). Also: crate::host_verify::child::run_job(work_dir, stage_id, job_id) -> Result<JobResult>; crate::host_verify::tests_complete_support::{Fixture, STAGE, SESSION}; crate::host_verify::submit::{submit, Submission, SubmitRequest} and plan 1's submit::quiet::submit_if_idle; store::{load_current, load_pending}; history::read; commands::test::{request::{worktree_root, write_request}, wait::{await_answer, Answer}, report::render} (Answer is pinned in the same block); git::worktree::{TEST_REQUEST_DIR, is_test_request_name}; crate::verify::criteria::{confined_policy, ConfinedPolicy, CommandSpec, stage_cache_for}; host_verify::digest::tree_digest; verify::review::fingerprint::compute. A contract that runs a command sets command_confinement to inherit on its fixture and holds a guard of host_verify::test_jobs::refusals::allow_unconfined() on the thread that drains or calls run_job, because a contract runs inside the gate's confinement where no nested sandbox starts, and admission and the job child both refuse inherit by design. run_job settles no record: before load_result or publish_ended the contract saves the record as the runner would (state Passed or Failed from the JobResult, finished_at now), else load_result answers Running; the contract on the request directory's confinement reads the generated policy and starts nothing.
        CONTRACT FILES and their plain module lines, each in a file this stage owns: loom/src/host_verify/test_jobs/contract_tests.rs (mod contract_tests; in host_verify/test_jobs.rs), loom/src/commands/test/contract_tests.rs (in commands/test.rs). Each test function is named after its contract id with every hyphen replaced by an underscore.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | t1-core | queue and submit with the refusals, load_result, read_log_tail, wire format, directory handle, refusal ledger, retention, the full-run rule made callable (about 28 min) | opus (why: the refusals are the daemon's trust decision on a command an agent chose) | loom/src/host_verify/test_jobs.rs, loom/src/host_verify/test_jobs/wire.rs, loom/src/host_verify/test_jobs/dir.rs, loom/src/host_verify/test_jobs/queue.rs, loom/src/host_verify/test_jobs/refusals.rs, loom/src/host_verify/test_jobs/retention.rs, loom/src/host_verify/test_jobs/tests.rs, loom/src/host_verify/test_jobs/queue_tests.rs, loom/src/host_verify/store/retention.rs, loom/src/host_verify/store.rs, loom/src/plan/schema/mod.rs, loom/src/plan/schema/validation_suite.rs, loom/src/plan/schema/validation.rs, loom/src/plan/schema/validation/acceptance_command.rs | skeleton test_jobs API; wire, dir, queue signatures | doc/plans/briefs/verification-core/worker-tests/t1-core.md |
        | t2-drain | the daemon's drain of the request directory and the tick glue; the automatic gate waits for a live test job, a takedown cancels test jobs (about 35 min) | opus (why: the daemon reads files any worker of the stage can plant) | loom/src/host_verify/test_jobs/drain.rs, loom/src/host_verify/test_jobs/drain/listing.rs, loom/src/host_verify/test_jobs/drain_tests.rs, loom/src/orchestrator/core/test_requests.rs, loom/src/orchestrator/core/test_requests_tests.rs, loom/src/orchestrator/core/spool_drain.rs, loom/src/orchestrator/core/run.rs, loom/src/orchestrator/core/gate_autorun.rs, loom/src/orchestrator/core/gate_autorun_tests.rs, loom/src/orchestrator/core/event_handler/takedown_jobs.rs, loom/src/orchestrator/core/event_handler/host_job_cancel_tests.rs, loom/src/commands/hook/idle_stop_tests.rs | queue, live, cancel_live, wire, dir, publish_claim, answer | doc/plans/briefs/verification-core/worker-tests/t2-drain.md |
        | t3-child-publish | the job child and the publication into the request directory (about 30 min) | opus (why: the child runs an agent-chosen command under the gate's confinement, and the daemon writes into an agent-writable directory) | loom/src/host_verify/child_test.rs, loom/src/host_verify/child_test_tests.rs, loom/src/host_verify/test_jobs/publish.rs, loom/src/host_verify/test_jobs/publish_tests.rs | skeleton store routing, JobTree, wire, dir | doc/plans/briefs/verification-core/worker-tests/t3-child-publish.md |
        | t4-cli-dir | the command and the directory's scaffold lists (about 30 min) | agy neon (why: operator's lane choice) | loom/src/commands/test.rs, loom/src/commands/test/request.rs, loom/src/commands/test/wait.rs, loom/src/commands/test/report.rs, loom/src/commands/test/tests.rs, loom/src/git/worktree/mod.rs, loom/src/git/worktree/settings.rs, loom/src/git/worktree/tests_settings.rs, loom/src/handoff/completion/content.rs, loom/src/handoff/completion/content_tests.rs, loom/src/git/cleanup/worktree.rs, loom/src/git/cleanup/worktree_failure.rs, loom/src/git/cleanup/tests_spool.rs | wire names and RequestFile, TestResult | doc/plans/briefs/verification-core/worker-tests/t4-cli-dir.md |
        Briefs are in doc/plans/briefs/verification-core/worker-tests/. Before spawning: the skeleton's surface must be at the base (before_stage checks). The main agent writes `pub(crate) mod drain;` and `pub(crate) mod publish;` into `host_verify/test_jobs.rs` and creates the two empty files, all before starting any worker. t2, t3 and t4 compile against t1's pinned signatures; the crate compiles once t1, t2 and t3 have returned (t2 calls `publish_claim`/`answer`, t3 calls `dir` and `wire`). t4's `TEST_REQUEST_DIR` is used by t1; until t4 returns t1 uses the literal and reports. Then `loom check worker-tests --static` (reachable checks), the logic probe with the INVARIANTS line (drain, publish, child), review. Start the 1 native unit in ONE message (loom subagents start) with its brief's absolute path in this worktree, at effort high: t4-cli-dir as an agy unit (gemini-4-neon). In that same message spawn the 3 Claude workers, t1-core, t2-drain and t3-child-publish, BY AGENT TYPE loom-senior-software-engineer, run_in_background, each with "Your brief: <path>. Read it in full before anything else." and no name. Wait with one background loom subagents watch covering the units and the agents (claude:<agent-id>). When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's prompt file or brief, and in every Claude worker's prompt.

        INVARIANTS: no test job is queued for, and none runs in, a stage whose confinement resolves to inherit; no test job is queued for a knowledge stage, or past 12 live jobs of the stage; a request file is read only through a handle opened without following links, only when single-linked, regular, owned by the daemon's uid and at most 64 KiB, and only for a live stage; a request id yields at most one job, across a daemon restart at any point too; loom removes no name in the request directory that is not of its own form, and none of a job that has not ended; an answer never says exited for a job whose record was cancelled, timed out or interrupted; nothing of a test job is written to current.json, pending.json, a 32-hex job directory or the gate history; the daemon writes into the request directory only by exclusive creation through its handle and never replaces or follows an existing name; the daemon starts no automatic gate check while a test job of the stage is live; a takedown of a stage's agents leaves no live test job of the stage; a test job's command runs with the same confinement, network, cache and setup prefix a criterion of that stage gets; the CLI exits 0 only for a command that exited 0; a request file moves neither the tree digest nor the review fingerprint and shows in no git status.

        INTEGRITY: no expected event. t4 extends existing tests of the scaffold lists and t2 adds one test each to gate_autorun_tests.rs, host_job_cancel_tests.rs and idle_stop_tests.rs; neither removes an assertion. Paste this paragraph into every reviewer prompt.

        MINUTES: about 108 with one review round, above the 90-minute target (contract session 25 for two files, the widest worker 35, compile 5, logic probe 10, one review round 15, fixes 10, gate 10). Weighed and taken: the confinement and the guard removal are stage gate-boundary, beside the skeleton. Weighed and refused: the command (t4) as a stage behind the daemon side would add a level to the plan for one worker, and the request format, the drain, the child and the publication share one wire format and one trust decision, so no two of them can be reviewed apart.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'JobKind::Test' loom/src/host_verify/child.rs"
          description: "the skeleton's Test arm is in the job child"
        - command: "rg -qF 'fn live_record' loom/src/host_verify/store.rs"
          description: "the skeleton's store routing for a test job exists"
        - command: "rg -qF 'replaced by stage worker-tests' loom/src/host_verify/test_jobs.rs"
          description: "the skeleton's stubs are at the base"
        - command: "rg -qF '.loom-test' loom/src/verify/criteria/confine_protected.rs"
          description: "stage gate-boundary merged: host jobs cannot write the request directory"
      after_stage:
        - command: "! rg -q 'replaced by stage worker-tests' loom/src"
          description: "no stub of this stage remains"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs"
          timeout_secs: 1800
          stdout_contains: ["a_request_is_claimed_once ... ok", "an_unsafe_request_runs_nothing ... ok", "a_test_job_stays_out_of_the_gate ... ok", "inherit_confinement_is_refused ... ok", "a_full_run_is_refused_in_a_standard_stage ... ok", "a_request_without_a_live_stage_is_refused ... ok", "a_planted_result_name_is_not_followed ... ok", "a_thirteenth_test_job_is_refused_for_capacity ... ok", "a_request_file_moves_neither_the_tree_digest_nor_the_review_fingerprint ... ok", "the_request_directory_is_one_the_gate_binds_read_only ... ok", "an_argument_with_shell_characters_reaches_the_command_as_one_word ... ok", "a_published_log_is_cut_to_its_bound ... ok", "a_directory_full_of_published_names_still_yields_its_request ... ok", "an_unknown_liveness_answer_cancels_nothing ... ok", "read_log_tail_is_bounded_and_ends_on_a_char_boundary ... ok", "a_saved_result_never_outranks_the_settled_record ... ok", "a_restart_at_any_write_of_a_claim_runs_the_request_once ... ok", "foreign_and_tracked_files_are_never_touched ... ok", "a_live_jobs_receipts_outlive_thirty_minutes ... ok", "an_unclaimed_request_expires ... ok", "a_stage_with_no_agent_on_record_is_not_live ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_test"
          timeout_secs: 1800
          stdout_contains: ["a_job_whose_stage_became_unconfined_runs_nothing ... ok", "a_directory_requests_words_stay_literal ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::test"
          timeout_secs: 1800
          stdout_contains: ["a_test_job_reads_as_the_gate_records_it ... ok", "a_command_past_its_timeout_is_killed_and_reads_124 ... ok", "the_first_line_and_the_exit_code_agree_for_every_ending ... ok", "two_callers_of_one_command_get_a_job_each ... ok", "a_killed_caller_leaves_nothing_to_resume ... ok", "a_marker_of_a_running_job_is_followed_after_31_minutes ... ok", "a_published_result_of_a_job_still_running_is_not_an_answer ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::worktree"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib handoff::completion::content"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib git::cleanup"
          timeout_secs: 1800
          stdout_contains: ["removal_keeps_a_projects_file_in_the_request_directory ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::spool_drain"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::spool_drain::test_requests"
          timeout_secs: 1800
          stdout_contains: ["drain_test_requests_skips_a_stage_whose_session_is_dead ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs::gate_autorun"
          timeout_secs: 1800
          stdout_contains: ["a_live_test_job_defers_the_automatic_check ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::host_job_cancel_tests"
          timeout_secs: 1800
          stdout_contains: ["a_takedown_cancels_the_stages_test_jobs ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop"
          timeout_secs: 1800
          stdout_contains: ["a_live_test_job_does_not_let_the_session_stop ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "rg -qF '.loom-test' loom/src/git/worktree/settings.rs"
      files:
        - "loom/src/host_verify/test_jobs.rs"
        - "loom/src/host_verify/test_jobs/wire.rs"
        - "loom/src/host_verify/test_jobs/dir.rs"
        - "loom/src/host_verify/test_jobs/queue.rs"
        - "loom/src/host_verify/test_jobs/refusals.rs"
        - "loom/src/host_verify/test_jobs/retention.rs"
        - "loom/src/host_verify/test_jobs/tests.rs"
        - "loom/src/host_verify/test_jobs/queue_tests.rs"
        - "loom/src/host_verify/store/retention.rs"
        - "loom/src/host_verify/store.rs"
        - "loom/src/plan/schema/mod.rs"
        - "loom/src/plan/schema/validation_suite.rs"
        - "loom/src/plan/schema/validation.rs"
        - "loom/src/plan/schema/validation/acceptance_command.rs"
        - "loom/src/host_verify/test_jobs/drain.rs"
        - "loom/src/host_verify/test_jobs/drain/listing.rs"
        - "loom/src/host_verify/test_jobs/drain_tests.rs"
        - "loom/src/orchestrator/core/test_requests.rs"
        - "loom/src/orchestrator/core/test_requests_tests.rs"
        - "loom/src/orchestrator/core/spool_drain.rs"
        - "loom/src/orchestrator/core/run.rs"
        - "loom/src/orchestrator/core/gate_autorun.rs"
        - "loom/src/orchestrator/core/gate_autorun_tests.rs"
        - "loom/src/orchestrator/core/event_handler/takedown_jobs.rs"
        - "loom/src/orchestrator/core/event_handler/host_job_cancel_tests.rs"
        - "loom/src/commands/hook/idle_stop_tests.rs"
        - "loom/src/host_verify/child_test.rs"
        - "loom/src/host_verify/child_test_tests.rs"
        - "loom/src/host_verify/test_jobs/publish.rs"
        - "loom/src/host_verify/test_jobs/publish_tests.rs"
        - "loom/src/commands/test.rs"
        - "loom/src/commands/test/request.rs"
        - "loom/src/commands/test/wait.rs"
        - "loom/src/commands/test/report.rs"
        - "loom/src/commands/test/tests.rs"
        - "loom/src/git/worktree/mod.rs"
        - "loom/src/git/worktree/settings.rs"
        - "loom/src/git/worktree/tests_settings.rs"
        - "loom/src/handoff/completion/content.rs"
        - "loom/src/handoff/completion/content_tests.rs"
        - "loom/src/git/cleanup/worktree.rs"
        - "loom/src/git/cleanup/worktree_failure.rs"
        - "loom/src/git/cleanup/tests_spool.rs"
        - "loom/src/host_verify/test_jobs/contract_tests.rs"
        - "loom/src/commands/test/contract_tests.rs"
      artifacts:
        - "loom/src/host_verify/test_jobs.rs"
        - "loom/src/host_verify/child_test.rs"
        - "loom/src/host_verify/test_jobs/queue.rs"
        - "loom/src/host_verify/test_jobs/drain.rs"
        - "loom/src/host_verify/test_jobs/publish.rs"
        - "loom/src/commands/test.rs"
        - "loom/src/commands/test/request.rs"
        - "loom/src/commands/test/wait.rs"
        - "loom/src/commands/test/report.rs"
      reachable:
        - symbol: drain_request_dirs
          from: run_tick
          description: "the daemon's tick drains the request directories"
        - symbol: publish_ended
          from: run_tick
          description: "the daemon's tick publishes ended test jobs"
        - symbol: queue_test_job
          from: drain_request_dirs
          description: "a claimed request is queued through the one handler"
        - symbol: unconfined
          from: run_job
          description: "the job child asks again whether the stage's commands are confined"
      wiring:
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "drain_test_requests("
          literal: true
          description: "the tick calls the drain before the host jobs step"
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "publish_test_results("
          literal: true
          description: "the tick publishes results after the host jobs step"
        - source: "loom/src/orchestrator/core/gate_autorun.rs"
          pattern: "test_jobs::live("
          literal: true
          description: "the automatic gate waits for a live test job"
        - source: "loom/src/orchestrator/core/event_handler/takedown_jobs.rs"
          pattern: "test_jobs::cancel_live("
          literal: true
          description: "a takedown cancels the stage's test jobs"
        - source: "loom/src/handoff/completion/content.rs"
          pattern: "TEST_REQUEST_DIR"
          literal: true
          description: "the tree digest and the untracked-input check skip the request directory"
        - source: "loom/src/host_verify/child_test.rs"
          pattern: "run_spec_in_stage_network("
          literal: true
          description: "the test job's command runs through the entry a criterion's command runs through, with the stage's confinement, network and cache"
      contracts:
        - id: a-test-job-reads-as-the-gate-records-it
          file: loom/src/commands/test/contract_tests.rs
          scenario: "Fixture Standard, inherit, one Simple criterion `sh -c 'echo out-line; echo err-line >&2; exit 3'`; a Check job via `fx.record` + `run_job` gives acceptance-0's summary S; a test job with the same command written by `save_record`/`save_request` (Running, requests [id]) + `run_job` stands in for the runner's child; `publish_ended` stands in for the tick's publication; `await_answer` + `render` on the worktree. Preconditions: `run_job`'s `load_running` needs the record Running (`live_record`); `publish_ended` needs a terminal record, `requests[0]` an id and the directory present (create it). Checks: first line `Test job: exited 3`, exit 3, the printed text without its first line and without the `Waited` and log lines equals S without its first line, `load_result` state Exited. Then the whole way on a second fixture: Fixture Standard, inherit, the allow_unconfined guard on the test's thread; write_request with argv [sh, -c, 'echo out-line; exit 3']; drain_request_dirs with a live predicate; the one Queued record is saved Running, run_job runs it, the record is settled from its JobResult; publish_ended; await_answer on the id write_request returned, then render: first line `Test job: exited 3`, exit code 3, the text holds out-line. Nothing between the steps is written by the test except the record's state changes, which are the runner's"
          rejects: "a test job that loses stderr, the setup prefix or the exit code, prints exit 0 or 1 for a command that exited 3, or renders output differently from the gate, or two halves that each pass alone and disagree on a file name, an id or the shape of the request, the claim or the result"
        - id: a-request-is-claimed-once
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "Fixture Standard (confined default), `write_request` with `go test ./orders/... -run TestPrice`; `drain_request_dirs` twice with `&|_| Ok(true)`; preconditions: stage Executing owned by SESSION (session record Running), `attempt_started_at` before the file's mtime. Checks: one test job Queued, request name gone, `<id>.claimed.json` present, second drain claims 0; rewriting the same id gives no second job. A daemon stopped inside a claim: call that job J and rebuild what a daemon leaves that stopped before its last writes: write the request file back under the same name and remove <id>.claimed.json. Drain again: J is still the only test job, its record is unchanged, the claim note names J again and the request name is gone. Then the other side: a claim file and the request with the record of its job removed: one drain queues exactly one job, under the job id the claim holds"
          rejects: "a drain that queues a request each time it sees it, or that relies on the request's name being gone to queue it once, a claim that loses the request when the daemon stops before queueing, or a recovery that starts a second copy of a running command"
        - id: an-unsafe-request-runs-nothing
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "five requests: a symlink to a valid request outside, a hard link, a FIFO, a 65 KiB file, `dir: \"../..\"`; one drain; checks: no test job, each name gone, the symlink target untouched, a refusal per id in `refusals.jsonl`, the drain returns within 2 s (FIFO). A project's own files, Fixture Standard, exclude patterns written as the scaffold writes them. (a) an untracked .loom-test/notes.txt beside a written request: the drain queues the request, notes.txt keeps its bytes, git status --porcelain --untracked-files=all lists it and lists no request, claim, result or log. (b) in a second fixture .loom-test/ holds a committed file whose name is a valid request name and whose content is a valid request, and an untracked aged <id>.log: the drain queues nothing, removes nothing, and refusals.jsonl names .loom-test"
          rejects: "a reader that follows links, blocks on a FIFO, reads past the cap, or trusts `dir`; a drain that deletes names it does not know, runs a file the project committed, or an exclude pattern that hides the project's file"
        - id: a-test-job-stays-out-of-the-gate
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "submit a test job and mark it Running; then `submit_if_idle` with a full Check request returns Some; a plain `submit` Check is `Queued` (not Joined, Waiting or Superseded); `load_current` is that check, `load_pending` None; end the test job and `history::record_ended` it: `history::read` is empty"
          rejects: "a test job written to current.json or a 32-hex job directory, or recorded in the gate history"
        - id: inherit-confinement-is-refused
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "stage with `command_confinement: inherit`; `submit` gives Refused Permanent naming inherit; no record under tests/. The setting changed while a job was queued: Fixture Standard, confined default, a setup command and a test command that each write a marker outside the worktree; submit gives Queued; update_stage sets command_confinement to inherit; the record is saved Running and run_job called without the allow_unconfined guard; the record then settled: load_result is Refused with a reason naming inherit, and neither marker exists"
          rejects: "admission that runs an agent's command unconfined, or a child that trusts the answer admission gave before the setting changed and runs an agent's command on the host unconfined"
        - id: a-full-run-is-refused-in-a-standard-stage
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "Standard: `cargo test` and `go test ./...` Refused Permanent with \"integration-verify\" and a scoped example; `go test ./orders/... -run TestPrice` Queued; IntegrationVerify: `go test ./...` Queued"
          rejects: "a refusal by program name, or one applied to integration-verify"
        - id: a-request-without-a-live-stage-is-refused
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "a Knowledge stage with a request file, and a Standard stage whose predicate returns false; drain; checks: no job for either and both files untouched (a stage that fails admission is not read); test_jobs::submit for the Knowledge stage returns Refused with kind Permanent"
          rejects: "admission by attribution alone, or reading a dead stage's directory"
        - id: a-planted-result-name-is-not-followed
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "before publication plant `<id>.result.json` as a symlink to a file outside and `<id>.log` as a regular file; end the job; `publish_ended`; checks: target unchanged, planted file unchanged, a refusal recorded, `published` marker set"
          rejects: "a publisher that writes by path, truncates, or follows the link"
        - id: a-thirteenth-test-job-is-refused-for-capacity
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "12 queued test jobs; the 13th `submit` is `Refused` with kind `Capacity`; end one; the next is Queued"
          rejects: "an untyped refusal plan 4 cannot retry, or no cap"
        - id: a-request-file-moves-neither-the-tree-digest-nor-the-review-fingerprint
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "Fixture Standard: a stage worktree on its branch with one committed change, its exclude patterns written the way the scaffold writes them (add_worktree_exclude_patterns; read its name at the stage base). Take host_verify::digest::tree_digest(worktree), verify::review::fingerprint::compute(worktree, target) and the output of git status --porcelain. Then write_request (which creates .loom-test/<id>.request.json) and plant <id>.claimed.json, <id>.result.json and <id>.log beside it. All three values are byte for byte what they were, and completion_scaffold holds for each of the four names"
          rejects: "a scaffold list that one of the three readers misses, so that every loom test call moves the tree digest (plan 1's unchanged-tree answer and every held result), the review fingerprint (per-file coverage), or shows in git status"
        - id: the-request-directory-is-one-the-gate-binds-read-only
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "a temporary layout <root>/.worktrees/s/ holding a regular file .git; crate::verify::criteria::confined_policy(&CommandSpec::shell(\"true\"), &tree, &cache), which starts no process (precondition: the operating system's launcher is installed). On Linux the arguments hold a read-only bind of tree.join(TEST_REQUEST_DIR) after the writable bind of the tree; on macOS the profile denies file writes under it after the rule that allows the tree"
          rejects: "a request directory whose name differs from the one stage gate-boundary protects, so a command started by loom test can write a request and chain itself"
        - id: an-argument-with-shell-characters-reaches-the-command-as-one-word
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "argv [printf, '%s\\n', W] where W is `a b; touch INJECTED $(touch SUB) > OUT | x ${STAGE_ID} ${WORKTREE} it's` with a backtick command `touch TICK` inside; the command is wire::command_line(argv); a test job with that command (Fixture Standard, inherit, the guard, save_record and save_request, requests [id], Running) and run_job, the record then settled; load_result is Exited with exit code 0 and its output holds W byte for byte on one line; none of INJECTED, SUB, TICK or OUT exists in the worktree. check_request refuses an argv of MAX_ARGV_WORDS + 1 words and a word of MAX_WORD_BYTES + 1 bytes"
          rejects: "a command line joined with spaces or quoted for display only, so a worker's argument is run by the shell, or a context variable expanded inside a worker's word"
        - id: a-published-log-is-cut-to-its-bound
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "a test job ended Exited whose output.log under the state root holds a first line HEAD-MARK, 3 MiB of filler and a last line TAIL-MARK, with requests [id] and the request directory present; publish_ended; the published <id>.log is at most 1 MiB plus 4 KiB, holds HEAD-MARK and TAIL-MARK, and the published <id>.result.json is at most 64 KiB with an output of at most 8 KiB; the log under the state root is unchanged"
          rejects: "a publisher that copies a whole log into a directory every worker of the stage reads, or keeps only one end of it"
        - id: a-saved-result-never-outranks-the-settled-record
          file: loom/src/host_verify/test_jobs/contract_tests.rs
          scenario: "a test job (requests [id], the request directory present) whose child file test-result.json says Exited 0 (save_result), with the record in turn: Running: load_result is Running; Cancelled with detail `stage agents taken down`, and Interrupted: Cancelled with the detail as reason; Failed with detail `deadline of 120 s passed`: TimedOut; Passed: Exited 0. For the cancelled record publish_ended writes <id>.result.json with state cancelled"
          rejects: "a reader that takes the child's file whenever it exists, so a job cancelled or timed out after its command returned reads as a pass"
        - id: a-command-past-its-timeout-is-killed-and-reads-124
          file: loom/src/commands/test/contract_tests.rs
          scenario: "Fixture Standard, inherit; a test job (save_record and save_request, Running) whose command is `sh -c 'sleep 60 & echo $! > <P outside the worktree>; wait'` with timeout_secs 1; run_job returns within 30 s; load_result is TimedOut with exit_code None; publish_ended, await_answer and render give exit code 124 and a first line that names the timeout; the process whose id is in P is gone within 5 s. Precondition: run_job needs the record Running"
          rejects: "a child that lets the command run past its timeout, reports the shell's signal code as the command's exit, or stops the shell and leaves what it started running"
        - id: the-first-line-and-the-exit-code-agree-for-every-ending
          file: loom/src/commands/test/contract_tests.rs
          scenario: "commands::test::report::render over one answer per ending (built from the Answer type of the pinned block; the timed-out result has duration_ms 1000): exited 0 gives first line `Test job: exited 0` and exit 0; exited 3 gives `Test job: exited 3` and 3; a command that itself exited 124 gives `Test job: exited 124` and 124; timed out gives a first line starting `Test job: timed out after` and 124; refused gives `Test job: refused: ` with the reason and 125; cancelled gives `Test job: cancelled: ` and 125; pending gives `Test job: pending (` and 75. No ending other than exited 0 gives exit 0"
          rejects: "a report whose exit code a caller cannot tell from the command's own (124, 125 and 75 are codes a command may return), or one that exits 0 for a refusal, a timeout or a pending job"

    - id: check-concurrency
      name: "Check commands run at the same time under one ceiling, and a passed contract test is held"
      summary: "A standard stage's checks run at the same time, up to the ceiling of check commands the user sets; integration-verify's checks and a check marked exclusive run alone. The daemon no longer limits jobs to two, a wait for a slot is charged to nothing, and a continued check job no longer runs again a contract test that passed."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["verification-skeleton"]
      description: |
        Decisions D2.3, D2.4 (the ceiling is read at each slot attempt) and D2.8 of doc/plans/briefs/verification-core/common.md. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: check-concurrency").
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES. (D2.3) A check slot is a file lock under <state root>/check-slots/, counted across processes against ceilings.check_commands, which is read at each attempt. Every project command a host job runs holds one slot while it runs, taken in verify/criteria/executor.rs before the command's clock starts; a job enters the pool once, in host_verify/child.rs before its kind is dispatched, so a test job's command holds a slot too. In a standard stage's gate job the selected acceptance criteria run at the same time and their outcomes keep plan 1's grouping, each group in criterion order. In an integration-verify stage criteria run one at a time and each command holds every slot; a criterion or an after_stage check marked exclusive: true holds every slot in any stage, and so does the command of a test job whose request carries exclusive: true (TestRequest.exclusive, the skeleton's field, which only a host-side caller sets: the way a later plan runs a unit's check that needs a shared service). The job child decides it in one function, child::slot_mode(work_dir, record). A taker of every slot holds a gate lock that single takers must pass, so it cannot starve. The daemon's job-count limit (DEFAULT_SLOTS, RunnerConfig.slots) is deleted: every queued job starts. A slot wait counts against no command timeout, no recorded duration, no job deadline and no escalation hold: the job child writes slot-wait.json and the runner and the hung-session latch read it. A gate job's waited seconds are its queue wait plus the seconds at least one of its commands waited for a slot (plan 1's GateRun.waited_secs). Commands that share a tree's linked package home are serialised around its reset. (D2.8) A continued check job holds a contract test that passed: its result is kept in plan 1's results file under the key contract:<id>, with a definition digest over the contract's command, its plan definition and the freeze record; first, forced and confirming runs, --contracts jobs, trials and completions execute every contract test, and the freeze's drift check runs in every job. A contract that fails in a --contracts job drops its recorded pass and a completion whose contract check fails drops every contract's, so no later continued check prints as held what a newer run saw fail; a trial drops nothing. Reruns by name: a standard job runs them beside the whole runs, no more threads at once than the ceiling, and records them after the whole runs in criterion order, declined ones last; an integration-verify job keeps plan 1's sequential loop, a declined one at its own position.

        PUBLIC SURFACE (the contract session writes against these; all pub(crate)):
        - `crate::verify::criteria::slots`: `Pool::new(state_root: &Path, ceiling: Arc<dyn Fn() -> usize + Send + Sync>) -> Result<Pool>`, `Pool::{try_one, one, all}` (`try_one -> Result<Option<Held>>`, never sleeps), `Held` (drop releases), `SlotMode`, `WaitState`, `JobPool`, `enter_job_pool`, `hold_for_command`, `exclusive`, `scoped`, `SLOTS_DIR` = "check-slots". All `pub(crate)`.
        - `crate::host_verify::slot_wait`: `SlotWait { waited_ms: u64, waiting_since: Option<DateTime<Utc>> }`, `SLOT_WAIT_FILE`, `save_slot_wait(work_dir, kind, stage_id, job_id, &SlotWait)`, `load_slot_wait(work_dir, kind, stage_id, job_id) -> Result<Option<SlotWait>>`.
        - `crate::host_verify::child::run_job(work_dir, stage_id, job_id) -> Result<JobResult>`; `history::record_ended(work_dir, &JobRecord)` and `history::read` with plan 1's `GateRun.waited_secs`.
        - `HostJobRunner::new(work, config).with_deadline_override(d)`; `tests_runner::{shell(script: &str), state_root, queue, tick_until, running, PASS, STAGE}` (`shell` loses its second argument in this stage).
        - Fixtures: plan 1's `tests_complete_support::Fixture` (`new(StageType, 2)`, `record(kind, state)`, `head()`, `update_stage` to set `CommandConfinement::Inherit`); `tests_child_contracts::Fixture::new(tests: &[(&str, &str)], acceptance: &[&str])` with `job(contracts: bool, replacements)` and `work_dir`, `worktree`; `verify::contracts::store::write_freeze`; `verify::contracts::completion::check`.
        - `RunOrigin::Kept`; plan 1's `results::RESULTS_FILE`; the skeleton's `TruthCheck.exclusive`.
        - Preconditions every job contract names: `load_running` needs the current record `Running` with the job's id; `tree.differences` needs markers outside the worktree; on a lib test thread the user configuration is unset (user_config/mod.rs:200-214), so the ceiling is the default 4 unless the fixture's `<work_dir>/config.toml` sets `[ceilings]`.
        CONTRACT FILES and where each is declared by the derived scaffold: loom/src/host_verify/concurrency_contract_tests.rs and loom/src/host_verify/contract_hold_contract_tests.rs in loom/src/host_verify/mod.rs (worker w5 keeps both lines); loom/src/verify/criteria/slots_contract_tests.rs in loom/src/verify/criteria/mod.rs (worker w1 keeps the line). Each contract file holds only contract tests; each test function is named after its contract id with every hyphen replaced by an underscore.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | w1-slots | check-slot semaphore across processes, slot taken in the executor, observer and pool carried to criterion threads, a timeout that spares siblings; about 30 min | opus (why: a lock protocol across processes and threads whose starvation, deadlock and descriptor rules every command of the project depends on) | loom/src/verify/criteria/slots.rs, loom/src/verify/criteria/slots_tests.rs, loom/src/verify/criteria/mod.rs, loom/src/verify/criteria/executor.rs, loom/src/verify/criteria/executor_slot_tests.rs, loom/src/verify/criteria/spawn_observer.rs, loom/src/verify/criteria/escapees.rs, loom/src/verify/criteria/escapees_tests.rs, loom/src/host_verify/tests_runner_group.rs | slots API, ObserverHandle, shared_session, without_session_orphans | doc/plans/briefs/verification-core/check-concurrency/w1-slots.md |
        | w2-runner | concurrent criteria in criterion order, exclusive criteria and truth checks, duration without the wait; about 28 min | opus (why: concurrent criteria share a checkout, an observer and a result order that four callers and a frozen test read) | loom/src/verify/criteria/runner.rs, loom/src/verify/criteria/runner_parallel.rs, loom/src/verify/criteria/runner_parallel_tests.rs, loom/src/verify/criteria/runner_results.rs, loom/src/verify/criteria/config.rs, loom/src/verify/goal_backward/truths.rs | slots API (w1), with_concurrent_criteria | doc/plans/briefs/verification-core/check-concurrency/w2-runner.md |
        | w3-job | pool entered per job process, wait sink, concurrent acceptance, narrowed reruns beside whole runs, contract-hold plumbing, the line that marks a rerun by name on an unproven parser; about 30 min | agy neon (why: operator's lane choice; wires three pinned APIs into plan 1's job path without changing its classification or its recorded order) | loom/src/host_verify/child.rs, loom/src/host_verify/child_pool.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/child_results_parallel.rs, loom/src/host_verify/child_results_tests.rs, loom/src/host_verify/tests_child_concurrency.rs, loom/src/host_verify/child_rerun.rs, loom/src/host_verify/child_progress.rs, loom/src/host_verify/wait_report.rs, loom/src/host_verify/wait_report/marks_tests.rs | slots API (w1), slot_wait (w5), run_full and ContractHold (w4), check_commands_in_force (skeleton) | doc/plans/briefs/verification-core/check-concurrency/w3-job.md |
        | w4-contract-hold | D2.8: definition digest, hold rule, held outcomes, executed contract checks; about 28 min | opus (why: a held contract test must never stand for a failure or for another definition, freeze or execution identity) | loom/src/host_verify/child_contracts.rs, loom/src/host_verify/child_contracts_hold.rs, loom/src/host_verify/child_contracts_hold_tests.rs, loom/src/verify/contracts/completion.rs, loom/src/verify/contracts/completion_hold.rs, loom/src/verify/contracts/completion_hold_tests.rs, loom/src/verify/contracts/completion_report.rs, loom/src/verify/criteria/probe.rs, loom/src/host_verify/child_complete.rs | run_full, ContractHold, run_holding, ContractIdentity, ProbeRunner::identity | doc/plans/briefs/verification-core/check-concurrency/w4-contract-hold.md |
        | w5-runner-deadline | delete the job limit, slot-wait file, deadline and escalation hold without slot waits, history wait, fixtures and frozen one-line edits; about 22 min | agy neon (why: operator's lane choice) | loom/src/host_verify/slot_wait.rs, loom/src/host_verify/mod.rs, loom/src/host_verify/runner.rs, loom/src/host_verify/history.rs, loom/src/host_verify/tests_history.rs, loom/src/host_verify/tests_runner.rs, loom/src/host_verify/tests_runner_pending.rs, loom/src/host_verify/tests_runner_recovery.rs, loom/src/host_verify/runner_orphan_contract_tests.rs, loom/src/orchestrator/monitor/hung_latch.rs, loom/src/orchestrator/monitor/hung_latch_hold_tests.rs, loom/src/orchestrator/core/host_jobs_tests.rs, loom/src/orchestrator/core/inbox_drain/tests_merge_check.rs, loom/tests/host_verification_e2e.rs, loom/tests/host_verification_contracts.rs, loom/tests/host_verification_contracts/support.rs | SlotWait, save_slot_wait, load_slot_wait, WaitState (w1) | doc/plans/briefs/verification-core/check-concurrency/w5-runner-deadline.md |
        | w6-linked-home | serialise commands that share a tree's Linked Cargo home, keeping its reset; about 15 min | agy neon (why: operator's lane choice; the reset guards a home an agent of the same user can write; the lock must not open a window) | loom/src/os_confine/scratch.rs, loom/src/os_confine/scratch/linked_home.rs, loom/src/os_confine/scratch/linked_home_tests.rs | none | doc/plans/briefs/verification-core/check-concurrency/w6-linked-home.md |
        Briefs are in doc/plans/briefs/verification-core/check-concurrency/. Start the 3 native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: w3-job, w5-runner-deadline and w6-linked-home as agy units (gemini-4-neon). In that same message spawn the 3 Claude workers, w1-slots, w2-runner and w4-contract-hold, BY AGENT TYPE loom-senior-software-engineer, run_in_background, each with "Your brief: <path>. Read it in full before anything else." and no name. Wait with one background loom subagents watch covering the units and the agents (claude:<agent-id>). When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's prompt file or brief, and in every Claude worker's prompt. Before spawning: nothing to declare; new modules are declared inside files their worker owns (slots in criteria/mod.rs by w1; runner_parallel by w2; slot_wait in host_verify/mod.rs by w5; test modules by their owners), and the contract session adds the three contract-module lines (two in host_verify/mod.rs, kept by w5; one in criteria/mod.rs, kept by w1). w1 is first in that message. Pinned signatures let them start together: w2 compiles against w1; w3 against w1, w4 and w5; w5 against w1's `WaitState`; w4 and w6 stand alone. The crate compiles once w1, w3, w4 and w5 have returned; until then each worker runs `cargo check --lib` and reports errors outside its files as the other worker's. The main agent compiles with `cargo check --manifest-path loom/Cargo.toml --lib --profile test`, then runs `loom check check-concurrency --static`. Logic probe: yes (INVARIANTS line), after w1 to w4 return.

        A RERUN BY NAME ON AN UNPROVEN PARSER SAYS SO: when a narrowed rerun is recorded and the adapter's failed_tests_proven() is false (the skeleton's method; eight adapters), the outcome's summary keeps its first line and carries as its second line a note that begins with testrun::UNPROVEN_RERUN_MARK and names the adapter (child_results::rerun_note and record_by_name; Progress::acceptance_noted in child_progress.rs). Both recording functions take the run's Rerun and store it as Progress::acceptance_with_rerun does, so a rerun by name that failed again keeps its failed names and the next continued run narrows to them. The report's line for that outcome, which is all a passed check prints, gets the suffix " (rerun by name, unproven parser)" in wait_report.rs write_marks, beside " (kept)". The suffix, the history line (the skeleton's code) and the count all read CriterionFact.unproven in the job's run facts, which child_results sets with by_name; no reader searches a summary for the note, because an excerpt can quote it and a long command can crowd it out. Known: plan 1's causes lookup builds its query from a failed summary without its first line, so the note's words enter that query.

        PLAN 1'S TYPES STAY: ContractVerdict { id, failures, marker, output } and ContractCheck are not changed (plan 1 builds the verdict by literal in test files this stage does not own, one of them frozen). What the hold adds travels in this stage's HoldingCheck { check, held, identities } (verify/contracts/completion_hold.rs). A held contract result is recorded under its contract:<id> key and never reaches GateStats.criteria_held, which plan 1 counts by acceptance index.

        INVARIANTS: no more check commands of one project hold slots at once than the ceiling read when the last of them took its slot; an integration-verify command or an exclusive check runs with no other check command of the project; a held contract test never stands for a failure, a newer one in a --contracts run or a completion included, or for another definition, freeze record or execution identity; a slot wait never counts against a command's timeout, its recorded duration, its job's deadline or its session's escalation hold; one command's timeout never signals another command's processes; acceptance outcomes reach every reader in criterion order whatever order they finish in.

        INTEGRITY: expected events, each because the job limit is deleted or the spawn observer gains a bound. TI-edit on loom/src/host_verify/tests_runner.rs (`one_slot_runs_queued_jobs_one_after_the_other` replaced by `every_queued_job_starts_on_one_tick`; `shell` loses its slots argument), tests_runner_pending.rs (`a_waiting_check_becomes_current_while_every_slot_is_busy` renamed and its slot premise dropped), tests_runner_recovery.rs, runner_orphan_contract_tests.rs, loom/src/orchestrator/core/host_jobs_tests.rs, inbox_drain/tests_merge_check.rs, loom/tests/host_verification_e2e.rs, loom/tests/host_verification_contracts.rs and loom/tests/host_verification_contracts/support.rs (each loses `slots: 1,` or a slots argument); possibly loom/src/verify/criteria/escapees_tests.rs and loom/src/host_verify/tests_runner_group.rs (an observer closure that must be `Send + Sync`). TI-decl-rust and TI-assert-rust may fall by one in tests_runner.rs (one test replaced by one test with other assertions). Possible TI-ratchet: none expected; no file this stage shrinks has a row in loom/maintainability-baseline.txt as far as read (check at the stage base). Paste this paragraph into every reviewer prompt.

        MINUTES: about 110 with one review round, above the 90-minute target. Weighed and refused: the contract hold (w4) as a stage of its own. Beside this stage it cannot be: w3's edit of host_verify/child.rs calls w4's run_full and ContractHold, and w4 records through the results call w3 changes, so the two compile only together. Behind this stage it would add a fourth level to the plan and a second contract session, review and gate for one worker's files. The slot, the concurrent runner, the job wiring and the deadline rule compile together and trust one another.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn plan_checks' loom/src/host_verify/results.rs"
          description: "plan 1's hold rule is where the briefs place it"
        - command: "rg -q 'exclusive' loom/src/models/stage/checks.rs"
          description: "the skeleton's exclusive field exists"
        - command: "rg -qF 'fn check_commands_in_force' loom/src/user_config/ceilings.rs"
          description: "the project-aware ceiling resolver exists"
        - command: "rg -qF 'JobKind::Test' loom/src/host_verify/child.rs"
          description: "the skeleton's Test arm is in the job child"
        - command: "rg -qF 'SLOT_WAIT_FILE' loom/src/host_verify/slot_wait.rs"
          description: "the skeleton's slot-wait file type exists"
        - command: "rg -qF 'DEFAULT_SLOTS' loom/src/host_verify/runner.rs"
          description: "the job limit to delete is where the briefs place it"
        - command: "rg -qF 'fn failed_tests_proven' loom/src/testrun/mod.rs"
          description: "the skeleton's mark of an unproven parser is at the base"
      after_stage:
        - command: "! rg -q 'DEFAULT_SLOTS' loom/src"
          description: "the job limit is gone"
        - command: "test -f loom/src/verify/criteria/slots.rs"
          description: "the check slots exist"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::slots"
          timeout_secs: 1800
          stdout_contains: ["never_more_commands_than_the_ceiling_and_a_lowered_ceiling_applies_next ... ok", "an_all_slot_taker_is_not_starved_by_single_takers ... ok", "a_lowered_ceiling_waits_for_holders_above_it ... ok", "the_wait_clock_counts_overlapping_waits_once ... ok", "a_slot_held_by_another_process_counts_and_is_freed_when_it_dies ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::executor"
          timeout_secs: 1800
          stdout_contains: ["a_slot_wait_is_outside_the_timeout_and_the_duration ... ok", "a_command_inherits_no_slot_descriptor ... ok", "a_timeout_never_signals_a_sibling_command ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::runner"
          timeout_secs: 1800
          stdout_contains: ["standard_criteria_overlap_and_notify_in_order ... ok", "an_exclusive_criterion_runs_alone ... ok", "a_criterion_duration_excludes_its_slot_wait ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::spawn_observer"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::escapees"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward::truths"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::completion"
          timeout_secs: 1800
          stdout_contains: ["a_held_contract_runs_no_command_and_still_reports_drift ... ok", "the_definition_digest_moves_with_the_spec_the_command_and_the_freeze ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
          stdout_contains: ["standard_criteria_overlap_and_report_in_criterion_order ... ok", "integration_verify_criteria_run_alone_on_every_slot ... ok", "an_exclusive_criterion_runs_alone ... ok", "a_job_that_waited_for_slots_reports_the_wait ... ok", "slot_waits_do_not_count_against_a_job_deadline ... ok", "a_continued_check_holds_a_passed_contract_test ... ok", "a_changed_definition_or_a_completion_executes_a_held_contract_test ... ok", "every_queued_job_starts_on_one_tick ... ok", "a_slot_wait_extends_the_deadline ... ok", "a_job_waits_for_a_slot_and_writes_its_wait ... ok", "an_exclusive_check_keeps_another_jobs_commands_waiting ... ok", "an_exclusive_test_job_takes_every_slot ... ok", "a_job_of_four_criteria_reaches_the_ceiling_and_never_passes_it ... ok", "a_held_contract_and_a_held_criterion_print_the_same_shape ... ok", "a_narrowed_rerun_on_an_unproven_parser_says_so ... ok", "a_marked_outcome_prints_its_suffix ... ok", "a_failed_rerun_by_name_keeps_its_names_for_the_next_run ... ok", "a_newer_contract_failure_ends_the_hold ... ok", "a_failed_completion_drops_every_held_contract ... ok", "a_continued_integration_check_runs_in_criterion_order ... ok", "a_declined_rerun_is_recorded_after_the_narrowed_ones ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::hung_latch"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib os_confine::scratch"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration stand_in_signal_guard"
          timeout_secs: 1800
        - "! rg -n 'DEFAULT_SLOTS|slots: 1,' loom/src loom/tests"
      files:
        - "loom/src/verify/criteria/slots.rs"
        - "loom/src/verify/criteria/slots_tests.rs"
        - "loom/src/verify/criteria/slots_contract_tests.rs"
        - "loom/src/verify/criteria/mod.rs"
        - "loom/src/verify/criteria/executor.rs"
        - "loom/src/verify/criteria/executor_slot_tests.rs"
        - "loom/src/verify/criteria/spawn_observer.rs"
        - "loom/src/verify/criteria/escapees.rs"
        - "loom/src/verify/criteria/escapees_tests.rs"
        - "loom/src/host_verify/tests_runner_group.rs"
        - "loom/src/verify/criteria/runner.rs"
        - "loom/src/verify/criteria/runner_parallel.rs"
        - "loom/src/verify/criteria/runner_parallel_tests.rs"
        - "loom/src/verify/criteria/runner_results.rs"
        - "loom/src/verify/criteria/config.rs"
        - "loom/src/verify/goal_backward/truths.rs"
        - "loom/src/host_verify/child.rs"
        - "loom/src/host_verify/child_pool.rs"
        - "loom/src/host_verify/child_results.rs"
        - "loom/src/host_verify/child_results_parallel.rs"
        - "loom/src/host_verify/child_results_tests.rs"
        - "loom/src/host_verify/tests_child_concurrency.rs"
        - "loom/src/host_verify/concurrency_contract_tests.rs"
        - "loom/src/host_verify/child_complete.rs"
        - "loom/src/host_verify/child_contracts.rs"
        - "loom/src/host_verify/child_contracts_hold.rs"
        - "loom/src/host_verify/child_contracts_hold_tests.rs"
        - "loom/src/host_verify/contract_hold_contract_tests.rs"
        - "loom/src/verify/contracts/completion.rs"
        - "loom/src/verify/contracts/completion_hold.rs"
        - "loom/src/verify/contracts/completion_hold_tests.rs"
        - "loom/src/verify/contracts/completion_report.rs"
        - "loom/src/verify/criteria/probe.rs"
        - "loom/src/host_verify/slot_wait.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/runner.rs"
        - "loom/src/host_verify/history.rs"
        - "loom/src/host_verify/tests_history.rs"
        - "loom/src/host_verify/tests_runner.rs"
        - "loom/src/host_verify/tests_runner_pending.rs"
        - "loom/src/host_verify/tests_runner_recovery.rs"
        - "loom/src/host_verify/runner_orphan_contract_tests.rs"
        - "loom/src/orchestrator/monitor/hung_latch.rs"
        - "loom/src/orchestrator/monitor/hung_latch_hold_tests.rs"
        - "loom/src/orchestrator/core/host_jobs_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/tests_merge_check.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "loom/tests/host_verification_contracts.rs"
        - "loom/tests/host_verification_contracts/support.rs"
        - "loom/src/os_confine/scratch.rs"
        - "loom/src/os_confine/scratch/linked_home.rs"
        - "loom/src/os_confine/scratch/linked_home_tests.rs"
        - "loom/src/host_verify/child_rerun.rs"
        - "loom/src/host_verify/child_progress.rs"
        - "loom/src/host_verify/wait_report.rs"
        - "loom/src/host_verify/wait_report/marks_tests.rs"
      artifacts:
        - "loom/src/verify/criteria/slots.rs"
        - "loom/src/verify/criteria/runner_parallel.rs"
        - "loom/src/verify/contracts/completion_hold.rs"
        - "loom/src/host_verify/child_results_parallel.rs"
        - "loom/src/host_verify/child_contracts_hold.rs"
      reachable:
        - symbol: hold_for_command
          from: run_job
          description: "every command of a host job holds a check slot"
        - symbol: run_concurrently
          from: run_job
          description: "a standard stage's criteria run at once"
        - symbol: run_holding
          from: run_job
          description: "a continued check holds passed contract tests"
        - symbol: drop_contract_results
          from: run_job
          description: "a newer contract failure ends the hold"
        - symbol: load_slot_wait
          from: tick_host_jobs
          description: "the deadline counts out slot waits"
      wiring:
        - source: "loom/src/host_verify/child.rs"
          pattern: "enter_pool("
          literal: true
          description: "a job process enters the slot pool before its kind is dispatched"
        - source: "loom/src/verify/criteria/executor.rs"
          pattern: "hold_for_command("
          literal: true
          description: "the executor takes the slot before the command starts"
        - source: "loom/src/host_verify/history.rs"
          pattern: "load_slot_wait("
          literal: true
          description: "the gate history adds the slot wait"
        - source: "loom/src/orchestrator/monitor/hung_latch.rs"
          pattern: "load_slot_wait("
          literal: true
          description: "the escalation hold adds the slot wait"
      contracts:
        - id: standard-criteria-overlap-and-report-in-criterion-order
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "tests_complete_support::Fixture::new(StageType::Standard, 2), Inherit; criterion 0 writes up-0 in a TempDir outside the worktree, waits (at most 300 x 0.05 s, else exit 1) for up-1, then sleeps 0.5 s; criterion 1 writes up-1 and waits for up-0; run_job on a Running Check record: passed; the acceptance labels of result.criteria are [acceptance-0, acceptance-1]; the first two acceptance lines of progress.jsonl in the same order"
          rejects: "a loop that runs criteria one after another (criterion 0 times out), outcomes in finishing order"
        - id: integration-verify-criteria-run-alone-on-every-slot
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture IntegrationVerify, Inherit, two criteria each `mkdir <M>/lock || exit 1; touch <M>/up-<i>`, wait for go-<i> (bounded), `rmdir <M>/lock`; run_job on a thread; each time a criterion is up the test asserts `Pool::new(&fx.work_dir, Arc::new(|| 4))?.try_one()` is None, then writes its go file; the job passes"
          rejects: "concurrent integration-verify criteria, an integration-verify command holding one slot"
        - id: an-exclusive-criterion-runs-alone
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture Standard, Inherit; criteria 0 and 1 each create running/<i> outside the worktree, sleep 1 s and remove it, and neither waits for the other (while the exclusive criterion waits for the slots it keeps every new command out, so a criterion that waits for a neighbour would time out under a correct runner); criterion 2 is Extended with exclusive: true and lists running/ 0.3 s after it starts and again before it exits; all pass; both listings empty"
          rejects: "an ignored exclusive mark: the three start together and criterion 2 lists its neighbours"
        - id: never-more-commands-than-the-ceiling-and-a-lowered-ceiling-applies-next
          file: loom/src/verify/criteria/slots_contract_tests.rs
          scenario: "two Pool values on one state root (two processes' view), ceiling from one AtomicUsize = 2: try_one Some, Some, None; set 1; drop the holder of index 0: None; drop the other: Some; set 3: three holders, a fourth None"
          rejects: "a count per process or per job, a ceiling read once, a lowered ceiling ignored while holders above it run"
        - id: an-all-slot-taker-is-not-starved-by-single-takers
          file: loom/src/verify/criteria/slots_contract_tests.rs
          scenario: "ceiling 2; A holds one; thread B calls all(); poll (bounded) until try_one from a third Pool is None while an index is free; B has not returned; drop A: B returns; while B holds, try_one None; drop B: Some"
          rejects: "an all-taker that waits for every slot to be free at once while single takers keep taking free ones"
        - id: a-job-that-waited-for-slots-reports-the-wait
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture Standard, Inherit, one criterion `true`; the test holds Pool::all() on fx.work_dir; run_job on a thread; poll until load_slot_wait shows waiting_since; release after at least 1.5 s; the job passes; load_slot_wait: waiting_since None, waited_ms >= 1000; acceptance-0 duration_ms < 1000; the record ended (state Passed, finished_at set, started_at = queued_at) passed to history::record_ended gives a GateRun with waited_secs >= 1"
          rejects: "a wait counted into the command's duration or its timeout, a wait not reported, a job that took no slot"
        - id: slot-waits-do-not-count-against-a-job-deadline
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "runner fixture: HostJobRunner::new(work, shell(&format!(\"sleep 2; {PASS}\"))).with_deadline_override(1 s); a queued Check job; once Running, save_slot_wait with waiting_since now; tick until terminal: Passed; the same job without the file: Failed with detail \"deadline of 1 s passed\""
          rejects: "a deadline that counts slot waits, a runner that no longer ends an overdue job"
        - id: a-continued-check-holds-a-passed-contract-test
          file: loom/src/host_verify/contract_hold_contract_tests.rs
          scenario: "tests_child_contracts::Fixture::new(&[(\"a\", \"echo a >> <absolute marker outside the worktree>\")], &[\"test -f fixed\"]), Inherit; job 1 (full check): contract:a passed, marker 1 line, results.json holds key contract:a (the command writes outside the worktree, which the pass cache refuses; the hold does not depend on the pass cache); write fixed into the worktree; job 2: contract:a passed, origin Kept, summary starts \"  ✓ held: passed on \" and ends with the contract's command, the shape plan 1 gives a held criterion, marker still 1 line; a --contracts job: contract:a executed, marker 2 lines, results.json bytes unchanged"
          rejects: "a check that runs a passed contract test again after an edit, a hold in a --contracts job, a --contracts job that writes the record"
        - id: a-changed-definition-or-a-completion-executes-a-held-contract-test
          file: loom/src/host_verify/contract_hold_contract_tests.rs
          scenario: "after jobs 1 and 2 above: rewrite the freeze record with another frozen_at (write_freeze): the next check executes contract:a (marker +1); change its test to `echo b >> <marker>` (save_stage): the next check executes it (marker gains b); commit the worktree (under inherit the pass cache never holds an entry) and call verify::contracts::completion::check: it executes contract:a (marker +1)"
          rejects: "a hold that survives a changed freeze or definition, a completion that reads the record"
        - id: a-newer-contract-failure-ends-the-hold
          file: loom/src/host_verify/contract_hold_contract_tests.rs
          scenario: "tests_child_contracts::Fixture with one contract a whose command passes while a file outside the worktree says ok and appends to a marker, and one acceptance criterion that fails; job 1, a full check: contract:a passed and recorded; the outside file now says bad; job 2, a --contracts job without replacements: contract:a failed, and results.json holds no contract:a while its acceptance-0 entry is unchanged; job 3, a continued full check: contract:a is executed (marker +1), its origin is not Kept and it failed"
          rejects: "a continued check that prints a held pass for a contract the job before it saw fail, or an invalidation that drops the whole record"
        - id: an-exclusive-check-keeps-another-jobs-commands-waiting
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture Standard, Inherit, one Extended criterion with exclusive: true that writes up outside the worktree and waits (bounded) for go; run_job on a thread; once up exists, Pool::new(&fx.work_dir, Arc::new(|| 4))?.try_one() from the test, which is what a second job's command would call, is None, and is still None 0.3 s later; the test writes go; the job passes; try_one is then Some"
          rejects: "an exclusive criterion that only runs last inside its own job and takes no slot of the project, so a second job runs a check beside it"
        - id: an-exclusive-test-job-takes-every-slot
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture Standard; a Test job record saved with the skeleton's store (save_record, save_request) whose TestRequest has exclusive: true: child::slot_mode(&fx.work_dir, &record) is SlotMode::All; with exclusive: false it is SlotMode::One; a Check record of the standard stage gives One; any record of an integration-verify stage gives All; a Test record whose request file is missing gives One. Precondition: slot_mode reads the request through test_jobs::load_request and the stage through load_stage"
          rejects: "a job child that enters the pool by stage type alone, so a unit's check marked exclusive runs beside other checks"
        - id: a-job-of-four-criteria-reaches-the-ceiling-and-never-passes-it
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "Fixture Standard, Inherit, four criteria; the project's configuration sets ceilings.check_commands to 2 (written where check_commands_in_force(work_dir) reads the project value; the user configuration is redirected to an empty file so no user value applies). Each criterion creates <M>/running/<i> outside the worktree, sleeps 0.4 s, writes the number of entries of <M>/running into <M>/seen/<i>, sleeps 0.2 s and removes its own entry. run_job on a Running Check record passes; every number in seen is at most 2 and at least one is 2"
          rejects: "a runner that starts every selected criterion at once whatever the ceiling says, one that reads the ceiling once per process and misses the project value, or one that still runs criteria one at a time"
        - id: a-narrowed-rerun-on-an-unproven-parser-says-so
          file: loom/src/host_verify/concurrency_contract_tests.rs
          scenario: "child_results::rerun_note(registry::by_name(\"rspec\")) is Some of one line that starts with testrun::UNPROVEN_RERUN_MARK and contains rspec; for pytest it is None. Then child_results::record_by_name (which records every narrowed run, passed or failed) is called with a passing CriterionResult, Rerun::Whole and that note on a Fixture's Progress (its run facts saved with save_run_facts, by_name Some and unproven true), and for another index with a failing one and a Rerun that names one test: progress.rerun(index) of the failing one equals the Rerun given, with the note and without it; each recorded outcome's summary has the first line progress.acceptance writes for the same result, and the note as its second line; with no note the summary is what progress.acceptance gives. Then the report text for a job result holding the passed outcome (the host_verify::wait_report entry plan 1's report tests call) has the line `✓ acceptance-<i> (rerun by name, unproven parser)`, and with unproven false in the facts the line without the suffix, although the summary quotes the mark; an outcome whose first summary line fills the summary's cap keeps the suffix. Precondition: Progress and the report are driven as plan 1's child and report tests drive them"
          rejects: "a mark that exists only in a doc comment or in a summary no passed check ever prints, a note that replaces the line naming the criterion and its command, a note computed and then dropped before the outcome is recorded, a failed narrowed run whose test names are lost so the next continued run reruns the whole command, or a mark on every rerun by name"

    - id: check-settings
      name: "The check ceiling shows what it cost in waiting"
      summary: "Beside the ceiling of check commands, loom config, the settings screen and the web settings dialog each show how long gate jobs waited for a slot over the last 20 finished plans of the project, so the user can find the right level for the machine and the project."
      stage_type: standard
      skills: ["loom-rust", "loom-react", "loom-typescript", "loom-frontend-design"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["verification-skeleton"]
      description: |
        Decision D2.4 of doc/plans/briefs/verification-core/common.md (the display half: the key itself is registered by stage verification-skeleton). Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: check-settings").
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker, codex and agy brief.
        Design language to keep: the tokens of web/src/index.css and the help-text look of the settings styles, with the reference components SingleRowTr (web/src/components/settings-lanes.tsx) and SettingsCardHeader (web/src/components/settings-cards.tsx); for the terminal screen loom/src/commands/config/tui/theme.rs and render/inspector.rs. The design brief is the block "Design brief" of the four worker briefs. Rendered output is checked in jsdom at both layouts and in ratatui frames.

        WHAT CHANGES. Beside the key ceilings.check_commands each setting surface shows the seconds gate jobs waited for a slot in recent runs: the sum of GateStats.wait_secs and of GateStats.runs over the stages of the 20 newest finished plans of this project in the user's statistics archive. A stage whose record holds no run classes (GateStats::has_run_classes() false: a record from before plan 1, which stays readable by the operator's decision of 2026-12-20) adds nothing to either sum; the line says how many of the plans recorded no waits, and says only that when none of them did, so a zero nobody measured is never shown as a wait of zero. One function builds the line, plan_stats::waits::figure_line(key, home, project), with one match arm per key (plan 4 adds arms), and one wrapper, figure_for(key, workspace), finds the home and the project name for a caller. loom config --list prints it as a trailing column on a row that has a figure (loom config -k stays the bare value); the settings screen that bare loom config opens shows it in the inspector, computed once at screen start; the web entry carries it as ConfigEntry.figure beside note, the schema keeps it and the dialog renders it under the help text in the table and in the card layout. The section gets its title and caption in the web model.

        PUBLIC SURFACE (the contract session writes against these): doc/plans/briefs/verification-core/check-settings/contract-surface.md holds it in full. In short: crate::plan_stats::waits::{figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String>, figure_for(key: &str, workspace: Option<&Workspace>) -> Option<String>, project_of_workspace}; commands::config::list(); ConfigState::load_from(base) with render::draw; config_api::payload(base); the dialog through the test kit and configResponseSchema.parse; the helper seed_plan(home, project, ordinal, wait_secs, gate_jobs) defined in the contract file loom/src/plan_stats/waits/contract_tests.rs. Contract module declarations, each in a file this stage owns: loom/src/plan_stats/waits.rs, loom/src/commands/config/mod.rs, loom/src/commands/config/tui/mod.rs, loom/src/commands/status/web/config_api.rs; the web contract needs none. Each Rust test function is named after its contract id with every hyphen replaced by an underscore.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | w1-waits | the figure function, its project resolver and wrapper, unit tests (about 15 min) | codex sol (why: operator's lane choice) | loom/src/plan_stats/waits.rs, loom/src/plan_stats/waits/tests.rs | pinned signatures of figure_line, figure_for, project_of_workspace | doc/plans/briefs/verification-core/check-settings/w1-waits.md |
        | w2-config-screens | loom config --list column, settings screen row field, inspector panel and strip, their tests (about 25 min) | codex sol (why: operator's lane choice) | loom/src/commands/config/mod.rs, loom/src/commands/config/tests.rs, loom/src/commands/config/tui/state/mod.rs, loom/src/commands/config/tui/state/row.rs, loom/src/commands/config/tui/render/inspector.rs, loom/src/commands/config/tui/render/mod.rs, loom/src/commands/config/tui/tests/rendering.rs | figure_for (w1), seed_plan (contract helper) | doc/plans/briefs/verification-core/check-settings/w2-config-screens.md |
        | w3-web-wire | ConfigEntry.figure, entries wiring, fixture entry, two stale section lists, tests (about 15 min) | agy neon (why: operator's lane choice) | loom/src/commands/status/web/config_api/wire.rs, loom/src/commands/status/web/config_api/entries.rs, loom/src/commands/status/web/config_api/tests.rs, web/src/api/fixtures/config.json | figure_for (w1), seed_plan | doc/plans/briefs/verification-core/check-settings/w3-web-wire.md |
        | w4-web-ui | zod field, figure in table and cards, section title and caption, tests (about 20 min) | agy neon (why: operator's lane choice) | web/src/api/config.ts, web/src/components/settings-lanes.tsx, web/src/components/settings-cards.tsx, web/src/components/settings-model.ts, web/src/components/settings-model.test.ts, web/src/components/settings-figure.test.tsx | the ConfigEntry wire field name figure | doc/plans/briefs/verification-core/check-settings/w4-web-ui.md |
        Briefs are in doc/plans/briefs/verification-core/check-settings/. Before starting w4-web-ui, the main agent writes the design brief, copies the w4 brief with that design brief appended to a file under the worktree's scratch directory, and hands the unit that path. Start all 4 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: w1-waits and w2-config-screens as codex units (gpt-6.2-sol); w3-web-wire and w4-web-ui as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's prompt file or brief. w2 and w3 compile against the skeleton's stubs and their tests pass once w1 returns; w4 depends on nothing in the Rust tree. Territories are disjoint; workers never spawn subagents. When the last worker returns, check git status --short for edits outside the files, run cargo check --manifest-path loom/Cargo.toml --lib --profile test, then loom check check-settings --static.

        INTEGRITY: Expected events: TI-edit on `loom/src/commands/status/web/config_api/tests.rs` (two section lists gain `"ceilings"`, only if the base lists four) and on `web/src/components/settings-model.test.ts` (the six-section list becomes seven, only if the base lists six); `web/src/api/fixtures/config.json` gains one field on one entry. No test is deleted; no frozen contract file changes. Possible TI-ratchet: none (the baseline has no row for a file this stage edits, checked at 3d7d3271f). Paste into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'replaced by stage check-settings' loom/src/plan_stats/waits.rs"
          description: "the skeleton's stub of the figure function is at the base"
        - command: "rg -qF 'ceilings.check_commands' loom/src/user_config/keys.rs"
          description: "the key this stage shows a figure beside is registered at the base"
        - command: "rg -q 'wait_secs' loom/src/plan_stats/record.rs"
          description: "plan 1's wait counter is in the gate statistics"
        - command: "rg -qF 'fn has_run_classes' loom/src/plan_stats"
          description: "plan 1's test for a record without run classes exists"
        - command: "rg -qF 'OLDEST_READABLE_VERSION' loom/src/plan_stats/record.rs"
          description: "plan 1's readers accept version 1 statistics records"
      after_stage:
        - command: "! rg -q 'replaced by stage check-settings' loom/src/plan_stats/waits.rs"
          description: "the figure function is no longer a stub"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::waits"
          timeout_secs: 1200
          stdout_contains: ["a_key_without_a_figure_gives_none ... ok", "no_finished_plan_of_the_project_says_so ... ok", "the_line_states_the_wait_the_jobs_and_the_plans_counted ... ok", "figure_counts_the_newest_twenty_plans_of_the_project ... ok", "a_planted_wait_cannot_overflow_the_sum ... ok", "a_record_without_run_classes_is_not_a_measured_zero ... ok", "a_stage_without_run_classes_adds_no_jobs_and_no_wait ... ok", "an_archived_record_from_before_plan_1_counts_as_unrecorded ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::config::"
          timeout_secs: 1200
          stdout_contains: ["list_pads_the_origin_only_on_a_figure_row ... ok", "print_key_stays_the_bare_value_for_a_figure_key ... ok", "the_panel_shows_a_keys_waiting_figure ... ok", "the_strip_grows_for_a_figure_and_shows_it_whole ... ok", "list_shows_the_waiting_figure ... ok", "inspector_shows_the_waiting_figure ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
          timeout_secs: 1200
          stdout_contains: ["the_waiting_figure_rides_on_its_key_only ... ok", "web_entry_carries_the_waiting_figure ... ok", "the_config_fixture_matches_a_real_payload ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "bun run --cwd web test src/components/settings-figure.test.tsx src/components/settings-figure.contract.test.tsx src/components/settings-model.test.ts src/components/settings-note.contract.test.tsx src/components/settings-dialog.test.tsx src/components/settings-cards.test.tsx"
          timeout_secs: 600
        - command: "bun run --cwd web typecheck"
          timeout_secs: 600
        - command: "bun run --cwd web lint"
          timeout_secs: 600
        - command: "bun run --cwd web format:check"
          timeout_secs: 600
      files:
        - "loom/src/plan_stats/waits.rs"
        - "loom/src/plan_stats/waits/tests.rs"
        - "loom/src/plan_stats/waits/contract_tests.rs"
        - "loom/src/commands/config/mod.rs"
        - "loom/src/commands/config/tests.rs"
        - "loom/src/commands/config/figure_contract_tests.rs"
        - "loom/src/commands/config/tui/mod.rs"
        - "loom/src/commands/config/tui/figure_contract_tests.rs"
        - "loom/src/commands/config/tui/state/mod.rs"
        - "loom/src/commands/config/tui/state/row.rs"
        - "loom/src/commands/config/tui/render/inspector.rs"
        - "loom/src/commands/config/tui/render/mod.rs"
        - "loom/src/commands/config/tui/tests/rendering.rs"
        - "loom/src/commands/status/web/config_api.rs"
        - "loom/src/commands/status/web/config_api/wire.rs"
        - "loom/src/commands/status/web/config_api/entries.rs"
        - "loom/src/commands/status/web/config_api/tests.rs"
        - "loom/src/commands/status/web/config_api/figure_contract_tests.rs"
        - "web/src/api/config.ts"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-lanes.tsx"
        - "web/src/components/settings-cards.tsx"
        - "web/src/components/settings-model.ts"
        - "web/src/components/settings-model.test.ts"
        - "web/src/components/settings-figure.test.tsx"
        - "web/src/components/settings-figure.contract.test.tsx"
      artifacts:
        - "loom/src/plan_stats/waits.rs"
        - "web/src/components/settings-figure.test.tsx"
      reachable:
        - symbol: figure_for
          from: serve_get
          description: "the web payload computes each entry's figure"
        - symbol: figure_for
          from: load_from
          description: "the settings screen computes each row's figure at start"
      wiring:
        - source: "loom/src/commands/config/mod.rs"
          pattern: "waits::figure_for("
          literal: true
          description: "loom config --list prints the figure"
        - source: "loom/src/commands/status/web/config_api/entries.rs"
          pattern: "waits::figure_for("
          literal: true
          description: "the web entry carries the figure"
        - source: "web/src/api/config.ts"
          pattern: "figure: z.string().optional()"
          literal: true
          description: "the schema keeps the figure"
        - source: "web/src/components/settings-lanes.tsx"
          pattern: "entry.figure"
          literal: true
          description: "the table renders the figure"
        - source: "web/src/components/settings-cards.tsx"
          pattern: "entry.figure"
          literal: true
          description: "the cards render the figure"
      contracts:
        - id: list-shows-the-waiting-figure
          file: loom/src/commands/config/figure_contract_tests.rs
          scenario: "Serial. `redirect_user_config(tmp/config.toml)` (home = tmp); a `TestRepo` with `.loom/work/config.toml` (list reads the git top level; no `.loom/work` means no workspace and no figure); `CwdGuard::enter(repo)`; `seed_plan` three plans of `project_name(repo)` (waits 100, 200, 12; jobs 5, 6, 7); `list()` row `ceilings.check_commands` ends with `gate jobs waited 312 s for a slot over 18 jobs in the last 3 plans of project <name>`, its value field is 4, the `update.check` row has no `waited`, `print_key(\"ceilings.check_commands\")` is `\"4\\n\"`"
          rejects: "a list that prints no figure, one on every row, one for the wrong project, or a -k that appends the figure"
        - id: inspector-shows-the-waiting-figure
          file: loom/src/commands/config/tui/figure_contract_tests.rs
          scenario: "`redirect_user_config(base/user-config.toml)`; `WorkDir::new(base).initialize()` (load_from needs `.loom/work`); the same three plans seeded for `project_name(base)`; load, focus the key; 160x30 frame has a row containing `waited 312 s`; 100x24 frame has a row with the whole line; focusing `update.check` shows no `waited`"
          rejects: "an inspector that omits the figure, one drawn only in the panel, one computed per frame for every row, or a strip that cuts it"
        - id: web-entry-carries-the-waiting-figure
          file: loom/src/commands/status/web/config_api/figure_contract_tests.rs
          scenario: "redirect, `WorkDir::new(base).initialize()`, same seeding; `payload(base)` parsed as `serde_json::Value`: entry `ceilings.check_commands` has a string `figure` equal to the line, no other entry has the key; a second tree without `.loom/work` has no `figure` anywhere"
          rejects: "a wire type that skips the field, one attached to every entry, one computed for a tree with no workspace"
        - id: dialog-renders-the-figure
          file: web/src/components/settings-figure.contract.test.tsx
          runner: vitest
          cwd: "web"
          scenario: "snapshot from settings-kit plus entry `ceilings.check_commands` with a `figure`, passed through `configResponseSchema.parse`; table width: `.settings-figure` text equals it inside `td.settings-key`; `matchMedia` at `(max-width: 699px)`: inside `.settings-card-h`; an entry without figure renders none"
          rejects: "a zod schema that strips `figure` (as the note contract guards), a render in one layout only"
        - id: figure-counts-the-newest-twenty-plans-of-the-project
          file: loom/src/plan_stats/waits/contract_tests.rs
          scenario: "tmp home; 25 plans of \"alpha\" (ordinal k, wait k, 1 job: 1..25) and 5 newer plans of \"beta\" (wait 1000); `figure_line(\"ceilings.check_commands\", home, Some(\"alpha\"))` is `gate jobs waited 310 s for a slot over 20 jobs in the last 20 plans of project alpha` (sum of k=6..25)"
          rejects: "a sum over all 25 (325), over the oldest 20 (210), or over the 20 newest archive files whatever their project (270)"
        - id: a-planted-wait-cannot-overflow-the-sum
          file: loom/src/plan_stats/waits/contract_tests.rs
          scenario: "three plans of one project published with `wait_secs` = `i64::MAX`, -5 and 7; the line reads `9007199254740991 s` over 3 jobs in the last 3 plans"
          rejects: "an `i64` sum that panics or wraps, a negative wait that lowers the total, a figure past 2^53"
        - id: a-record-without-run-classes-is-not-a-measured-zero
          file: loom/src/plan_stats/waits/contract_tests.rs
          scenario: "tmp home; two plans of \"alpha\" seeded with seed_plan (waits 100 and 100, 5 jobs each) and one newer plan seeded with seed_plan_without_run_classes (9 jobs): figure_line reads `gate jobs waited 200 s for a slot over 10 jobs in the last 3 plans of project alpha (1 of them recorded no waits)`; a second home holding only two plans without run classes reads `the last 2 plans of project alpha recorded no waits for a slot`. Precondition: GateStats::has_run_classes() is false for the second helper (runs > 0, every runs_* counter 0) and true for the first. A third home holds one archive file written as JSON text of a version 1 record, as the archives from before plan 1 hold it (schema_version 1, a working block without the agy series, gate statistics with runs 4 and \"criteria_kept\": 3 and none of the twelve counters; file stem equal to its plan_id; precondition: plan 1's readers accept version 1): the line reads `the last plan of project alpha recorded no waits for a slot`, so the whole record went through the reader"
          rejects: "a figure that adds the 9 jobs or shows `0 s` for plans that never recorded a wait, or one that drops such plans from the count without saying so"

    - id: stats-export
      name: "A statistics export of numbers and closed-set labels"
      summary: "One command writes a file from the statistics of finished plans that a user may choose to send: counts, durations and labels from fixed lists, with no plan, stage or project name, path, command or time of day. The record gains the review rounds per stage and the detected languages per plan."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["verification-skeleton"]
      description: |
        Decision D2.6 of doc/plans/briefs/verification-core/common.md, with the operator's field decision of 2026-12-20. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: stats-export").
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES. loom stats export --out <file> writes one JSON file from the user's archive of finished plans, every project: the loom version of the exporting binary as numbers, the operating system family, the ceilings in force, and per plan its stage counts by type, its wall and execution seconds, the languages loom detected and the workers by lane and tier; per stage its type, its status, the seconds per phase, the gate counters plan 1 records and the review rounds. Every string in the file is a member of a closed set compiled into the binary (operating system family, language, stage type, stage status, lane, tier), with the member other for a value outside its set; no plan id, name, project, stage id or name, label, model name or absolute time is written, and plans are ordered by their own numbers. The command refuses to replace a file and loom sends nothing. An archive file the reader refuses (damaged, over the size bound, a schema version the reader does not accept) is skipped and counted in archive.skipped; it never fails the export. Records of schema version 1 and 2 are both read after plan 1 (operator decisions of 2026-12-20); a version 1 record has no agy series and none of the later counters, and nothing of the working series is exported. The export's format_version numbers its own format and no record's schema version is written. A record from before plan 1 parses: its stages export their gate counters without the object classes, which holds the twelve counters plan 1 added and is present only when GateStats::has_run_classes() is true, so a counter nobody recorded is never written as 0. The skeleton's counter GateStats.reruns_unproven (reruns by name that rested on an unproven parser; Option, None when not recorded) is exported in classes the same way: absent when None. The statistics record gains two optional fields with a serde default, skipped when absent, and its schema version does not change: StageStats.review_rounds: Option<u32> (the well-formed rounds of the stage, read from the review store when the plan finishes) and PlanStatsRecord.languages: Option<Vec<String>> (language ids from loom's project detection on the project root the build step already holds). A record written before the change exports with those fields absent.

        PUBLIC SURFACE (the contract session writes against these):
        - loom/src/plan_stats/export.rs: pub fn export_stats(out: &Path) -> anyhow::Result<()>; fn export_from(home: &Path, out: &Path, exporter: Exporter) -> anyhow::Result<ExportArchive> (private; the contract module is its child and sees it).
        - loom/src/plan_stats/export/types.rs: StatsExport { format_version, exporter, archive, plans }, Exporter { loom_version, os, ceilings }, ExportArchive { plans, skipped, truncated }, ExportPlan { wall_secs, execution_secs, stage_counts, stages, workers, languages: Option<Vec<ExportLanguage>> }, ExportStage { stage_type, status, execution_secs, phase_secs, review_rounds: Option<u64>, gates: Option<ExportGates> }, and the enums OsFamily, ExportStageType, ExportStageStatus, ExportLane, ExportTier, ExportLanguage, each with the member other. The full tree is in the briefs of w4 and w5.
        - loom/src/plan_stats/record.rs: StageStats.review_rounds: Option<u32>; PlanStatsRecord.languages: Option<Vec<String>>; SCHEMA_VERSION unchanged. loom/src/plan_stats/build.rs: pub fn build(work_dir: &Path) -> Result<PlanStatsRecord>; finish_plan writes the record.
        - CLI: loom stats export --out <file> prints "Wrote <n> plan(s) to <file>" and a last line saying what the file holds and that loom sends nothing; it exits non-zero when the file exists.
        - Contract files and their declarations, each in a file this stage owns: loom/src/plan_stats/export/contract_tests.rs by the plain line mod contract_tests; in export.rs; loom/src/plan_stats/build/contract_tests.rs by the plain line mod contract_tests; in build.rs; loom/tests/stats_export_contracts.rs is an integration target that drives the built binary. Each test function is named after its contract id with every hyphen replaced by an underscore.

        FOUNDATION, by the main agent before spawning: in record.rs add review_rounds: Option<u32> to StageStats (after tokens) and languages: Option<Vec<String>> to PlanStatsRecord (after models), both with #[serde(default, skip_serializing_if = "Option::is_none")]; in build.rs write None in both literals; in export.rs keep the skeleton's stub and declare mod types; mod convert; mod write; with a one-line doc file for each under loom/src/plan_stats/export/. The library then compiles.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | w1-record | two optional fields, build fill (review store, project languages), sanitize cap, plan_stats tests, two one-line frozen edits; est. 30 min | agy neon (why: operator's lane choice) | loom/src/plan_stats/record.rs, loom/src/plan_stats/build.rs, loom/src/plan_stats/sanitize.rs, loom/src/plan_stats/tests.rs, loom/src/plan_stats/tests_files.rs, loom/src/plan_stats/tests_working.rs, loom/src/plan_stats/contract_tests.rs, loom/src/plan_stats/agy_contract_tests.rs | pinned example values | doc/plans/briefs/verification-core/stats-export/w1-record.md |
        | w2-fixtures | field names in the struct literals of other modules; est. 10 min | codex sol (why: operator's lane choice) | loom/src/daemon/wire_plan_stats_tests.rs, loom/src/commands/status/ui/tui/plan_overview_tests.rs, loom/src/commands/status/web/model_tests_plan_stats.rs | pinned example values | doc/plans/briefs/verification-core/stats-export/w2-fixtures.md |
        | w3-web | optional schema keys, fixture, sample record, schema tests; est. 15 min | agy neon (why: operator's lane choice) | web/src/api/schema.ts, web/src/api/fixtures/plan-stats-snapshot.json, web/src/components/plan-overview/sample-record.ts, web/src/components/plan-overview/plan-stats-schema.test.ts | pinned example values | doc/plans/briefs/verification-core/stats-export/w3-web.md |
        | w4-export-model | export types (six enums), closed sets, conversion, tests; est. 30 min | codex sol (why: operator's lane choice; it is the boundary that decides which strings leave the machine; a free-text field or a copied model name or language leaks private names) | loom/src/plan_stats/export/types.rs, loom/src/plan_stats/export/types_tests.rs, loom/src/plan_stats/export/convert.rs, loom/src/plan_stats/export/convert_tests.rs | type tree and convert signatures pinned in both briefs | doc/plans/briefs/verification-core/stats-export/w4-export-model.md |
        | w5-export-command | export_stats, ordering, create-new write, summary, sentinel tests; est. 30 min | codex sol (why: operator's lane choice) | loom/src/plan_stats/export.rs, loom/src/plan_stats/export/write.rs, loom/src/plan_stats/export/tests.rs | same type tree; skeleton stub | doc/plans/briefs/verification-core/stats-export/w5-export-command.md |
        Briefs are in doc/plans/briefs/verification-core/stats-export/. Start all 5 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: w2-fixtures, w4-export-model and w5-export-command as codex units (gpt-6.2-sol); w1-record and w3-web as agy units (gemini-4-neon). Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract files read-only in every unit's prompt file or brief. The test build is red until w1 and w2 return; w4 and w5 check with cargo check --lib and run their tests after that. Territories are disjoint; workers never spawn subagents. When the last worker returns, check git status --short for edits outside the files, run cargo check --manifest-path loom/Cargo.toml --lib --profile test, then loom check stats-export --static.

        INVARIANTS: no string leaves the machine unless it is a member of a closed set compiled into the binary; a value outside its set is written as other; a field that was not recorded is absent, never zero or empty; the export never replaces a file and follows no link at its output path.

        INTEGRITY: Expected events: TI-edit on loom/src/plan_stats/contract_tests.rs and loom/src/plan_stats/agy_contract_tests.rs, one line each (the record() literal names the new field languages: None). No assertion is added, removed or weakened. Possible TI-ratchet: none (check loom/maintainability-baseline.txt at the stage base). Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF \"mod export;\" loom/src/plan_stats/mod.rs"
          description: "the skeleton declared the export module"
        - command: "rg -qF \"replaced by stage stats-export\" loom/src/plan_stats/export.rs"
          description: "the skeleton's stub of the export is at the base"
        - command: "rg -q ceiling_check_commands loom/src/user_config"
          description: "the ceiling the export reads is registered"
        - command: "rg -q runs_first loom/src/plan_stats/record.rs"
          description: "plan 1's gate counters are in the record"
        - command: "rg -qF \"pub fn discover\" loom/src/skills/project.rs"
          description: "project detection is where the briefs place it"
        - command: "rg -qF 'fn has_run_classes' loom/src/plan_stats"
          description: "plan 1's test for a record without run classes exists"
        - command: "rg -qF 'OLDEST_READABLE_VERSION' loom/src/plan_stats/record.rs"
          description: "plan 1's readers accept version 1 statistics records"
      after_stage:
        - command: "! rg -q \"replaced by stage stats-export\" loom/src"
          description: "the export is no longer a stub"
        - command: "rg -q \"review_rounds: Option<u32>\" loom/src/plan_stats/record.rs"
          description: "the review rounds field is optional"
        - command: "rg -q \"languages: Option<Vec<String>>\" loom/src/plan_stats/record.rs"
          description: "the languages field is optional"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats"
          timeout_secs: 1800
          stdout_contains: ["export_holds_no_record_string ... ok", "export_strings_are_closed_set_members ... ok", "export_never_overwrites ... ok", "export_counts_what_it_cannot_read ... ok", "export_leaves_unrecorded_fields_absent ... ok", "review_rounds_written_at_plan_finish ... ok", "review_rounds_store_failure_does_not_fail_finish ... ok", "languages_written_at_plan_finish ... ok", "gates_without_run_classes_leave_the_class_counters_out ... ok", "an_archived_record_from_before_plan_1_is_exported_without_classes ... ok", "an_unrecorded_unproven_counter_stays_absent ... ok", "unknown_names_map_to_other ... ok", "a_plan_serialises_only_closed_strings ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib global_stats"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_overview"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib statistics"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test stats_export_contracts"
          timeout_secs: 1800
          stdout_contains: ["stats_export_command_wired ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "bun run --cwd web test src/components/plan-overview src/api"
          timeout_secs: 600
        - command: "bun run --cwd web typecheck"
          timeout_secs: 600
        - command: "bun run --cwd web lint"
          timeout_secs: 600
        - command: "bun run --cwd web format:check"
          timeout_secs: 600
        - "! rg -nP '^(?!\\s*//).*\\b(String|PathBuf|HashMap|BTreeMap)\\b' loom/src/plan_stats/export/types.rs"
      files:
        - "loom/src/plan_stats/record.rs"
        - "loom/src/plan_stats/build.rs"
        - "loom/src/plan_stats/build/contract_tests.rs"
        - "loom/src/plan_stats/sanitize.rs"
        - "loom/src/plan_stats/tests.rs"
        - "loom/src/plan_stats/tests_files.rs"
        - "loom/src/plan_stats/tests_working.rs"
        - "loom/src/plan_stats/contract_tests.rs"
        - "loom/src/plan_stats/agy_contract_tests.rs"
        - "loom/src/plan_stats/export.rs"
        - "loom/src/plan_stats/export/types.rs"
        - "loom/src/plan_stats/export/types_tests.rs"
        - "loom/src/plan_stats/export/convert.rs"
        - "loom/src/plan_stats/export/convert_tests.rs"
        - "loom/src/plan_stats/export/write.rs"
        - "loom/src/plan_stats/export/tests.rs"
        - "loom/src/plan_stats/export/contract_tests.rs"
        - "loom/tests/stats_export_contracts.rs"
        - "loom/src/daemon/wire_plan_stats_tests.rs"
        - "loom/src/commands/status/ui/tui/plan_overview_tests.rs"
        - "loom/src/commands/status/web/model_tests_plan_stats.rs"
        - "web/src/api/schema.ts"
        - "web/src/api/fixtures/plan-stats-snapshot.json"
        - "web/src/components/plan-overview/sample-record.ts"
        - "web/src/components/plan-overview/plan-stats-schema.test.ts"
      artifacts:
        - "loom/src/plan_stats/export/types.rs"
        - "loom/src/plan_stats/export/convert.rs"
        - "loom/src/plan_stats/export/write.rs"
      wiring:
        - source: "loom/src/plan_stats/export.rs"
          pattern: "convert::plan"
          literal: true
          description: "the export converts each record through the closed-set types"
        - source: "loom/src/plan_stats/export.rs"
          pattern: "write_export"
          literal: true
          description: "the export writes through the create-new writer"
        - source: "loom/src/plan_stats/build.rs"
          pattern: "review_round_counts"
          literal: true
          description: "the record build reads the review rounds"
        - source: "loom/src/plan_stats/build.rs"
          pattern: "project_languages"
          literal: true
          description: "the record build reads the detected languages"
      contracts:
        - id: export-holds-no-record-string
          file: loom/src/plan_stats/export/contract_tests.rs
          scenario: "temp loom home; two records built at the current SCHEMA_VERSION and serialised to JSON; the test then walks each JSON value and replaces EVERY string value by a distinct sentinel (SENTINEL-<n>), keeping a replacement only where the archive reader still returns the record: write the record alone into a probe home under the stem equal to its plan id and require scan_archive to give it back (a timestamp, a stage type, a stage status and a model row's lane keep their text, because plan_stats/sanitize.rs, has_known_names, refuses a record that holds an unknown one; each kept string is listed by the test with its JSON path, and the kept set is exactly those four kinds); so a string field a later plan adds is covered without anyone naming it. Among the replaced values there must be at least: the plan id and name, the project, a stage id and name, a stage model and effort, a model row name and effort, a gate label, a language. The file stem is set to the sentinel plan id (the reader requires stem == plan_id). out absent in an empty temp dir; export_from with a fixed Exporter; the bytes hold no sentinel, no kept timestamp text and no plan id; the sentinel language is written as other; format_version 1, archive.plans 2. No sentinel is planted in a stage type, a stage status or a lane: the reader refuses such a record before the export sees it, and worker w4's named tests prove the conversion of an unknown one"
          rejects: "any copied record string, a file stem, an absolute time, a copied language; and a fixture that lists the fields it seeds, which a field added later escapes"
        - id: export-strings-are-closed-set-members
          file: loom/src/plan_stats/export/contract_tests.rs
          scenario: "same archive plus a model row named SENTINEL-model-sonnet under lane claude; every JSON string is in the union of the six lists; that tier is sonnet; an unknown model name gives other; a language outside the 15 gives other once"
          rejects: "a free String field, a copied name"
        - id: export-never-overwrites
          file: loom/src/plan_stats/export/contract_tests.rs
          scenario: "out is a regular file holding keep; then out is a dangling symlink; export_from errors naming the path; bytes unchanged; link target not created"
          rejects: "truncation, following a link"
        - id: export-counts-what-it-cannot-read
          file: loom/src/plan_stats/export/contract_tests.rs
          scenario: "home holds one current record, one record of SCHEMA_VERSION + 1, one corrupt file; archive.plans 1, skipped 2 (stands in for the old \"another version is skipped\" case: only another version or a damaged file is skipped now)"
          rejects: "silent dropping, counting a foreign version"
        - id: export-leaves-unrecorded-fields-absent
          file: loom/src/plan_stats/export/contract_tests.rs
          scenario: "one record of the current version whose JSON has no review_rounds and no languages; exported (plans 1); the stage object has no review_rounds key and the plan has no languages key; a second record with review_rounds 0 and languages [] exports 0 and an empty list; a third record as the archives from before plan 1 hold it, seeded as JSON text: schema_version 1, a working block with the series main, subagent and codex and no agy, a stage whose gate statistics have runs 3, the retired key criteria_kept and none of the run-class counters: it is exported (archive.skipped stays 0), its gates object has runs 3 and no classes key. Precondition: plan 1's record reader and the archive reader accept version 1 (operator decision of 2026-12-20); publish writes the current shape, so this record is written as a file; a fourth record seeded as JSON text as plan 1's binary writes it (the twelve counters present, runs 2, runs_first 2, wait_secs 7, no criteria_kept): its gates object has classes with wait_secs 7. Both JSON records go through the archive reader (scan_archive), never through a typed literal"
          rejects: "writing 0 or [] for not recorded, writing the run-class counters as 0 for a record that never recorded them, dropping the record"
        - id: review-rounds-written-at-plan-finish
          file: loom/src/plan_stats/build/contract_tests.rs
          scenario: "work dir with the [plan] table, stages alpha and beta completed, redirect_user_config home; alpha has rounds 1 (unscoped), 2 (scoped), 3 (malformed), beta no store; finish_plan; read_current: alpha Some(2), beta Some(0), schema_version unchanged"
          rejects: "counting malformed rounds, counting only unscoped, another stage's rounds"
        - id: review-rounds-store-failure-does-not-fail-finish
          file: loom/src/plan_stats/build/contract_tests.rs
          scenario: "same fixture, alpha round-1.json holds not-json; finish_plan is Ok; alpha None, beta Some(0)"
          rejects: "failing the archive on a bad store, writing 0 for unknown"
        - id: languages-written-at-plan-finish
          file: loom/src/plan_stats/build/contract_tests.rs
          scenario: "project root (bounded so discovery stays inside it) holding Cargo.toml and go.mod, plus a Dockerfile; finish_plan; read_current languages is [golang, rust]; a second fixture with an empty root gives Some([])"
          rejects: "docker listed as a language, None for an empty project, command text in the record"
        - id: stats-export-command-wired
          file: loom/tests/stats_export_contracts.rs
          scenario: "built binary, cleared env, HOME and LOOM_HOME in a temp dir, one record seeded as JSON at the current version with a private-looking language; loom stats export --out <new>: exit 0, stdout names 1 plan and that nothing is sent, file holds no sentinel and has other; again: nonzero exit, stderr says already exists; no --out: parse error"
          rejects: "an unwired command, a silent overwrite"

    - id: doctrine
      name: "The text that says how checks, worker tests and review now work"
      summary: "Rewrites every instruction this plan makes false: workers run their tests with loom test, a fix is reviewed by a round over the files it changed, checks of a stage run at the same time unless marked exclusive, and the README gains the check ceiling, the statistics export and the read-only control directories."
      stage_type: standard
      skills: ["loom-rust", "loom-technical-writing"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["review-coverage", "worker-tests", "check-concurrency", "check-settings", "stats-export"]
      dependency_why:
        worker-tests: "Its text quotes the report lines, refusals and exit codes of loom test; through that stage it also stands behind gate-boundary, whose read-only control directories it describes and whose deletion of the guard frees the pin tests it edits."
        check-concurrency: "Its text states what exclusive: true does, that criteria of a stage run at once and that a slot wait counts against no timeout, behaviour that stage builds."
        check-settings: "Its README rows quote the waiting-figure line that stage prints on the three setting surfaces."
        stats-export: "Its README paragraph quotes the command and its summary line, and its command test resolves loom stats export in that build."
      description: |
        Rule 2 of doc/plans/briefs/verification-core/common.md: this stage owns every doctrine text the plan makes false or has to teach. Read common.md, then this stage's section of the plan (doc/plans/, by heading "Stage: doctrine").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. Text only, by sentinel: each brief lists the phrases to find with rg -F and what replaces every hit, because plan 1's doctrine stage rewrote these files first. (A) A worker runs the tests of the code it wrote with loom test -- <command>: the preamble block that starts "Run the tests for the code YOU wrote" and its copies (the stable prefix block, the native unit prompt, the rules file for Codex and agy, rule 5 of the template, two agent bodies, one commit-filter message), without growth of the preamble; every mention of the deleted guard goes. (B) The review gate: every changed file covered at its current content by a round that reviewed it, one unscoped round per stage, a fix reviewed by a round scoped to the files it changed, the park count over one file, the status command listing the files due. (C) A standard stage's check commands run at the same time and share the checkout; setup runs once per criterion; a check that needs a shared service is written with exclusive: true; integration-verify's checks run one at a time; a wait for a slot counts against no timeout. (D) The key ceilings.check_commands and its waiting figure. (E) loom stats export. (F) Under the gate's confinement a stage worktree's .claude, .loom and .loom-test are read-only. Orchestration text goes in the orchestration skill and the stage signal; the template is edited in the one sentence that already stands there. Every example of a test, lint or build command on a generic surface names at least three ecosystems. The byte ceilings are set to the measured sizes by the last worker.

        PUBLIC SURFACE (the contract session writes against these): doc/plans/briefs/verification-core/doctrine/contract-surface.md names the generators, constants and preconditions each contract uses (HOOK_SUBAGENT_PREAMBLE, generate_stable_prefix, generate_integration_verify_stable_prefix, WORKER_PREAMBLE, append_v2_section, format_merge_handback_section, and the surface files read at test time). The contract file loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs is declared by one plain mod line in loom/src/orchestrator/signals/mod.rs. Each test function is named after its contract id with every hyphen replaced by an underscore. Retired phrases appear in the contract file only through concat!, so the stage's own searches do not find them there.

        WORKERS (the plan's stage section describes them):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | preamble | Subagent preamble block, its copies (stable prefix BLOCK-A, test BLOCK_A, native unit prompt, AGENTS template, template rule 5, two agent bodies, commit-filter message) and their pin tests: topic A (about 25 min) | codex sol (why: operator's lane choice) | loom-hooks/_subagent-preamble.txt, AGENTS.md.template, CLAUDE.md.template, agents/loom-senior-software-engineer.md, agents/loom-lead-engineer.md, loom/src/native_worker/prompt.rs, loom/src/native_worker/prompt_tests.rs, loom/src/orchestrator/signals/cache/blocks.rs, loom/src/orchestrator/signals/cache/tests.rs, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, loom/src/orchestrator/signals/tests_doctrine.rs, loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs, loom/src/hooks/guard/git/commit_filter/mod.rs | common.md; blocks.md | doc/plans/briefs/verification-core/doctrine/preamble.md |
        | review-orchestration | Orchestration skill (topics A, B, C, D), reviewer agent, v2-contracts reference, Review Gate and handback signal text and their pins: topic B (about 30 min) | codex sol (why: operator's lane choice) | skills/loom-orchestration/SKILL.md, agents/loom-code-reviewer.md, skills/loom-plan-writer/references/v2-contracts.md, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/section_formatters.rs, loom/src/orchestrator/signals/generate_feedback_tests.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/cli/types_stage.rs | common.md; blocks.md | doc/plans/briefs/verification-core/doctrine/review-orchestration.md |
        | plan-writer | Plan-writer skill and references: the exclusive mark and concurrent checks, read-only control directories, codex unit test row, loom-testing skill: topics A, C, F, G (about 20 min) | agy neon (why: operator's lane choice) | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/verification-rules.md, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/sandbox.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-testing/SKILL.md | common.md; blocks.md | doc/plans/briefs/verification-core/doctrine/plan-writer.md |
        | readme | README: guard section rewritten to loom test, review coverage, concurrent checks, ceiling key and figure, stats export, confinement: topics A to F (about 28 min) | agy neon (why: operator's lane choice) | README.md, CONTRIBUTING.md | common.md; blocks.md | doc/plans/briefs/verification-core/doctrine/readme.md |
        | ceilings | Byte ceilings set to the measured sizes; runs after the four above (about 10 min) | codex sol (why: operator's lane choice) | loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs | common.md | doc/plans/briefs/verification-core/doctrine/ceilings.md |
        Briefs are in doc/plans/briefs/verification-core/doctrine/; blocks.md holds the texts several surfaces copy. Start all 5 workers as native units in ONE message (loom subagents start), each with its brief's absolute path in this worktree, at effort high: preamble, review-orchestration and ceilings as codex units (gpt-6.2-sol); plan-writer and readme as agy units (gemini-4-neon). ceilings is queued in the same message with --after on the other four (--after codex:preamble --after codex:review-orchestration --after agy:plan-writer --after agy:readme), because its numbers are the measured sizes of what they wrote. Wait with one background loom subagents watch. When they return, check git status --short for edits outside the files, compile, and run every test or command a unit reports it could not run. A unit cut off at the 1500 s deadline is continued by a new unit on the same model against the partial tree. A failing test, failed criterion or finding in code a unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. Name the frozen contract file read-only in every unit's prompt file or brief. Each worker reads command help and report lines from the worktree's own build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help), never from the installed loom, and searches plan 1's doctrine contracts at the stage base for every old phrase of its table, reports each hit and edits none. Territories are disjoint; workers never spawn subagents.

        CEILINGS: both the orchestration skill (27,730 B) and CLAUDE.md.template (21,767 B) stand exactly at their pinned ceiling. The skill grows by about 1.2 KB and the standard stable prefix by 14 bytes, and this plan raises those two ceilings for it; the template's one edit is 17 bytes shorter than the clause it replaces and its ceiling goes down. The ceilings worker sets each byte ceiling to the measured size. A fix round that adds text to the template trims as much from the same rule. The preamble, the rules file for Codex and agy and the agent bodies do not grow.

        INTEGRITY: Expected test-integrity events (edits that follow reworded text, each still asserting it in full): tests_doctrine_blocks.rs (BLOCK_A literal; three RETIRED_PHRASES entries added), cache/tests.rs (one needle), tests_doctrine.rs (one needle; the SUBAGENT_VERIFY_MESSAGE tie is already removed by gate-boundary), prompt_tests.rs (the WORKER_PREAMBLE digest), generate_feedback_tests.rs (one needle), tests_size.rs (four constants), delegation_doctrine_contract_tests.rs (two caps), exit_doctrine_contract_tests.rs (one ceiling). tests_doctrine/verify_guidance.rs changes an assertion message only. I searched each changed phrase over loom/src, loom/tests and loom-hooks/tests at 3d7d3271f; the hits are exactly these files and the code stages' files (churn.rs, churn_tests.rs, review_status_tests.rs, no_progress_tests.rs, retry_bounds_contracts.rs, gate_scoped_contract_tests.rs, the guard's own tests), which belong to `review-coverage` and `gate-boundary`. Plan 1's eight doctrine contracts do not exist yet: each worker searches them at the stage base for every old phrase of its table (`rg -nF` over loom/src/orchestrator/signals/*contract_tests.rs), reports each hit and edits none; the main agent files the events with the ids from loom stage review integrity. Paste this paragraph into every reviewer prompt.

        INSTALL: the changed assets take effect for later runs only after the operator installs them once this plan has merged; the stage installs nothing.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF check_commands loom/src/user_config/ceilings.rs"
          description: "the ceiling key exists"
        - command: "rg -qF 'Test job: exited' loom/src"
          description: "the report line of loom test exists"
        - command: "test -f loom/src/verify/review/coverage.rs"
          description: "per-file review coverage exists"
        - command: "rg -qF 'fn figure_line' loom/src/plan_stats/waits.rs"
          description: "the waiting figure exists"
        - command: "test -f loom/src/plan_stats/export/types.rs"
          description: "the export exists"
        - command: "rg -qF 'acceptance lists checks scoped to what the stage touches' skills/loom-plan-writer/SKILL.md"
          description: "plan 1's acceptance rule is where this stage adds the exclusive mark"
      after_stage:
        - command: "rg -qF 'loom test -- <command>' loom-hooks/_subagent-preamble.txt"
          description: "the preamble teaches loom test"
        - command: "rg -qF 'loom stats export --out <file>' README.md"
          description: "the README documents the export"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1800
          stdout_contains: ["worker_test_runs_use_loom_test_on_every_surface ... ok", "review_coverage_doctrine_agrees_on_every_surface ... ok", "check_concurrency_doctrine_states_the_mark_and_the_limits ... ok", "check_ceiling_doctrine_names_the_key_and_the_figure ... ok", "stats_export_doctrine_states_the_closed_export ... ok", "confinement_doctrine_states_the_read_only_control_directories ... ok", "loom_test_report_lines_match_the_code ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands"
          timeout_secs: 1800
          stdout_contains: ["template_commands_resolve ... ok", "skill_commands_resolve ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::prompt"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::git"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib cli::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test reviewer_brief_guard_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_retrieval_contracts"
          timeout_secs: 1800
        - command: "web/node_modules/.bin/markdownlint-cli2 README.md CONTRIBUTING.md skills/loom-orchestration/SKILL.md skills/loom-testing/SKILL.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/verification-rules.md skills/loom-plan-writer/references/plan-template.md skills/loom-plan-writer/references/sandbox.md skills/loom-plan-writer/references/v2-contracts.md skills/loom-plan-writer/references/codex-implementers.md skills/loom-plan-writer/references/parallelization.md agents/loom-code-reviewer.md agents/loom-senior-software-engineer.md agents/loom-lead-engineer.md"
          timeout_secs: 600
        - "! rg -qF -e 'Run the tests for the code you wrote' -e 'Run the tests for the code YOU wrote' -e 'subagent-verify' -e 'test their code and module' -e \"Test workers' code and module\" skills CLAUDE.md.template AGENTS.md.template agents README.md CONTRIBUTING.md loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals loom/src/native_worker loom/src/hooks/guard/git --glob '!*contract_tests.rs'"
        - "! rg -qF -e 'never satisfies the review gate' -e 'never satisfies the gate' -e 'full-change review round' -e 'scoped rounds do not count' -e 'scoped review rounds are not counted' -e 'matches the worktree' -e 'matches the tree' -e 'matches the current state' -e 'matches the current change fingerprint' -e 'changed since the previous round' -e 'files changed since that round' README.md skills agents CLAUDE.md.template loom/src/orchestrator/signals/v2_section_review.rs loom/src/orchestrator/signals/section_formatters.rs"
        - "! rg -qF -e 'forty-four base configuration keys' -e 'Forty-one of the forty-three' -e 'The hook does not enforce that' -e 'no opt-out environment variable' -e \"The orchestrator runs the unit's tests after it returns\" README.md skills/loom-plan-writer"
      files:
        - "loom-hooks/_subagent-preamble.txt"
        - "AGENTS.md.template"
        - "CLAUDE.md.template"
        - "agents/loom-senior-software-engineer.md"
        - "agents/loom-lead-engineer.md"
        - "loom/src/native_worker/prompt.rs"
        - "loom/src/native_worker/prompt_tests.rs"
        - "loom/src/orchestrator/signals/cache/blocks.rs"
        - "loom/src/orchestrator/signals/cache/tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/orchestrator/signals/tests_doctrine.rs"
        - "loom/src/orchestrator/signals/tests_doctrine/verify_guidance.rs"
        - "loom/src/hooks/guard/git/commit_filter/mod.rs"
        - "skills/loom-orchestration/SKILL.md"
        - "agents/loom-code-reviewer.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "loom/src/orchestrator/signals/v2_section_review.rs"
        - "loom/src/orchestrator/signals/section_formatters.rs"
        - "loom/src/orchestrator/signals/generate_feedback_tests.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
        - "loom/src/cli/types_stage.rs"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/verification-rules.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-plan-writer/references/sandbox.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "skills/loom-testing/SKILL.md"
        - "README.md"
        - "CONTRIBUTING.md"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs"
      artifacts:
        - "loom-hooks/_subagent-preamble.txt"
        - "agents/loom-code-reviewer.md"
        - "skills/loom-orchestration/SKILL.md"
        - "loom/src/orchestrator/signals/cache/blocks.rs"
        - "loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs"
      wiring:
        - source: "loom-hooks/_subagent-preamble.txt"
          pattern: "loom test -- <command>"
          literal: true
          description: "typed subagents get the worker test rule"
        - source: "loom/src/orchestrator/signals/cache/blocks.rs"
          pattern: "loom test -- <command>"
          literal: true
          description: "the standard prefix pastes the same rule into untyped spawns"
        - source: "loom/src/native_worker/prompt.rs"
          pattern: "loom test -- <command>"
          literal: true
          description: "native units get the rule in their prompt"
        - source: "AGENTS.md.template"
          pattern: "loom test -- <command>"
          literal: true
          description: "the Codex and agy rules file carries the rule"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "exclusive: true"
          literal: true
          description: "the gate description teaches the mark"
        - source: "skills/loom-plan-writer/SKILL.md"
          pattern: "exclusive: true"
          literal: true
          description: "the plan writer teaches the mark"
        - source: "skills/loom-plan-writer/references/sandbox.md"
          pattern: ".loom-test/"
          literal: true
          description: "the criteria environment names the read-only control directories"
        - source: "loom/src/orchestrator/signals/v2_section_review.rs"
          pattern: "files due for review"
          literal: true
          description: "the Review Gate section of a stage signal names the per-file gate"
        - source: "agents/loom-code-reviewer.md"
          pattern: "files due for review"
          literal: true
          description: "the reviewer is told what a re-review covers"
        - source: "README.md"
          pattern: "ceilings.check_commands"
          literal: true
          description: "the key is in the configuration table"
        - source: "README.md"
          pattern: "loom stats export --out"
          literal: true
          description: "the export command is documented"
      contracts:
        - id: worker-test-runs-use-loom-test-on-every-surface
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads HOOK_SUBAGENT_PREAMBLE, generate_stable_prefix(), generate_integration_verify_stable_prefix(), WORKER_PREAMBLE, AGENTS.md.template, CLAUDE.md.template, the orchestration skill, README.md and skills/loom-testing/SKILL.md. Asserts the needle loom test -- <command> on each, the preamble block (first bullet through the full-gate bullet) at most 765 bytes, no first bullet of the block in the integration-verify prefix, and on every non-test file the retired phrases (built with concat!): the two old Run the tests for the code sentences, subagent-verify-guard, test their code and module, Test workers' code and module, the old codex row sentence."
          rejects: "A preamble or prefix that keeps the old bullet while the prompt teaches loom test, a block that grew, a README that still describes the guard."
        - id: review-coverage-doctrine-agrees-on-every-surface
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Calls append_v2_section for a Stage { id, plan_version: 2, stage_type: Standard } with an empty temp work dir, and format_merge_handback_section for the same stage with merge.handback_refusal set (the review sentence needs gate::covers). Asserts due for review in the Review Gate section, the orchestration skill, v2-contracts.md, the reviewer agent and README, every changed file is covered by in the same surfaces without the reviewer agent, needs every changed file covered by a review round in the handback section, and none of the retired phrases (never satisfies the gate, full-change review round, matches the worktree, matches the tree, matches the current state, matches the current change fingerprint, changed since the previous round, scoped rounds do not count)."
          rejects: "A signal that teaches the per-file gate while the skill or README keeps the whole-change wording."
        - id: check-concurrency-doctrine-states-the-mark-and-the-limits
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads the plan-writer skill, the orchestration skill, README.md and sandbox.md (whitespace collapsed). Asserts in all four exclusive: true and wait for a slot counts against no timeout (without its first word, whose case differs); in the first three also `setup` prefixes each criterion and run one at a time; the plan-writer paragraph holding exclusive: true names pytest, go test and bun test within 700 bytes; no two host jobs, DEFAULT_SLOTS or jobs at once anywhere."
          rejects: "A skill that teaches the mark with one ecosystem, or a surface that still says two jobs run at once."
        - id: check-ceiling-doctrine-names-the-key-and-the-figure
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads README.md and the orchestration skill. Asserts ceilings.check_commands in the configuration table row, the loom config paragraph and the dashboard sentence, the section name ceilings in the list of sections that sentence gives, the waiting figure sentence, and neither forty-four base configuration keys nor Forty-one of the forty-three keys. The new count words are not asserted, because a later plan adds keys."
          rejects: "A README whose table lacks the key, or whose dashboard sentence keeps the old key count or omits the new section."
        - id: stats-export-doctrine-states-the-closed-export
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads README.md. Asserts loom stats export --out <file>, loom sends nothing and never replaces an existing file in the paragraph after the Finished plan paragraph and in the command list."
          rejects: "A README that omits the no-upload statement."
        - id: confinement-doctrine-states-the-read-only-control-directories
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads sandbox.md and README.md. Asserts .loom-test/, .claude/, the exception for .loom/cache/ and Read-only file system in both."
          rejects: "A reference that lets a plan-writer believe a criterion may write the stage's control directories."
        - id: loom-test-report-lines-match-the-code
          file: loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs
          scenario: "Reads README.md and the source of the report builder (rg 'Test job:' under loom/src, read with include_str! or the exported constants). Asserts each README report line and each exit code (124, 125, 75) occurs in the code."
          rejects: "A README quoting a report line the command does not print."

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that failed tests rerun by name for every recognised runner, that checks run under the ceiling, that loom test, the per-file review gate and the statistics export are wired into the binary, that no stub of the skeleton remains, and that the full suite, the lint and the builds pass."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit", "loom-typescript"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: ["doctrine", "adapters-scripted", "adapters-jvm-php-dotnet", "adapters-native-mobile"]
      description: |
        Final verification after every stage of this plan. Verify that each feature works in the merged binary; passing tests alone do not show it. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Goals and the stage sections (doc/plans/, by heading), doc/plans/briefs/verification-core/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        GATE: follow the stage signal's own gate text. The daemon that runs this plan is the loom plan 1 left installed: it starts this stage's gate with the session, runs after a fix only what failed, and confirms once on the final tree.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through loom check integration-verify.
        CODE REVIEW: parallel loom-code-reviewer subagents, beside the logic probe: (1) concurrency, with the loom-concurrency skill: the check slots across processes (no more commands than the ceiling, the all-slot taker against single takers, a lowered ceiling, a crashed holder), concurrent criteria of one job (outcome order, a timeout that spares siblings, the group anchors of commands started on threads), the job deadline and the escalation hold without slot waits, the runner starting every queued job, a test job beside a gate job in one worktree, the store routing of a test job at the runner's and the child's six sites, restart recovery of a running test job, the automatic gate that waits for a live test job, a takedown that cancels one. (2) security, with the loom-security-audit skill: the drain of the request directory (no link followed, single-link regular files of the daemon's user, bounded reads, the listing cap, one claim per request, a working directory that leaves the worktree), the publication into an agent-writable directory (exclusive creation through the handle, a planted name), the refusals (inherit confinement, a knowledge stage, a stage that is not live), the read-only control directories under the gate's confinement on Linux and macOS with the cache grant and nothing wider, the command built from request words and from recorded test names (quoting), the export (no string outside a closed set, the sentinel contract, the writer that never replaces a file). (3) doctrine against code: every command, flag, key and message the template, the skills, the preamble and the signals name exists with that spelling in the merged binary (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help); no surface tells a worker to run its tests in its own shell, names the deleted guard, says a scoped round never counts, or names two host jobs; every example of a test, lint or build command on a generic surface names at least three ecosystems. (4) any language: walk each of these through a single-package project that is not this repository's language, and state what runs: a one-line fix after a failed check on one of the 17 runners (failed tests by name, or the whole command where the adapter returns None), a worker's loom test call, a standard stage's four checks under a ceiling of 4, a fix reviewed by a round scoped to one file. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: the session and its gate run the installed loom, which predates this plan, so the acceptance entries prove each stage's change through the tests they name and through cargo run of the worktree's binary (test --help lists --timeout-secs; stats export --help lists --out). Do not look for the new behaviour in a command of the installed loom. Record in loom memory which acceptance entries ran and how each ended.
        CONFINEMENT, RAN OR SKIPPED: run cargo test --manifest-path loom/Cargo.toml --lib a_confined_criterion_cannot_write_worktree_control_files -- --nocapture once in the session's shell and read its output. A line starting "SKIP a_confined_criterion_cannot_write_worktree_control_files" means no nested sandbox could start here and the four launching checks did not execute; "test result: ok. 1 passed" without that line means they ran. Record which with loom memory note "confinement launching test: ran|skipped (<the SKIP line>)" and state it in your final message with the command, so the operator can run it from a host shell (LOOM_TEST_REQUIRE_SANDBOX_FREE=1 makes a skip a failure there). When it skipped, your final message says in these words that the read-only control directories are unproven by this run, and names the two places that prove them: CI's full-suite steps, where a skip fails, and the operator's check in the plan's section "After this plan is installed". A skip is no finding of yours: the policy contracts of stage gate-boundary are what a gate can prove. A line starting "RAN a_confined_criterion_cannot_write_worktree_control_files" means the launch ran here, on the backend it names.
        UNPROVEN PARSERS: the eight names of testrun::UNPROVEN_FAILED_PARSERS are the eight adapters whose failed.rs starts with the line "Unproven: written from the documented format" (the acceptance counts eight such files; read the constant and compare the names). A reviewer of dimension (4) walks a failed check on one of the eight through a continued run: the report's line for that check ends "(rerun by name, unproven parser)", for a pass as for a failure.
        NO STUB REMAINS: the acceptance search for "replaced by stage" followed by worker-tests, check-settings or stats-export under loom/src prints nothing. The words alone also stand in a frozen contract of plan 1 (tail_shape_doctrine_contract_tests.rs, a needle for the plan-writer skill's text), which is no stub.
        LINE COUNT (two numbers, no pass or fail: no size bar binds this plan): from the worktree root run: base=$(git log --first-parent --merges --reverse -E --grep='^Merge loom/(verification-skeleton|gate-boundary|adapters-scripted|adapters-jvm-php-dotnet|adapters-native-mobile|review-coverage|worker-tests|check-concurrency|check-settings|stats-export) into' --format=%P | head -1 | cut -d' ' -f1); git diff --no-renames --numstat "$base" HEAD -- loom/src | awk -F'\t' '$1!="-"{n=split($3,p,"/");t=0;for(i=1;i<=n;i++){c=p[i];sub(/\.[^.]*$/,"",c);if((c=="tests"||c ~ /^tests_/||c ~ /^test_/||c ~ /_tests$/)&&c!="impact_tests"&&c!="wiring_tests"&&c!="zero_tests")t=1} if(t){ta+=$1;td+=$2}else{a+=$1;d+=$2}} END{print "outside tests: added",a+0,"deleted",d+0,"| tests: added",ta+0,"deleted",td+0}'. The pattern leaves out doctrine, integration-verify and knowledge-distill, because earlier plans merged stages with those ids. The awk applies the test-path rule of loom/tests/maintainability/scanner.rs to loom/src; web, skills, fixtures and docs are not counted. Record both numbers with loom memory note "lines outside tests: added <a>, deleted <d>; in tests: added <ta>, deleted <td>" and state them in your final message.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["exclusive_is_optional_and_absent_when_false ... ok", "check_commands_key_resolves_project_over_user ... ok", "a_queued_test_job_is_started_by_one_tick_and_a_restart_interrupts_it ... ok", "worker_test_runs_use_loom_test_on_every_surface ... ok", "loom_test_report_lines_match_the_code ... ok", "scripted_foreign_failures_name_nothing ... ok", "unittest_failed_test_reruns_by_name_through_a_stub ... ok", "jvm_php_dotnet_adapters_name_their_failed_tests ... ok", "failed_tests_of_five_native_runners_rerun_by_name ... ok", "a_scoped_round_covers_the_file_it_reviewed ... ok", "a_scoped_round_alone_never_passes_the_gate ... ok", "four_rounds_over_one_file_park_scoped_or_not ... ok", "a_test_job_reads_as_the_gate_records_it ... ok", "a_request_is_claimed_once ... ok", "a_saved_result_never_outranks_the_settled_record ... ok", "an_unsafe_request_runs_nothing ... ok", "a_test_job_stays_out_of_the_gate ... ok", "a_stage_worktree_is_confined_with_read_only_control_directories ... ok", "the_guard_is_gone ... ok", "standard_criteria_overlap_and_report_in_criterion_order ... ok", "integration_verify_criteria_run_alone_on_every_slot ... ok", "never_more_commands_than_the_ceiling_and_a_lowered_ceiling_applies_next ... ok", "slot_waits_do_not_count_against_a_job_deadline ... ok", "a_continued_check_holds_a_passed_contract_test ... ok", "a_newer_contract_failure_ends_the_hold ... ok", "a_slot_held_by_another_process_counts_and_is_freed_when_it_dies ... ok", "list_shows_the_waiting_figure ... ok", "web_entry_carries_the_waiting_figure ... ok", "export_holds_no_record_string ... ok", "export_strings_are_closed_set_members ... ok", "stats_export_command_wired ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "bun run --cwd web test"
          timeout_secs: 1200
        - command: "bun run --cwd web typecheck"
          timeout_secs: 600
        - command: "bun run --cwd web lint"
          timeout_secs: 600
        - command: "bun run --cwd web format:check"
          timeout_secs: 600
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- test --help"
          timeout_secs: 1800
          stdout_contains: ["--timeout-secs"]
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- stats export --help"
          timeout_secs: 1800
          stdout_contains: ["--out"]
        - "! rg -n 'replaced by stage (worker-tests|check-settings|stats-export)' loom/src"
        - "! rg -n 'VERIFY_PROGRAMS|DEFAULT_SLOTS|counts_for_gate' loom/src -g '!loom/src/orchestrator/signals/*contract_tests.rs'"
        - "! rg -qF '/runner-projects/' loom/src/testrun/fixtures"
        - "test $(rg -lF 'Unproven: written from the documented format' loom/src/testrun/adapters | wc -l) -eq 8"
      wiring:
        - source: "loom/src/verify/criteria/executor.rs"
          pattern: "hold_for_command("
          literal: true
          description: "every command of a host job takes a check slot"
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "drain_test_requests("
          literal: true
          description: "the daemon's tick drains test requests"
        - source: "loom/src/commands/status/web/config_api/entries.rs"
          pattern: "waits::figure_for("
          literal: true
          description: "the web settings entry carries the waiting figure"
        - source: "loom/src/plan_stats/export.rs"
          pattern: "convert::plan"
          literal: true
          description: "the export converts records through the closed-set types"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed about the check slots, concurrent checks, loom test and the read-only control directories, review coverage per file, the check ceiling, the statistics export and the adapters in the knowledge base, and checks the README against the merged binary."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's stage sections and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. The plan names these sections as stale: architecture/verification-v2-gates.md ("Components", "Child Run", "Job Records and State", "Cancellation and Restart", "Escalation Hold", "Host Job Budget Binding", "Gate Run History", and the review gate paragraphs under "Verification v2 Gates, Continued: Integrity, Change Fingerprint, Review Gate"); architecture/kept-pass-reuse.md ("Failed Tests by Name": the list of runners that name failed tests is now every registered adapter, eight of them unproven; "Run Classes and What Executes": a contract test is held too); concerns/verification-v2-followups.md ("Nine Adapters Have Fixtures From Documented Formats, Not Captured Runs": which adapters now have captured failing runs and which failed-test parsers are unproven: rspec, gradle, maven, sbt, phpunit, pest, swift-test, mix-test); conventions/dispute-and-adjudication.md ("Dispute Budget Limits Convention"); architecture/hook-system.md (the guard lists); entry-points/hooks.md (the count of hooks); architecture/security-and-isolation.md and concerns/agent-rule-bending-hardening.md (the gate's confinement now makes a stage worktree's control directories read-only); patterns/stage-daemon-channels.md (the request directory as a channel; checkout sessions cannot append to a worktree's spools); architecture/web-dashboard.md ("Config read/write surface"); architecture/docs-root.md (the ConfigEntry bullet); architecture/plan-lifecycle-and-fields.md (the paragraphs that start "**Record**" and "**Gate figures**", both under the heading "Finished-Plan Statistics and the Plan Overview": replace-section appends on a name that is no heading, so replace the whole section with its text corrected); architecture/global-statistics.md (the archive bullet). Then search for what no stage could list: rg -n 'subagent-verify|VERIFY_PROGRAMS|DEFAULT_SLOTS|counts_for_gate|scoped round never|two host jobs' doc/loom/knowledge --glob '!mistakes*' (the guard is named in about fifteen files, conventions, patterns, stack, architecture and concerns included) and correct each hit that states it as current. Mistakes entries stay: they are history.
        Then curate, current truth only outside the mistakes files: the check slots (the lock files, the gate lock, the ceiling read at each attempt, the pool entered per job, what holds one slot and what holds all); concurrent criteria and what shares a checkout; the exclusive mark; the job deadline without slot waits; held contract tests; loom test (the request directory, admission, the refusals, the store of a test job, the report and its exit codes, the host-side API); the read-only control directories under the gate's confinement and the cache grant; review coverage per file and the park count; the check ceiling key and its waiting figure; the statistics export (its closed sets, the two optional record fields, what is never written); failed-test names per adapter with the unproven mark and what would prove each. TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: README.md carries the doctrine stage's rows for loom test, the check ceiling, the review gate and loom stats export; correct any that the merged binary contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every Note, Decision or Question taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files:
        - "doc/loom/knowledge/**"
        - "README.md"
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-22: Claude opus, Codex gpt-6.3-astra, Agy gemini-4-carbon-high; 1 round, Agy review missing in round 1

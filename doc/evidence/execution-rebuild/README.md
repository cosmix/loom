# Execution rebuild evidence

This directory holds the reports behind the program in `doc/plans/execution-rebuild/index.md`. Each file answers one question about why loom plans run slowly. Read-only subagents produced them on 2026-12-20, and each file keeps the report's content under a short header that states the question, scope, tree, author and status.

## Caveats

- One installation. The data covers its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists, and on larger codebases the per-run costs are higher.
- One date. The figures were measured on 2026-12-20 on the tree between commits 9740b8c7a and 27253c181.
- References drift. File names, line numbers and symbol locations were correct on that tree. Read the code again before relying on one.
- The files are evidence, not instructions. A design report is one agent's recommendation, not a decision.
- Identifiers of sessions, agents, jobs and tool calls, home and scratch paths, and the names of stages that belong to another project were removed or replaced by labels such as `<session>` and `stage-01`. No number was changed.

## Files

| File | Question it answers | Facts most often taken from it |
| --- | --- | --- |
| [contracts-freeze-diagnosis.md](contracts-freeze-diagnosis.md) | How is a contract written and frozen, and where does that path fail? | The contract writer defaults to opus with high effort; one writer session runs per stage; nothing proves a frozen contract can pass under a correct implementation. |
| [design-contracts-repair.md](design-contracts-repair.md) | How should the contract phase change so a faulty frozen test needs no dispute? | Freeze assertions and test declarations, not the whole file; setup faults go to a separate repair agent; 12 disputes and 11 refused freezes in 31 days came from static rules and runner details. |
| [design-execution-model.md](design-execution-model.md) | Should scheduling move from stages to workers, and what should change in dependency handling? | Candidate A (one worktree per worker) is rejected and B (pipelined dependencies) is kept; a loom worktree takes 17 to 20 GB; in 18 of 26 runs the time with no stage running was under 300 s. |
| [design-independent.md](design-independent.md) | What structural causes slow plans and let defects through, judged independently? | A dependency edge waits for the upstream stage to finish and merge; the freeze and the gate run in different environments; about 25 logged cases of workers that could not compile because of each other. |
| [design-planning.md](design-planning.md) | Which planning changes give shallower, wider plans with fewer ownership gaps? | The source graph left 322,048 of 523,923 edges unresolved; a compiling skeleton commit is proposed; hosted-live goes from 5 implementation levels to 2. |
| [design-verification.md](design-verification.md) | How should verification be run, cached and tracked? | `criteria_kept` is 0 in all 25 standard stages with gate statistics; integration-verify has a median of 6 gate runs and 57 min of gate wall time; the criteria runner is a plain `for` loop. |
| [facts-headless-claude.md](facts-headless-claude.md) | What do the Claude Code documents say about headless `claude -p` workers? | Follow-ups use stream-json input; the one-hour cache TTL applies only on a subscription within plan usage, five minutes otherwise; whether the SDK reuses the CLI login is not documented. |
| [map-disputes-review-merge-plan.md](map-disputes-review-merge-plan.md) | Where do disputes, review rounds, merge handling and plan verification live in the tree? | `MAX_DISPUTES_PER_KIND = 3` and `MAX_DISPUTES_PER_STAGE = 6`; `MAX_VERDICT_WAIT_SECS = 540`; several files sit at 383 to 399 lines against the 400-line cap. |
| [map-gate-cache-contracts.md](map-gate-cache-contracts.md) | Where do the criteria runner, host-job environment, pass cache and contract freeze live? | Two production files sit exactly at 400 lines (`verify/criteria/confine.rs`, `host_verify/child_kept.rs`); the kept ledger is discarded on a different session id, policy hash or merge base. |
| [map-gate-reruns.md](map-gate-reruns.md) | After a gate run fails and one source file is edited to fix it, what does loom run again on the next run, and what can it answer without running anything? | The pass-cache key covers the whole checkout manifest, so an edit to any tracked file misses every criterion; kept passes skip only cargo-test criteria; no code path reruns failed tests by name. |
| [map-runner-adapters.md](map-runner-adapters.md) | For which test runners can loom run a chosen subset of tests by name, and tell which tests failed from the output of a run? | Only `cargo-test` and `cargo-nextest` select tests by name; six adapters name failed tests from output; only `cargo-test` implements `passed_tests`, `selection_equivalent` and `selection_closed`. |
| [map-stage-acceptance.md](map-stage-acceptance.md) | Which commands end up in a stage's acceptance criteria, and what does the plan-writing doctrine tell an author to put there, for a project in any language? | Standard stages should prove their own code and the full suite runs once, in integration-verify; the doctrine's examples are cargo-only; in the two-plan sample no standard stage ran a whole-suite command and both integration-verify stages did. |
| [measure-counterfactual-schedules.md](measure-counterfactual-schedules.md) | Why does each stage edge exist in six plans, and what would four other schedules cost? | 37 standard-to-standard edges in six plans; per-plan unit graphs with chain depth and width; schedule totals compared against the actual wall time. |
| [measure-gate-reruns.md](measure-gate-reruns.md) | In the gate runs on record on one installation, how much time went to running again checks that had already passed in an earlier run of the same stage? | 861.0 s of 3,113.7 s gate wall time (27.7%) in four stages re-ran criteria that had already passed earlier in the same stage; eight integration-verify stages with gate records ran 51 gates, 23 of them failed. |
| [measure-plan-shape.md](measure-plan-shape.md) | What do the plan files on disk look like? | 110 plans in the raw output (109 in the program text); median 2 standard stages; 34 of 71 multi-stage plans are one chain; 130 of 189 stage edges have overlapping files. |
| [measure-review-findings.md](measure-review-findings.md) | What did 501 review findings contain, and which could an earlier step have caught? | 63% of stage findings come in round 1; the brief was silent in 29 of 35 cases read; 34 of 501 (7%) were catchable by an existing tool. |
| [measure-stage-overhead-and-limits.md](measure-stage-overhead-and-limits.md) | Which concurrency limits exist, and how much parallelism do runs achieve? | `loom run --max-parallel` defaults to 4; `MAX_ACTIVE_PER_STAGE = 6`; median plan `execution_secs / wall_secs` is 1.00 and the maximum 2.23 over 26 plans and 85 stages. |
| [measure-stage-time.md](measure-stage-time.md) | Where does the time of recent stages go? | Median standard stage total 57 min (p90 111); per-stage tables for 20 standard and 6 integration-verify stages; the five slowest stages with their causes. |
| [measure-subagent-context.md](measure-subagent-context.md) | How much context does each kind of session start with? | Agent definition sizes in bytes and tokens; the plan brief median is 7,401 B; the doctrine figures 28,000, 55,000, 86,000 and 23,000 tokens and which have a source. |
| [measure-throttling.md](measure-throttling.md) | What does loom know about provider limits, and did throttling occur? | No 429 and no usage-limit event in 30 days of transcripts; `QUOTA_PRESSURE_PERCENT = 75.0` only adds a routing sentence to a prompt; fixed admission caps ignore quota. |
| [omissions-log-classes.md](omissions-log-classes.md) | Which classes of plan defect does the planning omissions log record? | 4,429 lines read; about 150 entries are an unverified claim about code and about 120 an ownership gap; no entry fixes a plan by removing a stage; almost nothing on speed or cost. |
| [timeline-agy-boundary.md](timeline-agy-boundary.md) | What happened minute by minute in the stage agy-boundary? | Minute 0 is the contract session start and minute 241 the end of the record; three stage sessions; `loom stage complete` ran 6.35 min and failed on criteria 3, 4, 13 and 14. |
| [kept-pass-diagnosis.md](kept-pass-diagnosis.md) | Why has the kept-pass ledger kept nothing, and what does that mean for scoped reuse of check results? | Keeping needs the session that ran the earlier check, and sessions change at the tail; a kept pass skips its run only for `cargo test --lib` of a single-package crate; impact selection cannot prove inputs unchanged for other languages. |

## What was not kept

- Raw session transcripts and the stage records they were read from.
- Per-finding data, such as the labelled review findings and the per-stage transcript extracts.
- The analysis scripts, except the two plan-shape scripts in `measure-plan-shape.md`. The others ran inline or were scratch files.

## Program

The program that cites these reports is `doc/plans/execution-rebuild/index.md`. Its sections "Evidence and its limits" and "Why loom is slow" show how the figures are used.

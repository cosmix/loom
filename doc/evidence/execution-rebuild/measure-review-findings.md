# Review-finding forensics: 501 findings from 87 stage-review sessions and 27 integration-verify sessions, 2026-11-23 to 2026-12-20

- Question: What did 501 review findings contain, in which round did they appear, and which of them could an earlier step have caught?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## Method and sample sizes

- **Source.** I scanned 369 `loom-code-reviewer` transcripts under the transcript directories of this repository, in each session's `subagents` directory. The `loom-review` block sits in each reviewer's final SendMessage call, not in assistant text.
- **Count.** 364 transcripts carried a parseable block. That gave 623 raw findings, which I de-duplicated within a session to 501.
- **Excluded.** 117 findings came from ad hoc reviews in the main checkout (not stage reviews) and are left out.
- **Stage vs integration-verify.** The 501 are 312 stage-review findings (87 sessions, 18 plan groups) and 189 integration-verify findings (27 sessions, 111 reviewer files).
- **Plans.** I mapped stages to plans through the briefs directory and git history. Integration-verify sessions are not mapped to a plan.
- **Round numbers.** Rounds are inferred from the order of reviewer files within a stage session.
- **How labels were made.** I read about 140 findings in full. The rest were labelled by keyword rules, and I judge the rules about 75% accurate. Class (b) and tool (e) are therefore estimates, and logic bug is the residual bucket.
- **Round-1 reviewers.** There were 87 round-1 reviewers; 61 of them (70%) filed at least one finding.

## (a) Severity, all 501

Minor 305 (61%), major 180 (36%), critical 16 (3%).

## (b) Class, with the stage / integration-verify split (estimate)

| Class | All | Stage | Integration-verify |
|---|---|---|---|
| Logic bug | 49% | 52% | 44% |
| Documentation | 14% | 14% | 15% |
| Missing or weak test | 9% | 5% | 15% |
| Error handling | 6% | | |
| Mismatch with plan or contract | 5% | | |
| Unwired, dead or duplicate | 5% | | |
| Security | 4% | | |
| Concurrency | 4% | | |
| Size, lint or format | 3% | | |
| Test fixture or environment | under 1% | | |

Size, lint and format findings are mostly maintainability-baseline breaches. Several were filed critical.

## (c) Findings per round (stage reviews, 312)

| Round | Findings | Share | Reviewers that filed any |
|---|---|---|---|
| 1 | 197 | 63% | 61 of 87 |
| 2 | 77 | 25% | 34 of 66 |
| 3 | 24 | 8% | 12 of 38 |
| 4 | 11 | 4% | 5 of 14 |
| 5 and later | 3 | 1% | 3 of 10 |

- Rounds 2 to 7 together hold 115 findings, 37% of the stage total.
- Round 1 had 8 critical, 74 major and 115 minor. Later rounds had 7 critical, 35 major and 73 minor.
- Later rounds are almost as severe as round 1: 37% of their findings are non-minor, against 42% in round 1.
- Three of the four round-4 findings that are critical come from `hook-engine`. That stage ran 7 rounds and filed 21 findings, each round finding new bash-parser holes in `syntax.rs`, `scan.rs` and `expand.rs`.

## (d) Fix regressions (estimate)

- **Explicit regressions.** I found about 8 of the 115 later-round findings where the reviewer ties the defect to the fix itself (7%). Examples: #266, #617, #55, #118, #347, #187, #54 and #18.
- **Same-file follow-ups.** 19 of 106 findings in rounds 2 and later sit in a file that already had a round-1 finding, about 18%.
- **Likely true share.** My estimate is 7 to 25% of later-round findings.
- **Incomplete fixes.** A separate pattern is an incomplete fix, not a regression: the same cause is found at a sibling site. Examples are the quarantine-check bypass (#7 in round 2, then #16 and #17 in round 3) and the settings rollback (#307, then #308).
- **Lost assertions.** Seven round-2-and-later findings are tests or assertions lost in a refactor. I could not tell whether the stage or a fix round dropped them, so I did not count them as regressions.

## Integration-verify against stage reviews

- **Volume and severity.** Integration-verify filed 189 findings: 1 critical, 71 major and 117 minor. 185 came in the first parallel wave of dimension reviewers and 4 in a follow-up.
- **What it found that stage reviews had cleared.** The untested room commands (#577) are one example. Others: hard-coded `doc` paths where `docs_root` applies (#326, #327, #328), Rust and web fixtures that had diverged (#203), a `git log` process per commit on every start (#212), and a Unicode `trim` that lets the hook accept a non-exact command (#585).
- **Test gaps.** Missing or weak tests are 15% here against 5% in stage reviews.
- **Cross-surface drift.** About 25% (47 of 189) mention duplication, drift between surfaces, or whole-system behaviour. This is a regex count.
- **What it repeated.** I found 0 near-duplicate claims (token overlap above 0.3) against stage findings from the 10 days before. 45 findings (24%) land in a file that also had a stage finding.
- **Recurring themes.** The classes recur from stage level: test gaps, duplicate implementations, stale docs and hard-coded paths.

## (e) Deterministic catchability (estimate)

About 7% (34 of 501) could have been caught by an existing tool:

- Pattern rules or grep on stale references, wiring-pattern renames and `.work/` survivors: about 25.
- The existing maintainability test: 7.
- A compiler: 1 (the `cfg(target_os)` helper that breaks the macOS build, #612).

The other 93% have no tool today. A coverage-diff or mutation tool might catch the 9% that are missing or weak tests, and a duplication detector another 5%. Neither exists in the repo.

## (f) Repeats of a recorded mistake (estimate)

- **Method.** I ran `loom knowledge context` on 46 findings. Retrieval mostly returned "no strong match", so I also judged them against the mistake-file titles.
- **Firm repeats.** 4 of 46 (about 9%): #612 (Linux-gated helper breaks macOS), #340 (ids captured when a dialog opened), #455 (hidden component keeps state) and #258 (supervisor journal refusal).
- **Size ratchet.** All 13 size-class findings repeat the maintainability-baseline-ratchet entries, 2.6% of the total.
- **Loose repeats.** Missing or weak tests (the repo's "most recurrent" class) and stale docs (`knowledge-base-drift`, `consolidation-drift`) add about 20 to 25%.
- **Range.** Strict repeats are about 10% and loose repeats about 35%.

## (g) Brief adequacy

- **Sample.** I read the implementer briefs for 36 stage findings: 35 evaluable, 1 not applicable.
- **Result.** The brief was complete in 5 (14%): #361, #53, #552, #550 and #558. It was wrong in 1 (3%): #591, an acceptance regex that cannot match text wrapped across two lines. It was silent in 29 (83%).
- **Brief-addressable silence.** About 8 of the 29 silent cases would be covered by a standing rule. They are the baseline ratchet (#36, #23, #37, #14), stale comments (#563, #565), a stale-knowledge memory (#516) and a duplicate helper (#52).
- **Caveat.** Whole-corpus silent-or-wrong is therefore about 85% of this sample. It is an upper bound on what a brief could prevent.

## Five most common preventable causes (estimate) and the earliest catch

1. **Edge-state logic in stateful or UI code**, about 45%. It covers stale state after a dialog reopens, hosted against solo scoping, audience gating, and ids captured at open. A brief stating the invariants would let the implementer write a test; otherwise the first review catches it.
2. **Missing tests, weakened tests and assertions dropped in a refactor**, about 9% plus 6 lost-assertion findings. The earliest catch is the brief, with a rule that every deleted assertion needs a replacement. Next is write time, then the unit test.
3. **Stale docs, comments and knowledge naming removed or renamed symbols**, about 14%, half of it greppable. The earliest catch is write time, by grepping the removed symbol. Otherwise first review.
4. **Maintainability-baseline growth, file-size breaches and wiring-pattern renames**, about 3% to 5%. They are caught by an existing unit test at write time, and some are critical. A brief can also name the file and function lengths.
5. **Duplicate or re-implemented helpers and cross-surface drift**, about 5% plus part of the 25% cross-surface share. The brief should name the existing helper. Otherwise it surfaces at the first review, or at integration-verify for drift between surfaces.

## Ten representative findings

1. **#258, critical:** the supervisor refuses every chained unit (`native_worker/supervisor/claim.rs:63`, codex-lane). Source: `<transcript directory of stage codex-lane>/<session>/subagents/<agent>.jsonl`
2. **#612, critical:** `executable_package` is Linux-only but called from macOS code (`native_worker/boundary/mounts.rs:91`). Source: `<transcript directory of stage agy-boundary>/<session>/subagents/<agent>.jsonl`
3. **#36, critical:** `complete_after_subcommand` is 59 lines against its baseline of 56 (`completions/dynamic/mod.rs:264`). Source: `<transcript directory of stage cli-and-accounting>/<session>/subagents/<agent>.jsonl`
4. **#354, critical:** the feature-change `leave` runs before `here`, so follow-moves are never sent (`web/src/plan/live/presence-sender.ts:224`). Source: `<transcript directory of stage presence>/<session>/subagents/<agent>.jsonl`
5. **#266, major, round-2 regression:** the fix renamed `package_runner_in`, so the plan's required wiring pattern no longer matches (`verify/contracts/run_dir.rs:199`). Source: `<transcript directory of stage early-gates>/<session>/subagents/<agent>.jsonl`
6. **#53, major:** `block_line` returns None contrary to the brief's rule (`commands/hook/idle_stop.rs:134`). Source: `<transcript directory of stage exits-and-guards>/<session>/subagents/<agent>.jsonl`
7. **#71, major:** the README still documents the removed `loom completions --migrate` flag (`README.md:1506`). Source: `<transcript directory of stage removals>/<session>/subagents/<agent>.jsonl`
8. **#591, major:** an acceptance regex cannot match phrase text split across two source lines (`orchestrator/signals/format/codex.rs:128`). Source: `<transcript directory of stage codex-accounting>/<session>/subagents/<agent>.jsonl`
9. **#91, critical, round 3:** `)` after a process substitution sets command position, so a following `[[` hides later subshells (`parser/shell_lex/syntax.rs:75`). Source: `<transcript directory of stage hook-engine>/<session>/subagents/<agent>.jsonl`
10. **#212, integration-verify, major:** every start spawns one `git log -1` per commit of every hidden ref (`plan_server/live/versions/reindex.rs:29`). Source: `<transcript directory of stage integration-verify>/<session>/subagents/<agent>.jsonl`

The labelled findings were kept in a scratch file that was not kept.

**Lookup note.** `loom knowledge context` was used for (f). `loom map` was not needed.

# Measurement: where stage time goes

- Question: How is the time of the 20 most recent standard stages and 6 integration-verify stages split between implementation, probe, review, fixes, gate waits and disputes?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## Per-column breakdown of `executing` (20 recent standard stages, 6 integration-verify)

**Coverage.** I analysed 20 of 20 standard stages and 6 of 6 integration-verify (IV) stages. The 20 stages come from 6 plans, because that many plans supply the 20 most recent. Stages without a contract-writer session were skipped, so `graph-answers` was excluded as not v2. Three of 57 Codex units had no rollout I could match; they are counted as spawned but have zero duration. That biases implementation, peak and tail slightly.

### Standard stages (minutes)

| stage | tot | orient | impl | probe | review | fix | gate | disp | tail | impls | peak | rounds | gate runs (failed) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| stage-01 | 36 | 0.9 | 9 | 8 | 3.9 | 3.6 | 1.9 | 0 | 19 | 3 | 3 | 2 | 4 (2) |
| codex-accounting | 59 | 0.4 | 13 | 7.6 | 4.7 | 6 | 9.7 | 0 | 32 | 4 | 4 | 2 | 4 (1) |
| stage-02 | 65 | 1.3 | 23 | 5.5 | 7.8 | 18 | 1.5 | 0 | 33 | 6 | 5 | 2 | 2 (0) |
| stage-03 | 87 | 0.5 | 47 | 7.6 | 6.7 | 6.7 | 3.3 | 0 | 25 | 8 | 5 | 3 | 3 (1) |
| stage-04 | 103 | 1.9 | 55 | 7.3 | 7.1 | 9.6 | 1.9 | 2.6 | 31 | 7 | 5 | 2 | 3 (1) |
| stage-05 | 49 | 1.1 | 13 | 7.8 | 6.5 | 5.7 | 0.9 | 0 | 22 | 5 | 5 | 2 | 2 (1) |
| stage-06 | 58 | 1.6 | 16 | 8.9 | 7.3 | 8.5 | 6.6 | 0 | 27 | 10 | 6 | 3 | 2 (0) |
| stage-07 | 48 | 1.9 | 19 | 8.3 | 5.7 | 4.5 | 1.1 | 0 | 21 | 6 | 4 | 2 | 3 (1) |
| stage-08 | 31 | 1.2 | 12 | 5.2 | 2.6 | 2.1 | 1.0 | 0 | 12 | 4 | 3 | 2 | 3 (1) |
| stage-09 | 39 | 0.7 | 13 | 5.9 | 4.0 | 7.8 | 3.0 | 0 | 18 | 7 | 5 | 2 | 3 (1) |
| stage-10 | 37 | 0.7 | 11 | 7.5 | 4.4 | 4.0 | 0.8 | 0 | 18 | 6 | 4 | 2 | 2 (1) |
| stage-11 | 57 | 0.4 | 23 | 7.6 | 6.3 | 7.1 | 0.8 | 0 | 25 | 8 | 5 | 2 | 2 (1) |
| stage-12 | 28 | 0.3 | 6.5 | 8.3 | 3.1 | 4.5 | 0.9 | 0 | 18 | 3 | 3 | 2 | 3 (1) |
| pressure-and-plan-dialog | 43 | 0.4 | 14 | 5.9 | 4.0 | 0 | 11 | 0 | 26 | 5 | 5 | 1 | 2 (1) |
| server-cleanup | 147 | 0.3 | 69 | 4.4 | 8.5 | 4.0 | 30 | 0 | 72 | 3 | 2 | 4 | 3 (1) |
| web-panel | 99 | 0.9 | 37 | 11 | 11 | 9.0 | 22 | 1.5 | 58 | 8 | 4 | 3 | 4 (1) |
| solo-rooms | 202 | 0.9 | 171 | 13 | 9.7 | 33 | 12 | 0 | 9.7 | 10 | 6 | 2 | 2 (1) |
| routing-runtime | 107 | 0.2 | 80 | 8.0 | 3.5 | 13 | 13 | 0.9 | 5.1 | 6 | 4 | 2 | 3 (1) |
| routing-guidance | 38 | 0.3 | 5.9 | 0 | 1.7 | 0 | 5.0 | 1.5 | 8.6 | 3 | 3 | 1 | 2 (1) |
| kept-pass-reuse | 101 | 0.3 | 79 | 8.7 | 5.1 | 16 | 15 | 0.7 | 8.6 | 6 | 6 | 2 | 3 (1) |

### Medians and p90

Percentiles use linear interpolation. "Share" is the column divided by that stage's total, then the median or p90 taken across stages. Columns overlap, so shares do not sum to 100%.

| column | median | p90 | median share | p90 share | share of summed minutes |
|---|---|---|---|---|---|
| total | 57 | 111 | | | |
| contract session (extra) | 8.3 | 20 | 16% | 22% | 14% |
| orientation | 0.7 | 1.7 | 1% | 3% | 1% |
| implementation | 18 | 79 | 36% | 75% | 50% |
| probe | 7.6 | 9.0 | 13% | 21% | 10% |
| review | 5.4 | 8.6 | 10% | 12% | 8% |
| fix | 6.4 | 16 | 11% | 17% | 11% |
| gate wait | 3.1 | 16 | 6% | 21% | 10% |
| disputes (verdict wait) | 0 | 1.5 | 0% | 2% | 1% |
| tail | 21 | 36 | 45% | 58% | 34% |
| main agent uncovered (estimate) | 3.3 | 29 | 7% | 27% | 13% |

| count | median | p90 |
|---|---|---|
| implementers | 6 | 8.2 |
| peak concurrent implementers | 4.5 | 6 |
| longest single worker (min) | 13 | 70 |
| review rounds | 2 | 3 |
| counted gate runs | 3 | 4 |
| failed gate runs | 1 | 1 |
| fix rounds | 1 | 2 |
| all subagents per stage | 10 | 15 |

- **Implementers:** 12 of 20 stages used Claude implementers only. 15 stages used Codex units, which were 54 of 118 implementers. The Claude implementers split into 54 sonnet engineers, 6 opus senior engineers and 4 haiku developers. The Codex units were gpt-6.2-sol (37), gpt-6.1-terra (10), gpt-6.2-astra (4) and gpt-6.3-astra (3).
- **Probe:** one `loom-logic-prober` on opus in 19 stages. `routing-guidance` had none.
- **Review models:** round 1 was opus in every stage; rounds 2 to 4 were sonnet. Rounds: 14 stages had 2, three had 3, two had 1, and one had 4. Findings averaged 5.0 in round 1 and 0.6 in round 2. Reviewers always ran one per round.
- **Gate failures:** 18 of 20 stages had one or more failed counted runs, and every one was followed by another full run. The 10 full-run episodes where the transcript showed no status are covered by the stats counts.
- **Disputes:** 9 of 20 stages filed 22 disputes between them.
- **Tail:** tail minus (probe + review + fix + gate) has a median of 1.1 minutes. The tail is almost entirely those serial steps.

### Integration-verify (6 stages, minutes)

| column | median | p90 | median share |
|---|---|---|---|
| total | 99 | 205 | |
| orientation to first spawn | 0.7 | 3.5 | 1% |
| probe | 11 | 13 | 12% |
| reviewer union | 7.3 | 13 | 6% |
| all subagents union | 43 | 71 | 39% |
| main-agent gate wait | 48 | 154 | 51% |
| gate host wall (stats) | 48 | 86 | |
| verdict wait | 0.9 | 1.4 | 1% |
| main agent uncovered (estimate) | 7.8 | 11 | 8% |

IV stages ran a median of 9.5 subagents, with a peak concurrency of 4. Reviewers were opus, four in parallel for the first round. They had a median of 3.5 rounds, 5.5 reviewers, 6 counted gate runs and 3.5 failed gate runs. 5 of 6 filed disputes. The worst IV stage was `solo-multi-chat` (287 min total, 220 of it gate wait).

### Five slowest standard stages

1. **solo-rooms (202):** implementation took 171 min. One worker, "C2: commands name their session", ran 165 of them. A 33-minute fix round followed.
2. **server-cleanup (147):** implementation was a single 69-minute worker, W2. The tail was 72 minutes, with 30 minutes of gate wait (two 8-to-11-minute full runs plus a static check) and four review rounds. The main agent was idle for about 48 minutes.
3. **routing-runtime (107):** implementation took 80 min, but the longest worker was 35 min, so the span includes waiting between workers. It also had a 21-minute contract session and about 28 minutes of uncovered main-agent time.
4. **stage-04 (103):** implementation took 55 min and the tail 31 min. About 44 minutes were uncovered main-agent time.
5. **kept-pass-reuse (101):** one Codex unit ran 78 min and set the implementation span. A 16-minute fix and 15 minutes of gate wait followed.

(`web-panel` at 99 min was a close sixth, with 58 minutes of tail.)

### Method per column

- **Total:** stats `completed_at` minus `started_at`, so it includes the contract session. Sessions are the transcripts in the stage's worktree directory (project-specific), selected by start time within the stage window.
- **Orientation (estimate):** the first main session's first timestamp to the first implementer spawn. For IV it is the first spawn of any subagent.
- **Implementation:** first implementer spawn to the last implementer end. An implementer is an engineer or developer agent, or a Codex unit, spawned before the first prober or reviewer spawn.
  - Claude agents end at the last line of their subagent transcript.
  - Codex units start at the `loom subagents start` call and end at the rollout's last record, matched by `<stage>/<unit>.md` in the prompt.
  - Peak is a sweep over spawn-to-end intervals.
- **Probe:** union of prober spawn-to-end intervals.
- **Review:** union of reviewer intervals. A round is a cluster of overlapping reviewers.
  - Findings count the `findings` array of the loom-review block in the `SubagentHandback` message.
  - Round models are read from the transcript's assistant `model` field.
- **Fix:** union of engineer intervals spawned after the first prober or reviewer. A fix round is a cluster of those.
- **Gate (estimate):** union of intervals from each `loom check` or `loom stage complete` call (any form) to its result. Background calls end at their task notification. Run counts and failures come from stats `GateStats`, not the transcript. Gate overlaps review and fix.
- **Disputes:** the sum of `loom stage verdict` call-to-result durations. The count is `dispute-*` calls.
- **Tail:** stats `completed_at` minus the last implementer end.
- **Main uncovered (estimate):** main-session wall time minus its overlap with subagent, gate and verdict intervals.
- **Plan-level checks:** Codex rollout files carry timestamps shifted by the machine time zone for some dates, so I matched on whichever clock fell after the spawn.
- **Outputs and scripts:** the scripts and `out.json` were scratch files that were not kept.

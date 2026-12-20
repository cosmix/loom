# Planning omissions log: classes

- Question: Which classes of plan defect does the planning omissions log record, and does it say anything about plan speed, stage count or cost?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

**Scope note.** I read all 4,429 lines. Entries are mostly flat bullets, so counts below are approximate. The log is a defect register. It never measures plan speed, stage count or subagent count, so Sections B and D are thin by nature.

## A. Plan-shape entries

**Added stage or sequencing (more serial)**

- stage-01: "I had to add a third stage (`overlay-contract`) to land the contract first." (:436-437) Also :448: "'disjoint files' is necessary, not sufficient — concurrent stages must also share no NEW symbol."
- source-graph-mechanism: "A wave-1 or parallel worker could hit another's compile error with no rule for it." (:1632)
- token-flow: "Four parallel units shared one crate whose module declarations had no files (E0583)… Now: warm-up, seeded files, waves 1a/1b" (:2014)
- docs-root: "new sequential worker w1b-seams lands every such change with all call sites before w2-w6." (:3361)
- gate-pass-reuse: "Reordered (W1 alone, then W2 beside W3…)" (:3511)
- hosted-live-collaboration: "Stage order inverted… The order is now spike, documents, writing, presence, versions, quality-runs." (:3196)
- Foundation-step additions: :2840 (code-quality-remediation shared-types), :3028 (hosted-foundation), :1454 (knowledge-bootstrap).
- Sibling plans forced serial: :1238 "all three must run serially" (typed-config-values). Similar notes at :1836, :2688 and :3421.

**Parallel collisions, shared state and compile-order**

- Two workers format and lint the whole tree at once (:709-713, web-dashboard). Same for concurrent project-wide bun commands (:938-939, web-terminal) and a double `bun add` (:2885).
- Shared target dir: "Eleven Workflow workers each running cargo on one target dir" (:2678, test-git-support).
- Parallel `cargo build` on a tree both edit (:2305, hook-false-positives).
- Same-wave compile order: "frozen contract files name symbols that another worker creates, so workers' `cargo test --lib` Done-when lines cannot compile" (:2563, model-allocation). Also :2744, :2763, :2821 and :2877 (code-quality-remediation), :3360 (docs-root), :3470 (findings-rethink) and :4148 (pressure-fallback).
- Shared crate, disjoint files: "W1 and W3 share the crate, so 'share no file' did not make wave 2 safe" (:1967, loom-ui-mods). Also :3620 and :2377-2378.
- Parallel stages edit exhaustive matches or literals no stage owns (:3262, :3296, :3279, hosted-rooms).
- Sibling plans collide: :656-662, :1479, :1634 and :3361.
- Wrong stage-split reasoning: "the reason given for the stage split was wrong" (:2570).

**Stage or worker too big, or workers too many**

- "W5 was a single unit owning NINE files against a 540000 ms wrapper deadline… Fix: eleven unit ids" (:1099-1102, typed-config-values).
- "The 370-file import rewrite was briefed… against a 1500 s unit deadline." (:2787)
- "`files:` claiming `loom/**`, `web/**`, `scripts/**` for a stage whose workers own a few dozen named paths" (:1025-1026). Same issue at :1236, :2580 and :3188.

**Ownership and two writers per file**

- D1 and D2 both assigned `rank_source.rs` (:1551).
- W2's brief ordered an `install.rs` split that the plan pinned the other way (:543-546).
- "no stage owned the file" for the ledger (:466-469); "exactly one concurrent stage may" own it (:474).
- Roughly 40 more "unowned test, caller or literal" entries. Examples: :1772, :2012, :2741, :3402, :3430 ("About sixty files… had no owner").
- Per-unit revert "erases the other units' live edits" (:3489, :3657).

**Briefs**

- "Two sub-briefs in one stage… did not compose." (:283-284)
- "Briefs for late stages written against today's tree" (:2746).
- "The contract phase was ignored when writing briefs" (:2744).
- Briefs and plan untracked, so worktrees would be blind: :536-539, :628-633, :1502, :2015, :2760.
- Briefs that contradict the tree or each other: :1186-1197, :2546 and :4401.

## B. Direction of the fixes

| Class | Approx. count |
|---|---|
| Moved a file, symbol or ledger to a single owner, or added it to `files:` | ~45 |
| Added a stage, foundation step, wave or ordering edge (more serial) | ~10 |
| Narrowed `files:` globs | ~6 |
| Added workers or unit ids | ~3 |
| Merged stages | 0 |
| Merged workers | 0 |
| Other (brief rewrites, compile-order notes) | ~20 |

No entry fixes a plan by removing a stage or collapsing sequential stages. The nearest cases are :2459, where two halves "must land together", and :3262, where "Groundwork now moves the chat frame arms into `chat/scope.rs`". Fixes that touch shape either add a serialising step or make ownership finer.

## C. Recurring omission classes (approximate entry counts)

1. **Unverified claim about code** (wrong path, visibility, signature, line anchor, "mirror X"), ~150. :14-16 (`pub(super)` resolver), :1771.
2. **Ownership gap** (a caller, test or literal that no worker owns), ~120. :1772, :2741.
3. **Gate that cannot fail** (passes at base, vacuous filter, glob or grep satisfied by tests), ~110. :354-356 "If it passes today, it is a floor, not a gate."
4. **Prose-only promise with no artifacts, wiring or acceptance**, ~70. :2742.
5. **Canonical gate incomplete** (rustdoc, audit, flake-check, markdown lint, scoped filters), ~60. :1643, :1755-1759. The suite-placement rule, full suite only in integration-verify, recurs too (:1319-1325, :1721-1724).
6. **Cross-plan or sibling overlap, and uncommitted plan inputs**, ~50. :656-662, :536-539.
7. **Environment, sandbox, cwd, timeouts, build order** (web/dist, spawn guard), ~45. :555-557, :1501, :1216-1223.
8. **Size ceiling or maintainability ledger**, ~35. :445-446, :2006.
9. **Frozen-contract compile order versus worker order**, ~25. :2744, :3360.
10. **Behaviour, security and race gaps in the design itself**, a large remainder. :676-681, :3209.

## D. Comments on speed, overhead, parallelism, agent count, cost or rate limits

There is almost nothing. I found no passage on subagent count, token cost, rate limits, desired parallelism or stage overhead as a cost. No operator remark asks for fewer stages or more workers.

Speed-adjacent items are all about gate cost or timeouts:

- "A cold `cargo build --all-targets` in a fresh worktree exceeds the 300 s criterion ceiling" (:555-557).
- "Measured cost on a warm target: 20.2 s" for the full gate, used to reject a scoped test (:666-668).
- sccache off, so "each worktree compiles all 391 lock entries from scratch" against the 600000 ms Bash cap (:1219-1223).
- "`loom stage complete` re-runs uncached acceptance… about 440 to 650 s" (:1881).
- :3548 and :2764 on suite time budgets.
- Gate duplication is declined as the recorded mistake "The Same Suite Ran Once Per Stage, Per Check, Per Judge" (:1321-1325, :1927-1928, :2057, :2295). This is the only pushback in the log against adding overhead, and it targets gate duplication, not stage count.
- Review-team mechanics: "all six ran… but no final report… ever reached the parent session" (:771-774). "Every report arrived cut at about 3000 characters and had to be requested twice." (:3086-3089)
- Stage necessity is mentioned once, as a check from the plan-writer skill: "Does another stage write files this stage also writes?" (:1030-1031).

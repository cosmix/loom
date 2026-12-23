# Stage and Subagent Sizing

Read when: sizing a stage or its worker assignments, setting `subagent_timeout_secs`, or writing a stage description an orchestrator must decompose.

## Subagent response budget (`subagent_timeout_secs`)

Optional, seconds, default **300**. It is how long a stage may go without a heartbeat before the
orchestrator flags it, and the same number is written into the stage's signal so the session knows
the idle budget. The idle threshold reports a possible stall. Verify termination from terminal evidence.

Set it from how long the work legitimately goes quiet, not from how long you hope it takes. A wide
mechanical sweep or a large test run is one long tool call that emits nothing while it works. A
native unit is no such call: the daemon starts it and the session waits on the queue watch. A stage
of small edits should leave it alone.

**Batch independent work.** Independent reads, greps and commands go in ONE message; never issue a
lone Read when the next two files are already known.

In a stage with units, the queue decides when each unit starts. Use the waiting protocol in
`loom-orchestration`, `### Rule 6 — Subagents` under **Outside a daemon-run stage**, when
the session waits for workers it assigns itself.

Consequences for how you write a plan:

- **A stage OMITS `model`/`reasoning_effort` in its YAML by default, so the stage type's configured default applies.** `standard` and `knowledge-distill` default to sonnet at medium effort, `knowledge` to opus at medium effort and `integration-verify` to opus at high effort, as described in `SKILL.md` Section 4. Knowledge-distill also runs single-agent with no subagents. The stage default or override sets the orchestrator's model. A unit's `lane` sets its worker's tier.
- **A unit's `lane` in the YAML sets its worker tier** (a spawn outside the units picks its tier then), following `../../loom-orchestration/SKILL.md#rule-7--model-allocation`; quote applicable rules in the worker brief.
- **"Keep sonnet stages small" becomes "keep each subagent's assignment small."** A stage can be as large as the work genuinely requires; what must stay small is each individual subagent's task — that is what earns it a cheap model and keeps it inside its own context budget.
- A native unit's own failed check queues it one rung up on its provider. A failing test or
  finding in its code after it passed goes to a Claude fix request, which starts on sonnet
  or on haiku with `--mechanical`. Rule 7 covers escalation for manually assigned work.

Write each unit brief with enough detail for its lane. Include the paths to create or edit,
the signatures and wiring involved, a `file:line` pattern to follow, the error-handling approach,
and a focused test command. If the brief cannot pin a decision, ground the seam in Section 1
of `SKILL.md` before assigning the lane.

```yaml
# GOOD stage description and a haiku unit with a fully specified brief
- id: add-retry-logic
  description: Add bounded retries to the HTTP client.
  units:
    - id: retry-policy
      owns: [src/http/client, tests/http/retry]
      brief: doc/plans/briefs/http-retry/retry-policy.md
      lane: haiku
      check: ["pytest tests/http/retry"] # or: go test ./tests/http/retry/... | bun test tests/http/retry
      facts: {settled: true, mechanical: false, risk: none}
```

The brief specifies three attempts with a fixed delay, retries only a transient timeout,
propagates the final error, names the test that counts attempts, and gives its command.
Choose a higher lane when an open decision needs investigation, such as a retry budget shared
by streaming callers.

**Size Claude assignments by independent piece.** About 400,000 tokens is a ceiling, not a target. Measured sonnet workers peak at a median of 86,000. A spawn costs about 28,000 tokens of boot and a brief: small beside a stage, and never the reason to make one worker do two independent pieces in turn. Pieces that can run at the same time each get a worker; two share a worker only when they must run in order, edit one file, or one is the mechanical companion of the other. Split a worker expected to run past about 30 minutes. Send all findings of one review round to ONE fix worker before one re-review. Past about six workers in one stage, add a stage beside it behind the skeleton. Native unit sizing uses the measured model rates, context and deadline in `codex-implementers.md`.

**Estimate the critical path in minutes.** The slowest worker chain, plus the logic probe, plus one review round and its fixes; past 90 minutes the stage is split at a seam or its description says why not (`SKILL.md` Section 4).

**Bookend defaults.** Knowledge-bootstrap defaults to opus at medium effort and knowledge-distill to sonnet at medium effort. Integration-verify defaults to opus at high effort. All three omit `model`/`reasoning_effort` unless deliberately overridden (`SKILL.md` Section 4). Knowledge-distill runs single-agent with NO subagents.

## Estimating a stage's context

Estimate against what actually accumulates in the orchestrator's own context: the brief itself,
every file the stage must read, each subagent's RETURNED REPORT, and the verification output all
land there and stay. A stage that fans out to six subagents pays for six reports — decomposing work
into more subagents lowers what any ONE of them holds, and raises what the orchestrator itself
accumulates reading their results back. Reading is the lever the plan controls: a range the
orchestrator reads stays in its context for every remaining turn, while the same range read by a
worker from its brief is paid once, at the worker's rate, in a context discarded when it reports.

A handoff is expensive: it discards a session with full context already loaded and hands the
successor a document to rebuild from, one that can run to tens of kilobytes. Weigh that cost at the
moment you size the stage.

## Follow-ups to a finished subagent

Never message a finished subagent. Each such message re-writes its entire conversation at the
cache-write rate. A follow-up is a fresh spawn whose brief quotes the previous report.

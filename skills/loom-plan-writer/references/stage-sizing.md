# Stage and Subagent Sizing

Read when: sizing a stage or its worker assignments, setting `subagent_timeout_secs`, or writing a stage description an orchestrator must decompose.

## Subagent response budget (`subagent_timeout_secs`)

Optional, seconds, default **300**. It is how long a stage may go without a heartbeat before the
orchestrator flags it, and the same number is written into the stage's signal so the session knows
the idle budget it is being measured against. It is NOT the `--timeout` handed to `loom subagents
watch`: that stays long (3600) so one background watch covers the whole wait, while this budget is
only the idle threshold for reporting a stall, not proof of death.

Set it from how long the work legitimately goes quiet, not from how long you hope it takes. A wide
mechanical sweep or a large test run is one long tool call that emits nothing while it works. A
native unit is no such call: the daemon starts it and the session waits on the queue watch. A stage
of small edits should leave it alone.

**Batch independent work.** Independent reads, greps and commands go in ONE message; never issue a
lone Read when the next two files are already known.

Checking on subagents is the `loom-orchestration` skill, `## Rule 6 — Subagents` ("Checking on
subagents: foreground `Agent` calls for a Claude-only wave, one owned `loom subagents` wait otherwise, never a poll loop"), and that block is
canonical: it carries every exit code of the wait and what to do on each. Read it there instead of
restating it in a stage description. What bears on the plan: **subagents are ONE-SHOT** — brief
completely, spawn a Claude-only wave as foreground parallel `Agent` calls, and for background spawns run ONE background `loom subagents watch --worker claude:<agent-id> --timeout 3600`, distinguish exit 0 success, 2 deadline (not death), 3 failure or cancellation, 4 existing
wait (no second monitor), 5 unknown identity or evidence (never success), and 6 a hung worker
(stop it, re-delegate the remainder), harvest each terminal report once, and let the subagents
end; no stage needs a poll loop. In a stage whose signal lists units, spawn what the queue names,
as named (the orchestration skill, Rule 6, which gives the queue watch's own exits).

**Never message a finished subagent.** Each such message re-writes its entire conversation at the
cache-write rate. A follow-up is a FRESH spawn whose brief quotes the previous report.

Elapsed time alone is still never evidence of death.

Consequences for how you write a plan:

- **A stage OMITS `model`/`reasoning_effort` in its YAML by default, so the stage type's configured default applies.** `standard` and `knowledge-distill` default to sonnet at medium effort, `knowledge` to opus at medium effort and `integration-verify` to opus at high effort, as described in `SKILL.md` Section 4. Knowledge-distill also runs single-agent with no subagents. The stage default or override sets the orchestrator's model. A unit's `lane` sets its worker's tier.
- **A unit's `lane` in the YAML sets its worker tier** (a spawn outside the units picks its tier then), following `../../loom-orchestration/SKILL.md#rule-7--model-allocation`; quote applicable rules in the worker brief.
- **"Keep sonnet stages small" becomes "keep each subagent's assignment small."** A stage can be as large as the work genuinely requires; what must stay small is each individual subagent's task — that is what earns it a cheap model and keeps it inside its own context budget.
- **ESCALATION RULE: a failure against clear acceptance moves the task up one tier, haiku, sonnet, opus at effort medium, opus at effort high, with every attempt and its evidence in the new brief. A native unit's own failed check goes one rung up on its own provider; a failing test or finding in its code found after it passed goes to a Claude fix request, starting at sonnet (haiku with `--mechanical`), and never returns to that lane.** Only after an opus implementer fails at effort high does a `loom-advisor` (fable) subagent diagnose (narrow scope, full detail, advice returned); its diagnosis goes back to an opus implementer. That is rare.

**The plan author still writes to sonnet-level detail — it now feeds the orchestrator's decomposition, not a sonnet worker's own literal execution.** Subagents follow what THEY are told literally; they don't infer intent, resolve ambiguity, or discover integration points. A vague stage description makes the orchestrator guess at decomposition, pick the wrong pattern for a subagent, or hand a subagent an underspecified task that produces stubs. Every stage description MUST include enough detail for the orchestrator to turn it into precise subagent assignments:

1. Exact file paths to create/modify (not globs).
2. Function/struct signatures to implement (name, params, return).
3. Existing patterns to follow — specific `file:line` ranges to read and replicate. **"Mirror X exactly" caveat:** name the property the new code must NOT copy and why. Mirroring is wrong the moment the new thing differs from X in a property X's code depends on (an auth-scoped cache reset, a store/provider the assertion needs, an ARIA role) — a literal executor copies the mismatch.
4. Step-by-step subtasks as instructions, not goals ("add field X to struct at line Y").
5. Integration wiring — which `mod.rs`/registry/route/test to update.
6. Error-handling approach — follow the target project's established stack; name which typed error
   callers match, where application-boundary context is added, and what is logged. Do not introduce a
   second general-purpose error framework for local convenience.

**If you cannot write that level of detail, that is usually a planning gap — go back and ground the seam (`SKILL.md` Section 1), then write it.** The orchestrator's own judgment can absorb some ambiguity a directly-executing subagent could not, but an underspecified stage still costs more in orchestrator decomposition time and subagent rework than the planning effort saves.

```yaml
# GOOD stage description — everything a haiku subagent needs, handed to it
# by the stage orchestrator; small enough to be ONE subagent's task
- id: add-retry-logic
  description: |
    Add retry logic to HttpClient in src/http/client.rs.
    1. Create src/http/retry.rs with a RetryPolicy struct (max_retries: u32 = 3,
       base_delay: Duration = 500ms, max_delay: Duration = 30s) and
       delay_for(attempt) using exponential backoff w/ jitter — follow
       src/backoff.rs:12-35.
    2. Add retry_policy field to HttpClient (client.rs:45); wrap send()
       (client.rs:78-95) in a retry loop catching 429 and 5xx.
    3. Wire `pub mod retry;` into src/http/mod.rs.
    4. Use thiserror for errors, matching src/http/error.rs.
    Spawn ONE loom-software-developer (haiku) subagent with this same detail;
    review until clean, then read `loom check <stage-id>`; commit.
```

Give this task to `loom-software-engineer` only if a decision stays open that the description
cannot settle, such as how the retry budget interacts with streaming callers.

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

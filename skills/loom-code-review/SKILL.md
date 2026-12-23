---
name: loom-code-review
description: Comprehensive code review covering correctness, maintainability, performance, security, and best practices.
allowed-tools:
  - Read
  - Grep
  - Glob
  - Bash
triggers:
  - review
  - code review
  - PR review
  - pull request
  - check code
  - audit code
  - request changes
  - comment
  - LGTM
  - nit
  - blocker
  - code quality
  - best practice
  - architecture review
  - design review
  - security review
  - infra review
---

# Code Review

Review the requested change and its affected behavior. Prioritize correctness, security,
expected load, useful tests and maintainability. Give concrete findings and the smallest
adequate repairs; disclose consequential gaps in what you checked.

## Method

1. Read intent and locate the affected flow: entry points, callers/callees, state, tests,
   fixtures and config. Use source-graph queries where available, then targeted reads.
2. Trace success and failure paths beyond the diff. Confirm new preconditions are enforced
   and changed defaults, signatures or formats reach every consumer.
3. For changed logic in a logic-risk area (parsing, serialization and formats; state machines
   and lifecycle transitions; trust, permission and authorization decisions; check-then-use;
   numeric width, boundary and unit rules; concurrency, retry and partial failure; a rule
   applied to a sibling case), name the invariants it must keep, a supplied `INVARIANTS:` line
   first. Check each against the code as a short proof. A step the code cannot discharge is a
   finding candidate whose scenario names the concrete input or state.
4. Establish expected load from repository/deployment evidence. Check concurrency and resource
   growth against it; state assumptions that affect a finding.
5. Apply the four lenses below, including missing tests and error handling.
6. Reconfirm each finding: the caller exists, the input/state is possible, and the cited code
   produces the consequence. Search for an existing guard or test that already handles the
   case; report one finding per root cause. Include a concrete scenario or violated requirement
   and a repair.

For a requested repository audit, map entry points and data flows first, then inspect the
highest-risk paths deeply. Report unexamined areas; do not page every file.

## Four lenses

- **Correctness:** boundary values, parsing, cleanup on early returns, idempotency, retry safety,
  races, lock ordering and compatibility. Check-then-use: a check on one copy of a resource and a
  use of another. A rule written for one case and applied to a sibling case. Follow errors through
  callers.
- **Security:** validation at trust boundaries, authorization, injection, secret exposure and
  data-loss prevention. Preserve these and accessibility when simplifying. For substantive
  auth/crypto/payment or trust-boundary changes, use `loom-security-audit` or `loom-threat-model`
  through `loom-skills`; a routine review does not establish security assurance.
- **Performance:** unbounded state, query-per-item patterns, repeated work and allocation on
  hot paths. Ground scale claims in expected inputs and deployment; speculative scale is a suggestion.
- **Maintainability:** remove unnecessary options, wrappers and duplication. Prefer an existing
  project facility, then standard/platform facilities or installed dependencies. Name the reuse
  target and verify its contract. Search callers, config and dynamic references before declaring
  code unused. Preserve project boundaries; avoid abstraction for hypothetical consumers.

## Probing

When you can execute code (this skill's `allowed-tools` include Bash; the `loom-code-reviewer`
agent has no Bash), turn each undischarged proof step into a concrete probe in a scratch
directory outside the tree (`${TMPDIR:-/tmp}/loom-probe/`), run it, and report observed vs
expected. Inside a loom stage this is the `loom-logic-prober`'s job: the reviewer runs no probe
and reads its `## Probe Report`.

## Frontend changes

Apply this step when the diff touches UI code: components, templates, styles, client-side state or user-facing strings, in any framework.

1. **No duplicate user feedback.** Trace each user-facing event (an error, a success, a confirmation, a loading state) from where it is raised to every place that renders it. One event gets one message in one place. Findings: an inline error and a toast for the same failure, a caller and a callee that both notify, two handlers that each show a toast, a dialog that repeats a banner's text.
2. **No duplicate controls or components.** The same action offered twice in one view, or a new component, hook, helper or style rule that re-implements one the project already has. Search for the existing facility and name it with `file:line`.
3. **No duplicated strings or logic.** A label, message or validation rule written out in several places instead of one constant, translation key or shared function; state, fetching or formatting logic copied between components.
4. **Project conventions.** Before judging, find the project's own conventions: its component library or design system, theme tokens or CSS variables, styling approach, i18n setup, accessibility patterns, file layout and naming, lint and formatter config, and any conventions in `doc/loom/knowledge/conventions*` or a design document in the tree. A change that departs from one (a hard-coded colour where tokens exist, a hand-rolled control where the library has one, a literal string where the project translates, a file outside the layout the rest follows) is a finding whose `rule` cites the convention and where it is defined.

## Tests and evidence

Changed risky logic needs a test that fails on a plausible wrong implementation: parsers,
branches, data writes, money, security, concurrency and bug fixes deserve particular attention.
Prefer extending existing tests. Trivial edits need no ceremonial tests. Inspect failure
assertions and external-call timeout/error handling; a passing suite alone proves neither.

Follow the task's verification boundary. A read-only review can inspect tests but must not
claim they ran. Stage implementers test only their own code and module; the stage's main agent owns the gate,
which runs through `loom check <stage-id>`.

## Loom stages

- **Silent failure:** investigate exit 0 with failure evidence on stderr, partial downloads,
  sandbox denials, swallowed errors and stale evidence.
- **Wiring:** follow the real entry point to the changed behavior. A declaration, import or
  isolated unit test does not prove registration, mounting, dispatch or execution.
- **Dependencies:** confirm required packages/data/services exist; a manifest or config entry
  alone does not establish availability.
- **Probe report:** when the change touches a logic-risk area or the stage description carries an
  `INVARIANTS:` line, the `loom-logic-prober` runs once, beside the queued unscoped review (or the first review round in a stage without a queue); its report reaches the fix worker and the follow-up reviewer. A confirmed
  probe in its `## Probe Report` is a finding unless reading the code refutes it; a refuted one is
  a suggestion that cites the refuting `file:line`. Unconfirmed entries are judged by reading.
- **Review protocol:** the `loom-code-reviewer` agent's `loom-review` schema governs stage
  output. Every recorded finding blocks completion except a `minor` one, which loom records as a
  `[minor]` suggestion; suggestions do not block.
  Classify taste or unproven concerns as suggestions, and account for all open finding IDs.

## Findings and verdict

Outside the stage protocol, use these severities:

| Severity | Gate? | Evidence |
| --- | --- | --- |
| BLOCKER | Yes | Security exposure, data loss, crash or corruption |
| SILENT_FAILURE | Yes | Reported success despite an actual failure |
| CRITICAL | Yes | Concrete incorrect behavior in a reachable scenario |
| MAJOR | No | Substantiated maintainability debt or a missing test for a real risk |
| MINOR / nit | No | Optional style or small optimization |

Lead with findings ordered by impact; omit empty groups. For each, give `file:line`, the
trigger, wrong outcome or violated requirement, and the smallest adequate fix. Distinguish
established defects from assumptions. A known limitation needs a finding when current
requirements exceed it; otherwise retain its limit and revisit condition.

End with approve / approve-with-comments / request-changes and material unchecked areas.
Do not manufacture nits, praise, line-savings estimates or a larger redesign to fill a report.
In a Loom stage, put this human-readable material before the required final `loom-review` block.

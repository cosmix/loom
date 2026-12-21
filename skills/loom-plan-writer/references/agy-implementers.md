# Agy Implementers

Agy is a third implementation lane beside Claude and Codex. It follows every rule of
[Codex Implementers and Lane Choice](codex-implementers.md); this file holds only what differs.

## Availability

`loom agy status` reports whether the lane can run on this machine: the `agy` CLI is found, the
worker boundary qualifies, and loom's own agy login is signed in. The operator signs loom in once
with `loom agy login`; loom never uses the operator's own agy login. `loom agy status --live`
runs one small confined prompt to prove the login works. A stage that lists agy on a machine
where the lane is unavailable still runs: its signal sends the agy work to Claude. The lane is
measured on Linux; macOS is untested.

## Models and tier words

| Tier word | Model | Effort | Use for |
| --- | --- | --- | --- |
| `agy helium` | gemini-helium | high | implementation, integration tests, boilerplate, scaffolding, simple unit tests |
| `agy neon` | gemini-4-neon | medium | a substantial well-specified unit, or a helium unit that failed once |
| `agy carbon` | gemini-4-carbon | high | when the lower tiers fail the piece, or when the user or the plan asks |

A worker-table row may start at `agy helium` wherever it could start at `codex terra`, and moves
to `agy neon` where it would move to `codex sol`. `--effort xhigh` follows the Codex rule: only
for a unit the plan marks as algorithmically hard (gemini-4-carbon accepts efforts up to high).

## Sizing

Each agy job starts near 13,000 tokens before any work. No per-change time or token rates are
measured for agy: size a helium unit like a terra unit and a neon unit like a sol unit, one
concern per job, inside the same 1500 s deadline. Codex and agy units share the 6 running
workers and 32 queued jobs of a stage.

## When to list agy

List agy in `implementers` when the stage has well-specified pieces and the operator has the
lane. Judge each piece against every licensed lane by its nature and each lane's quota. List
every lane the stage uses; order is informational and no lane is first or default. The stage
types that omit codex omit agy too.

## What an agy unit must not get

The Codex exclusions apply unchanged: no verification, review, planning, unknown-cause
debugging, open-ended exploration across modules, failing-test convergence, and no fix in code
a native worker wrote (that goes to `loom-software-engineer`). Its brief names no path under
`.loom/work/` and no git step. Agy reads loom's AGENTS.md doctrine as its rules file, never
CLAUDE.md or doc/loom/knowledge/: quote in the brief any rule the unit needs.

## Starting a unit

`loom subagents start --provider agy --unit-id <unit-id> --brief <absolute path> --model gemini-helium --effort high`.
The worker selector is `agy:<unit-id>`, and `--after` chains across lanes
(`--after codex:<unit>` or `--after agy:<unit>`).

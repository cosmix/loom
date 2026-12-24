# Agy Implementers

Agy is a third implementation lane beside Claude and Codex. It follows every rule of
[Codex Implementers and Lane Choice](codex-implementers.md); this file holds only what differs.

## Availability

`loom agy status` reports whether the lane can run on this machine: the `agy` CLI is found, the
worker boundary qualifies, and loom's own agy login is signed in. The operator signs loom in once
with `loom agy login`; loom never uses the operator's own agy login. `loom agy status --live`
runs one small confined prompt to prove the login works. A stage that lists agy on a machine
where the lane is unavailable still runs: the daemon places a first attempt on another licensed provider with room (else Claude) and a retried unit on Claude. The lane is
measured on Linux; macOS is untested.

## Models and tier words

| Tier word | Model | Effort | Use for |
| --- | --- | --- | --- |
| `agy helium` | gemini-helium | high (medium if `mechanical`) | implementation, integration tests, boilerplate, scaffolding, simple unit tests |
| `agy neon` | gemini-4-neon | medium | a substantial well-specified unit, or a helium unit that failed once |
| `agy carbon` | gemini-4-carbon | high | when the lower tiers fail the piece, or when the user or the plan asks |

The efforts shown are the built-in ones: the `lanes.agy_*_effort` config keys change them, and a
unit's own `effort` key comes before both.

A unit may start at `agy helium` wherever it could start at `codex terra`, and moves
to `agy neon` where it would move to `codex sol`.

## Sizing

Each agy job starts near 13,000 tokens before any work. No per-change time or token rates are
measured for agy: size a helium unit like a terra unit and a neon unit like a sol unit, one
concern per job, inside the same 1500 s deadline.

## When to list agy

List agy in `implementers` when the stage has well-specified pieces and the operator has the
lane. Judge each piece against every licensed lane by its nature, and license accordingly. List
every lane the stage uses; order is informational and no lane is first or default. The stage
types that omit codex omit agy too.

## What an agy unit must not get

The Codex exclusions apply unchanged: no verification, review, planning, unknown-cause
debugging, open-ended exploration across modules, failing-test convergence, and no fix in code
a native worker wrote (that goes to `loom-software-engineer`). Its brief names no path under
`.loom/work/` and no git step. Agy reads loom's AGENTS.md doctrine as its rules file, never
CLAUDE.md or doc/loom/knowledge/: quote in the brief any rule the unit needs.

## Lane and rung

A unit starts on the agy lane its plan names, and the daemon starts it. `loom subagents status --worker agy:<unit-id>` shows its state, and the same selector names it in `result`, `message` and `cancel`. A unit whose own attempt fails is queued again one rung up (helium, neon, carbon); a fix of its work goes to a Claude worker.

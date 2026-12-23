# Retired phrases of plans 1 to 4

The list class K4 of [common.md](common.md) searches for: 158 fixed strings, one per line in the fenced `text` blocks, no string twice. The finished plan files they come from are ignored by git, so a stage worktree does not hold them. This file replaces every read of one. The strings were copied from those files and from the contract tests of the same stages at a70818d95.

A phrase is a search string and no order to delete. Several are short or common words: read each hit in its sentence. A string of fewer than 12 characters enters the retired list only as the longer sentence a hit came from. The contract tests build their phrases with `concat!`, so a search does not match them.

## Plan 1, tail and shape, stage `doctrine`

The search list of the stage's description (its line on the work after the waves), decisions E1 to E5, and the literal of decision A1 that closes it.

```text
STAGES ARE EXPENSIVE
as FEW subagents
Stage Necessity Test
Group small tasks into ONE subagent
four or more
beside the final review
Never run a second full
Ending your turn gets you replaced
returns its verdict
first implementations only
before the first review round
kept pass
vouch
same pieces as terra
FULL canonical gate VERBATIM
[--contract <
```

The retired lists of the stage's eight contracts, read in `loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs`, without the strings above.

```text
AS FEW SUBAGENTS
1.25 times
Merge task B
as few subagents as possible
as few workers as the work allows
Group small tasks into one member
gpt-6.3-astra or gpt-6-luna
Use gpt-6-luna only
`codex astra` or `codex luna`
`gpt-6.3-astra` or `gpt-6-luna`
write first implementations only
writes first implementations only
once beside the final
no `loom check` runs between
refuses a full run earlier
loom refuses it earlier
ONCE, beside
criteria are re-checked with
the daemon starts the full check
runs again only what a change
the review runs beside it
as soon as the contract tests compile
Continue to the re-review, then
acceptance criteria pass AGAIN
Give reviewers the check summaries
The gate is one `loom check`
one `loom check` is the gate
A session that ends its turn instead is replaced
then waits with `loom stage verdict <stage-id>
a failing rerun starts a fresh session
stays in `NeedsAdjudication` with no session
--contract <id>
repeat `--contract <id>`
Copy the repo's FULL canonical gate VERBATIM
must include every repo-wide gate
before the first review and the one
into the first reviewer brief
```

## Plan 2, verification core, stage `doctrine`

The three negated searches of the stage's acceptance, over the doctrine surfaces.

```text
Run the tests for the code you wrote
Run the tests for the code YOU wrote
subagent-verify
test their code and module
Test workers' code and module
never satisfies the review gate
never satisfies the gate
full-change review round
scoped rounds do not count
scoped review rounds are not counted
matches the worktree
matches the tree
matches the current state
matches the current change fingerprint
changed since the previous round
files changed since that round
forty-four base configuration keys
Forty-one of the forty-three
The hook does not enforce that
no opt-out environment variable
The orchestrator runs the unit's tests after it returns
```

Retired by the stage's contracts and in no acceptance search, read in `loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs`. `jobs at once` enters the retired list only as the longer sentence a hit came from.

```text
matches the current worktree
scoped round do not count
two host jobs
DEFAULT_SLOTS
jobs at once
```

## Plan 3, compiled plans, stage `doctrine`

One search each in the stage's acceptance.

```text
Every row of a worker table
TABLE naming every worker
Files owned | Shared context
Worker-table example:
Hierarchical worker table
Include a file-ownership
wave tables say
Every row starts at haiku
scan for `EXECUTION PLAN`
With an `EXECUTION PLAN`
assign it to a FOUNDATION
beside the foundation worker
FOUNDATION worker that finishes
A compile-order dependency
exclusively owns every pre-existing
goes to a foundation member
before any implementation
implementation session after
The implementation session
A contract session wrote
contract session writes them
The contract session writes
starts the implementation
one costs contract-session
frozen before implementation
Contract session: write the
no stage owns a ledger on
integration-verify   (ALWAYS
after all feature stages
Bookends ordered
IV runs the full suite
Integration-verify lists
### Integration Verification
from every implementation
Every contract test must fail now
Every contract must fail now
separate contract session
```

Retired by the stage's contracts and in no acceptance search, read in `loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs`.

```text
is a FOUNDATION STEP
a foundation step within
```

## Plan 4, native units and admission, stage `doctrine`

The two negated searches of the stage's acceptance, over `README.md` and the plan-writer skill.

```text
start --provider
32 queued
six workers
cap of 6
Up to 6
xhigh
--after codex
```

The list of its contract `retired-start-commands-are-absent-from-every-surface`, read in `loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs`. It holds the sentences stage `admission` left for the doctrine stage.

```text
loom subagents start --provider
--after codex:
--after agy:
CHAIN a unit's ordered jobs
at most 6 running workers
up to 6 workers at once
Up to 6 jobs run at once
Up to 6 units at once
At most 6 units run at once
none of the 6 slots
6 running and 32 queued
is refused (exit 3). Fixes go to a Claude worker
full (unscoped) review round
native worker <unit-id> admitted as
start it only after `loom request status`
directs the choice
directs lane choice
when Claude is at 75% or more
at most one routing line
With Claude under pressure, recommend
`Routing:` line
--worker claude:<agent-id> --worker codex
per Claude subagent in the wave
WAIT with ONE background
waves follow real dependencies
Never slice a list of jobs into waves
Never slice a list into waves
PARALLEL FAN-OUT
reroutes terra- and sol-tier work to sonnet
--effort xhigh
start N codex units
only the stage's main agent can start one
```

Named for this plan before plan 4 ran, and gone from the template since.

```text
re-split overruns against the partial tree
```

"2-level hierarchy" is no retired phrase: plan 4 kept it, and the orchestration skill uses it for a session outside a daemon-run stage.

## Hits outside tests at a70818d95

Searched with `rg -n -F` over the two templates, `README.md`, `skills/`, `agents/`, `commands/`, `loom-hooks/`, `loom/src` and `web/src`. Every phrase that is not named here has no hit outside a test.

| Phrase | Where | Reading |
| --- | --- | --- |
| `starts the implementation` | `loom/src/commands/stage/contracts.rs`, the text of the freeze ("then freezes them and starts the implementation session") | a member outside every unit's files: the stage session starts beside the contract writer. `integration-verify` decides it |
| `[--contract <`, `--contract <id>` | `README.md`, the plan-writer reference on version 2 contracts, `loom/src/commands/stage/contracts/restore.rs` | command syntax the CLI has: kept where its help shows the flag |
| `vouch`, `kept pass` | `README.md` (an identity provider), comments of about nine files under `loom/src`, and `loom/src/host_verify/wait_report.rs` for `kept pass` | the verb in its ordinary sense; read the comment in `loom/src/context/extract/rust/macro_calls.rs` and the one in the wait report against the gate as it is |
| `jobs at once` | `skills/loom-background-jobs/SKILL.md` | scheduled jobs of an application: another meaning, kept |
| `six workers` | the plan-writer skill and two of its references | the authoring guidance on a stage's size, which stays |
| `xhigh`, `--effort xhigh` | `README.md`, `agents/loom-advisor.md`, the plan-writer reference on converting worker tables, the code of the pressure options, settings and statistics | an effort value the program supports, and the migration text common.md rule 6 keeps |

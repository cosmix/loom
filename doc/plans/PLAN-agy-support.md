# Plan: agy Support (Native Worker Lane, Pressure Reviewer, Quota and Accounting)

Implements: none

## Overview

agy is Google's Antigravity command-line agent. It runs the Gemini model families
`gemini-helium`, `gemini-4-neon` and `gemini-4-carbon`, speaks the Agent Client Protocol over
stdio (`agy acp`), has a one-shot print mode, and reports its subscription quota with
`agy usage --json`. This plan gives agy the place Codex has in loom, and nothing more: agy is a
worker lane and a reviewer that loom drives. It never drives a stage, and it is not a stage
review gate.

After the plan, a stage that lists `agy` in `implementers` can start agy workers with
`loom subagents start --provider agy`; they run inside loom's own native-worker boundary on
Linux and macOS under the limits Codex workers have, and the main agent steers, cancels, watches
and harvests them with `agy:<unit-id>` selectors. The stage signal, `CLAUDE.md.template`, the
orchestration skill and the plan-writer skill teach the lane. `loom pressure` and the planner's
pressure run gain an agy reviewer beside Codex, and `loom ask` gains `--backend agy`. agy's
quota is polled, kept in history and shown in the `## Model Budget` section, the TUI and the web
meters. agy worker tokens are counted in the live token flow, plan and global statistics,
`loom usage` and the job views. The operator signs in once with `loom agy login` and checks the
result with `loom agy status --live`.

The plan has six implementation stages and the two closing stages. The first stage builds the
agy module, the login and run homes, and a boundary that no longer assumes Codex; it is reviewed
and merged before anything uses it, because it handles a credential. The second adds the worker
lane. The third and fourth run side by side on disjoint files: guidance text, and the reviewer
and ask backends. Quota and accounting follow, one after the other, because every stage that
edits the web dashboard rebuilds the committed `web/dist` bundle.

No stage and no acceptance criterion runs a real agy: criteria run in a confined runner with no
network, and a stage session is itself sandboxed and holds no login. Everything is proven
against scripted peers and recorded output shapes measured from agy 1.6.0. What needs a signed-in
agy, a daemon or a Mac is listed under "After the run" as the operator's checklist.

## Goals

- `loom agy login` signs agy in to a login home that loom owns; `loom agy status [--live]` reports
  the binary, the sign-in state, the lane verdict and, with `--live`, one confined prompt.
- Every agy process loom starts for a model call runs inside loom's native-worker boundary, with a
  private state directory that receives a copy of the login token and is thrown away afterwards.
  The login home is never readable inside a boundary, and no stage or planning session can read
  the agy tree (login, run copies, leases).
- The native-worker boundary takes a provider launch description; the Codex launch (argv, mounts,
  environment, Seatbelt profile) stays byte for byte what it is.
- `implementers` accepts `agy`. `loom subagents start --provider agy --model <gemini-helium|gemini-4-neon|gemini-4-carbon> --effort <e>`
  is admitted under the shared limits (6 active and 32 queued per stage, 1500 s deadline, 262,144-byte
  brief, first implementations only), supervised over ACP, and ends with a report or a
  `TIMED OUT: partial work` hand-off.
- The stage signal carries a `## Agy Implementers` section for stages that list agy; doctrine,
  plan-writer skill and README name the lane; no surface calls any lane first or default.
- `loom pressure` and the planner run an agy review (default `gemini-4-carbon` at effort
  `high`) in the same round as Claude's and Codex's, and `/address` folds in whichever reviews
  exist. `loom ask --backend agy` answers through one confined print run.
- agy's five-hour and weekly quota appear wherever Claude's and Codex's do, only once a reading
  exists, and the Model Budget routing text accounts for agy.
- agy worker tokens appear wherever Codex worker tokens do, under a lane and provider of their own.
- Defaults and configuration: workers have no configured model or effort. The documented pairs
  (`gemini-helium` at effort `high`, substantial units `gemini-4-neon` at effort `medium`) are
  recommendations, and every `loom subagents start` passes `--model` and `--effort`. `loom ask
  --backend agy` uses `gemini-helium` by default with an overridable `--model` and a fixed effort
  (`low`), and has no configuration key. Only the pressure review has configuration:
  `pressure.agy_model` (default `gemini-4-carbon`) and `pressure.agy_effort` (default `high`),
  overridable per run with `--agy-model` and `--agy-effort`.

Non-goals, each recorded as a concern by the knowledge-distill stage:

- agy as a stage driver or orchestrator, an agy code reviewer, an agy stage review gate.
- An agy backend for plan summaries. Sealing a summary takes a lock file inside the planning
  runtime directory, and the boundary grants only whole directories as writable; granting that
  directory would expose other sessions' launch scripts and permission answers to a model.
- Counting one-shot agy runs (pressure review, `loom ask`, quota reads, status probes) in the token
  flow, plan statistics or `loom usage`. Codex one-shot runs are not counted there either.
- Migration of stored data. The token checkpoint and the plan-statistics record each gain an agy
  column and a new version; an old checkpoint is discarded and a plan record archived before the
  change is rejected by the statistics view, as the project's no-migration rule has it.
- Copying a refreshed token back into the login home. A token a model-driven process could write
  must never replace the operator's login.

## What Was Measured

Measured on Linux with agy 1.6.0, with trivial prompts on `gemini-helium` at effort `low`:

| Fact | Status |
| --- | --- |
| `agy acp`: initialize, `session/new`, `session/set_model`, `session/prompt`, `session/update` kinds, `session/cancel`, a second prompt pre-empting the first, permission requests, exit on stdin EOF | Measured |
| The `usage` object of a `session/prompt` response is per prompt; thought tokens are part of output; cached reads are outside input | Measured |
| Print mode with the prompt on stdin (`--input-format stream-json --output-format stream-json -p ''`), its last `result` event, and that agy cuts a prompt of 300,000 bytes | Measured |
| `agy usage --json` bucket ids, an integer fraction for a full bucket, an absent reset time | Measured |
| Token file names under the state directory; `AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1` makes agy look for them; `ANTIGRAVITY_GEMINI_DIR` moves nothing | Measured |
| agy inside a sandbox built like loom's Linux boundary (no network but an allowlist proxy, read-only system, only its state directory and the worktree writable): status, a print run, an ACP session that wrote a file and ran a command | Measured, with the operator's desktop-keyring login reached over D-Bus for the probe only |
| Three hosts suffice (`daily-cloudcode-pa.googleapis.com`, `www.googleapis.com`, `oauth2.googleapis.com`); three more that agy calls can be refused without effect | Measured |
| A token file written by `agy login` in file-token mode, copied into a fresh state directory, authenticates a run | Not measured: needs an interactive login into a loom-owned home |
| Whether a refresh inside a run invalidates the login home's token | Not measured |
| Anything on macOS | Not measured |
| agy 1.6.1 (installed on the authoring host) adds a shared-server mode: `--server`, `--no-server`, `agy server`, `AGY_ENABLE_SHARED_SERVER` | Not measured; every other fact was measured on 1.6.0 |

The token, refresh and macOS rows are why the operator's checklist under "After the run" starts with
`loom agy login` and `loom agy status --live`, and why the first stage is a checkpoint of its own.

## Decisions

1. **Provider id.** `agy` everywhere: `implementers`, `--provider`, the `agy:` selector prefix,
   config keys, lane and provider names on the wire. The display name is "Agy".
2. **One enforced boundary.** agy's own sandbox can be bypassed by the model, so loom does not
   rely on it. Every agy model process runs inside loom's native-worker boundary with
   `--dangerously-skip-permissions`; the flag is passed only there. No nesting qualification is
   needed, unlike Codex.
3. **A login home loom owns.** `loom agy login` runs `agy login --no-browser` with file token storage
   forced and `HOME` set to `<loom user dir>/agy/home`. The operator's own agy login and desktop
   keyring are never read.
4. **Private run state, copied in, never copied back.** Each run gets `<loom user dir>/agy/runs/<run id>/`
   holding the two token files and, for a worker, the rules file. On Linux its state directory is
   bound at the home path agy expects; on macOS `HOME` points at the run directory and the
   Seatbelt profile denies the real state directories. Each run has a lease under <loom user dir>/agy/leases/ that no boundary can reach; the run
   directory goes only when a retire or a sweep proves the boundary released, and a run that may
   still hold processes is kept. Every stage and planning session denies the agy tree.
5. **Worker rules.** An agy worker reads the embedded `AGENTS.md` template as its user rules
   file, and gets the worker preamble and the brief in its prompt.
6. **Network.** The boundary's proxy allows the three hosts above and nothing else.
7. **Shared limits.** Capacity, queueing, the deadline, the brief limit and the
   first-implementation rule are shared by both native providers. A unit id belongs to one
   provider per stage; `--after` may name a unit of the other provider.
8. **Usage is recorded by loom.** agy writes no transcript loom reads. The supervisor appends one
   usage event per answered prompt to the worker's journal; one-shot runs return their usage to
   the caller.
9. **No default lane.** List order in `implementers` means nothing; every text this plan writes
   or touches says so or says nothing.
10. **Two doctrine byte ceilings rise.** `CLAUDE.md.template` from 21,062 to 21,300 bytes and the
    orchestration skill from 26,373 to 26,550, the smallest values that fit the agy text. This is
    an operator decision stated here; the guidance stage shortens new text before it cuts any
    existing guidance.
11. **Web bundle.** Every stage that edits `web/` rebuilds `web/dist` and proves it with the
    bundle freshness test; those stages run one after another. Workers (or the main agent) run
    `bun run build` and leave the rebuilt `web/dist` in the tree before the gate; the gate
    itself never writes the bundle: its build criterion builds into a temporary directory and
    diffs it against `web/dist`. A standard stage runs only the web tests of the files it owns;
    integration-verify runs the whole `bun run check`.
12. **Lanes for this plan.** Every stage lists `implementers: ["claude"]`. The work changes
    confinement, credential handling and a protocol state machine, widens enums whose misses the
    compiler does not flag, and keeps pinned Codex text byte-identical; none of it is the
    straightforward, well-specified kind a Codex unit takes, and agy cannot build its own lane.

## Before `loom run`

- Commit this plan and `doc/plans/briefs/agy-support/` (the run preflight follows the brief
  references).
- Commit the pending working-tree edits to `CLAUDE.md.template`, `skills/**`, `README.md`,
  `agents/**`, `CONTRIBUTING.md`, `loom-hooks/**`, `doc/loom/knowledge/**` and the signals
  doctrine tests before the run: a stage worktree is cut from HEAD. After that commit,
  `wc -c CLAUDE.md.template` reads 21,044 and `wc -c skills/loom-orchestration/SKILL.md` reads
  26,144. Decision 10's ceilings (21,300 and 26,550) are those bases plus the agy text (+225 and
  +371 bytes) rounded up to 50. When the bases differ, the guidance stage recomputes the ceilings
  the same way and the operator updates Decision 10.
- Run `rustup target add aarch64-apple-darwin` on the host that runs the plan: the agy-boundary
  and integration-verify gates run macOS clippy from Linux. No Mac, no agy login and no agy binary
  are needed. Stage sessions never start agy.
- The plan sets no `allow_unsandboxed_escape`.
- This plan leaves 31 and 35 bytes under the two new ceilings. PLAN-autonomous-recovery (stages
  gate-waivers and check-routes) adds text to both files and owns neither ceiling constant, so it
  runs before this plan. If this plan runs first, that plan is blocked until an amendment gives one
  of its stages `loom/src/orchestrator/signals/tests_size.rs` and
  `loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs` with an operator-approved
  ceiling.
- Sibling plans (web-host-graft-followthrough, model-router-hooks, live-test-lane,
  autonomous-recovery) also edit `loom/src/cli/{mod,types,dispatch}.rs`, `signals/mod.rs`,
  `signals/generate.rs`, `relay/payload.rs`, `orchestrator/core/orchestrator.rs`,
  `scheduling_report.rs`, `lib.rs`, `commands/mod.rs`, `README.md`, the plan-writer files and
  `loom-hooks/tests/loom-relay-kinds.sh`. Run one plan at a time. Each worker locates its seam by
  symbol (`rg`) and keeps the other plan's lines. web-host-graft-followthrough may move the main
  dispatch match into `loom/src/cli/dispatch_commands.rs`; the `Commands::Agy` arm goes wherever
  the match lives. Per sibling, the shared surface and the action before this plan runs (stage ids
  checked in each sibling's YAML):
  - PLAN-autonomous-recovery (stages check-routes, gate-waivers, spawn-recovery, stall-recovery):
    stage commands, relay payloads, signal modules, relay tests, CLI dispatch and types, run
    checks, orchestrator and scheduling report. Merge serially, never in parallel with this plan,
    and rerun the relay and native gate tests on the merged tree.
  - PLAN-live-test-lane (stage live-profile): schema types, lint tests, library
    and CLI registration, inbox commit, relay payload and the plan-writer skill. Recompute the
    length of the main dispatch function on the merged tree (this tree's `dispatch` starts at
    `loom/src/cli/dispatch.rs:287`); its profile row names a 69-line function.
  - PLAN-ignored-plan-inputs (stage copy-ignored-plan-inputs): edits the plan-writer skill and
    `references/authoring-detail.md`. Recheck both sets of authoring guidance after the merge.
  - PLAN-loom-ui-mods (stage loom-ui): owns `loom/src/cli/dispatch*.rs`. Keep both dispatch arms
    and reconcile the README edits.
  - PLAN-model-router-hooks (stage router-core): owns the CLI types and dispatch, and its
    integration stage covers Rust and hooks. Recheck registration and the README.
  - PLAN-vm-test-devices (stage command-boundary): grants all Rust sources and tests, the README
    and the plan-writer tree. Settle those broad grants before any parallel work.
  - PLAN-web-host-graft-followthrough (stage implement-host-and-context): its CLI split and the
    status web subtree overlap the agy dispatch, config, parity and fixture tests. Re-locate the
    dispatch owner and update this plan's wiring paths after either merges.
  The DONE- plans need no note.

## Execution Diagram

```mermaid
graph LR
    A[agy-boundary] --> B[agy-worker-lane]
    B --> C[agy-lane-guidance] & D[agy-reviewer-backends]
    C --> E[agy-quota]
    D --> E
    E --> F[agy-accounting]
    F --> G[integration-verify]
    G --> H[knowledge-distill]
```

## Stages

Each stage's worker briefs are under `doc/plans/briefs/agy-support/<stage-id>/`; every worker reads
`doc/plans/briefs/agy-support/common.md` first. The YAML at the end of this file is authoritative
where it and this prose differ.

### Stage 1: agy-boundary

Gives loom everything it needs to run agy safely before any lane uses it. The new crate::agy
module holds the model table, the path lookup, the lane verdict, the loom-owned login home, the
private per-run home that receives a copy of the two token files, the launch descriptions for a
worker, a one-shot print run and a quota read, and the confined one-shot runner with its
stream-json parser. The native worker boundary stops assuming Codex: BoundarySpec carries a
provider launch description, the Linux bubblewrap plan and the macOS Seatbelt profile render an
agy home as well as the Codex home, and the Codex launch stays byte for byte what it is. Host-only
qualification becomes callable without the Codex nesting probe. The operator gets loom agy login
and loom agy status [--live].

Stage Necessity Test: Q2 and Q3 hold. The next stage (agy-worker-lane) edits
loom/src/native_worker/supervisor/mod.rs, which this stage also changes, so the two cannot run
side by side. Credential handling and the boundary are a checkpoint: they are reviewed and frozen
here before the worker lane, the reviewer backends and quota build on them. Q4 holds as well: this
stage alone sits near 450,000 tokens of orchestrator context, so nothing further fits beside it.

Workers:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-boundary-core | BoundarySpec and ProviderLaunch, Linux plan for both providers, host-only qualification, supervisor and proxy seams | opus | loom/src/native_worker/boundary/mod.rs, loom/src/native_worker/boundary/launch_spec.rs, loom/src/native_worker/boundary/linux.rs, loom/src/native_worker/boundary/linux_home.rs, loom/src/native_worker/boundary/mounts.rs, loom/src/native_worker/boundary/tmpdir.rs, loom/src/native_worker/boundary/probe.rs, loom/src/native_worker/boundary/probe_host.rs, loom/src/native_worker/boundary/codex_home_tests.rs, loom/src/native_worker/boundary/read_roots_contract_tests.rs, loom/src/native_worker/boundary/agy_linux_tests.rs, loom/src/native_worker/boundary/probe_tests.rs, loom/src/native_worker/supervisor/mod.rs, loom/src/native_worker/supervisor/teardown.rs, loom/src/native_worker/proxy/mod.rs | loom/src/native_worker/boundary/environment.rs, loom/src/native_worker/model.rs (read-only) | doc/plans/briefs/agy-support/agy-boundary/w1-boundary-core.md |
| w2-boundary-macos | macOS launch for both providers, Seatbelt profile for an agy home, private root reclaim of agy roots, no-follow helpers moved to private_fs.rs | opus | loom/src/native_worker/boundary/macos.rs, loom/src/native_worker/boundary/macos_agy.rs, loom/src/native_worker/boundary/macos_spec.rs, loom/src/native_worker/boundary/environment.rs, loom/src/native_worker/boundary/seatbelt_profile.rs, loom/src/native_worker/boundary/seatbelt_validate.rs, loom/src/native_worker/boundary/private_root.rs, loom/src/native_worker/boundary/private_fs.rs, loom/src/native_worker/boundary/probe_mac.rs, loom/src/native_worker/boundary/probe_mac_fixture.rs, loom/src/native_worker/boundary/seatbelt_profile_tests.rs, loom/src/native_worker/boundary/seatbelt_profile_contract_tests.rs, loom/src/native_worker/boundary/seatbelt_profile_kernel_tests.rs, loom/src/native_worker/boundary/seatbelt_profile_kernel_cargo_tests.rs, loom/src/native_worker/boundary/seatbelt_agy_tests.rs, loom/src/native_worker/boundary/private_root_agy_tests.rs, loom/src/process/sandbox_probe/needs.rs (one doc comment) | loom/src/native_worker/boundary/launch_spec.rs, loom/src/native_worker/model.rs (read-only) | doc/plans/briefs/agy-support/agy-boundary/w2-boundary-macos.md |
| w3-agy-home | Login home, RunHome and sweep, launch descriptions, loom agy login and status | opus | loom/src/agy/home.rs, loom/src/agy/home_sweep.rs, loom/src/agy/home_tests.rs, loom/src/agy/launch.rs, loom/src/agy/launch_tests.rs, loom/src/commands/agy/mod.rs, loom/src/commands/agy/login.rs, loom/src/commands/agy/status.rs, loom/src/commands/agy/tests.rs | loom/src/native_worker/boundary/private_fs.rs, loom/src/native_worker/boundary/launch_spec.rs (read-only) | doc/plans/briefs/agy-support/agy-boundary/w3-agy-home.md |
| w4-agy-print | One-shot runner and its owner thread, stop handle, prompt line, bounded result collector and stream-json parser | sonnet | loom/src/agy/print.rs, loom/src/agy/print_stop.rs, loom/src/agy/print_parse.rs, loom/src/agy/print_run.rs, loom/src/agy/print_tests.rs, loom/src/agy/print_parse_tests.rs | loom/src/commands/ask/run.rs, loom/src/native_worker/boundary/probe_host.rs (read-only) | doc/plans/briefs/agy-support/agy-boundary/w4-agy-print.md |
| w5-agy-surface | Constants, model table, path lookup, lane verdict, module and CLI registration | haiku | loom/src/lib.rs, loom/src/agy/mod.rs, loom/src/agy/lane.rs, loom/src/agy/mod_tests.rs, loom/src/commands/mod.rs, loom/src/cli/mod.rs, loom/src/cli/types.rs, loom/src/cli/types_agy.rs, loom/src/cli/dispatch*.rs (the file holding the main dispatch match) | loom/src/codex.rs, loom/src/codex_backend.rs (read-only) | doc/plans/briefs/agy-support/agy-boundary/w5-agy-surface.md |
| w6-session-denies | Stage and planning sessions deny both agy roots; the roots exist before settings are written; loom ask refuses agy files | sonnet | loom/src/sandbox/settings/policy.rs, loom/src/sandbox/settings/policy/tests.rs, loom/src/plan_session/sandbox/reads.rs, loom/src/plan_session/sandbox/mod.rs, loom/src/plan_session/sandbox/tests_kinds_fixture.rs, loom/src/plan_session/guard/tests_reads.rs, loom/src/orchestrator/terminal/launch/prepare/host.rs, loom/src/commands/ask/payload.rs, loom/src/commands/ask/payload_tests.rs, loom/tests/credential_guard_read_contracts.rs | loom/src/agy/home.rs, loom-hooks/credential-guard.sh (read-only) | doc/plans/briefs/agy-support/agy-boundary/w6-session-denies.md |

The contract files loom/src/agy/contract_tests.rs,
loom/src/native_worker/boundary/agy_contract_tests.rs and loom/tests/agy_cli_contracts.rs are
written and frozen by the contract session before the workers start; every worker reads them and
edits none.

Tiers: every row started at haiku. w5 stays there: its brief gives each constant, signature, file
and registration line, with codex.rs and codex_backend.rs as the pattern to copy. w4 moved to
sonnet: the runner's thread layout, timeout and teardown are decided in its brief, but making
three pipe threads, a deadline and a confined teardown converge on real failures needs iteration
on its own tests. w1 and w2 moved to opus: they change what the security boundary mounts, hides
and allows, on two platforms, where a wrong bind or a missing deny passes every existing test and
exposes a credential; the macOS half is compiled on the Linux host only by the stage's macOS
clippy criterion (aarch64-apple-darwin target, stub linker), and its runtime behaviour is the
operator's steps 29 and 30. w3 moved to opus: it copies OAuth tokens into a directory a
model-driven process can write, sweeps directories by owner identity, and runs the operator's
interactive login, where a followed link or a wrong copy leaks or replaces a credential.
w6 is sonnet: its brief fixes every entry, call site and test, and the work is converging
existing settings fixtures; it builds after w3 writes ensure_agy_roots. w4 stays sonnet: the
owner thread's start order, loop order and teardown are fixed in its brief and every rule is
tested through a fake, so the remaining work is converging those tests. w1 starts
with launch_spec.rs and the BoundarySpec change (both pinned in the description), so w2, w3 and w4
code against the pinned names from the first minute; w2 starts with the pure Seatbelt and private
root work that needs nothing from w1.

Risk-checklist walk:

- Untrusted input (model and effort strings from config and the command line; the prompt text;
  agy's stdout): prompt-line-survives-quotes-and-newlines,
  oversized-prompt-refused-before-start, print-takes-last-result-event. The model table
  (carbon has no xhigh, no partial family name) is unit-tested by w5; its consumer contract
  is agy-effort-must-suit-model in stage 4.
- Filesystem paths and symlinks (token copy, run directories, sweep, the boundary's binds and
  denies): run-home-copies-only-tokens (which also refuses a symlinked token and a linked ancestor),
  sessions-deny-the-agy-roots (stage and planning settings, default and redirected LOOM_HOME),
  agy-profile-hides-login-home (its home built by the production agy_seatbelt_home),
  agy-root-reclaim-moves-no-rollout, and agy-linux-plan-binds-only-the-run-home, a
  Linux-only contract that renders the bubblewrap argv of an agy plan without starting it.
  w1's agy_linux_tests.rs skips where bubblewrap cannot nest, so the Linux exposure rule
  rests on that contract.
- Process I/O volume and scale (stream-json stdout of a long run, one unterminated
  line): large-output-keeps-the-result, overlong-line-keeps-the-result.
- Configuration propagation (the file-token and no-update variables, the provider launch
  reaching the boundary): agy-launch-forces-file-tokens, print-launch-keeps-the-prompt-off-argv.
- Lifecycle and concurrency (run directories left by a crash, pid reuse, an owner in another PID
  namespace, a lease no worker can reach, a boundary not proven released, a caller that never
  waits, a stop during spawn): sweep-removes-only-dead-owners; status-starts-no-agy also proves
  loom agy status sweeps a stale run directory; w4's owner tests (a stalled run with no waiter,
  stop before, during and after a run, a stop through a flag shared with the quota poller, a
  deadline that leaves a shared flag unset, an unverified boundary that keeps its run directory
  and lease) run under the agy:: acceptance filter.
- Behaviour the stage must keep (the Codex launch): codex-launch-unchanged freezes the Codex
  Seatbelt profile; the Linux Codex argv is covered by the existing position tests in
  native_worker/boundary/tests.rs and the reviewer's diff, because linux::command needs bwrap
  on PATH and host read roots.
- Reachability from the entry point (loom agy status and login): status-starts-no-agy,
  status-live-skips-without-login and login-refused-in-stage-session drive the built binary
  through dispatch; the reachable checks cover dispatch,
  the live probe and the lane's qualification call.
- External data correctness (agy's stream-json result line): print-takes-last-result-event, its
  fixture restating the result shape measured from agy 1.6.0 in common.md section 2.
- Check-then-use and rule scope (one host qualification serving two providers):
  host-qualification-skips-codex-probe, which drives qualify_macos_host_from and, on Linux,
  qualify_host_from with a nesting probe that panics, and lane-names-the-missing-login for the
  static login check that gates every run.

Critical path: contract session about 20 minutes, then w1 and w2 in parallel about 45 minutes
(w3, w4, w5 and w6 finish inside that window), then one review round with its fixes about 20 minutes,
plus about 10 minutes the macOS clippy criterion adds to the gate: about 95 minutes.

### Stage 2: agy-worker-lane

A stage that lists agy in implementers can run agy workers end to end. `loom subagents start
--provider agy` is admitted by the daemon under the shared native-worker limits, the
supervisor runs agy acp inside the boundary that stage agy-boundary built and drives it with
a second pure reducer over the Agent Client Protocol, and the main agent steers, cancels,
watches and harvests the worker with `agy:<unit-id>` selectors. A deadline gets the same
hand-off report a Codex worker gives, and every answered prompt writes its token usage to
the worker's journal for the accounting stage. Codex workers keep byte-identical frames and
texts, and a Codex record stays byte-identical on disk (the provider key is written only for
agy units, in manifest.json and in a Queued event's predecessors). Until agy-accounting, agy jobs appear in the
status job list under the Codex job type.

Stage Necessity Test: Q2 and Q4. It shares loom/src/native_worker/supervisor/mod.rs and
preflight.rs with agy-boundary, which must land first, and web/dist with every later web
stage; with agy-boundary it would pass 500,000 tokens of orchestrator context.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w0-seams | Cross-territory types and every call site: Provider, manifest and predecessor field (written only for agy), message and cancel provider, Usage event, StartRequest and start payload provider, Implementer::Agy, testkit agy record, knowledge-stage warning | haiku (effort high) | loom/src/native_worker/model.rs, loom/src/native_worker/model_tests.rs, loom/src/native_worker/testkit/mod.rs, loom/src/native_worker/testkit/seed.rs, loom/src/models/stage/implementers.rs, loom/src/plan/schema/validation/preflight_stage.rs, loom/src/relay/payload.rs (provider field only), loom/src/relay/payload_tests.rs (literals only), loom/src/native_worker/admission.rs (StartRequest field and manifest literal only), loom/src/native_worker/admission_chain.rs (Predecessor literal only), loom/src/orchestrator/core/inbox_drain/worker_control.rs (provider pass-through only), loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs (literals only, including the raw JSON of the start, message and cancel decodes), loom/src/orchestrator/core/inbox_drain/tests_matrix.rs (the raw JSON of one cancel only), loom/src/commands/subagents/native_start.rs (payload provider only), loom/src/commands/subagents/native_control.rs (payload and request provider only), loom/src/commands/subagents/native_cli_tests.rs (literals only), loom/tests/queued_native_wait_contracts.rs (provider field only), loom/tests/test_support/native_thread.rs, loom/tests/subagent_owned_wait/native_progress.rs, loom/src/status/data/codex_jobs_tests.rs, loom/src/host_verify/submit_native_hold_tests.rs (provider field only), loom/src/orchestrator/core/inbox_drain/test_support.rs, loom/src/commands/stage/human_review_tests.rs, loom/src/commands/stage/native_gate_contract_tests.rs (provider field only), loom/src/native_worker/gate_tests.rs (provider field only), loom/src/native_worker/runner_recover_contract_tests.rs (provider field only), loom/src/native_worker/index_tests.rs (provider field only), loom/src/native_worker/handoff_contract_tests.rs (provider field only), loom/src/native_worker/ingress_contract_tests.rs (provider field only), loom/src/native_worker/supervisor/control_tests.rs, loom/src/native_worker/runner_recover_tests.rs, loom/src/native_worker/supervisor/claim_tests.rs, loom/src/native_worker/supervisor/lifecycle_tests.rs, loom/src/native_worker/store_tests.rs, loom/src/native_worker/chain_contract_tests.rs (provider field and the after helper's codex: prefix only), loom/src/native_worker/runner_chain_tests.rs (provider field only), loom/src/native_worker/runner_repair_tests.rs, loom/src/native_worker/store_contract_tests.rs (provider field only), loom/src/native_worker/core_contract_tests.rs (provider field only), loom/src/native_worker/runner_tests.rs, loom/src/native_worker/admission_tests.rs (provider field only), loom/src/commands/subagents/wait/native_tests.rs, loom/src/commands/subagents/wait/native_contract_tests.rs (provider field only), loom/src/commands/subagents/render_native_tests.rs | Runs alone before the wave; the files it shares with W3, W4 and W5 pass to those rows when it returns, so no two running workers own one file | doc/plans/briefs/agy-support/agy-worker-lane/w0-seams.md |
| w1-acp-machine | ACP reducer: startup, prompts, pre-emption, cancel, deadline hand-off, permission refusal, usage | opus | loom/src/native_worker/acp/**, loom/src/native_worker/mod.rs, loom/src/native_worker/protocol/correlate.rs, loom/src/native_worker/protocol/correlate_tests.rs, loom/src/native_worker/machine/mod.rs, loom/src/native_worker/machine/messages.rs | Input and Action vocabulary; frozen loom/tests/agy_acp_contracts.rs | doc/plans/briefs/agy-support/agy-worker-lane/w1-acp-machine.md |
| w2-supervisor | Provider dispatch, agy preflight, run home lifecycle, agy proxy and launch, agy prompt, ACP scripted peer | opus | loom/src/native_worker/supervisor/mod.rs, loom/src/native_worker/supervisor/session.rs, loom/src/native_worker/supervisor/driver.rs, loom/src/native_worker/supervisor/io.rs, loom/src/native_worker/supervisor/tests_io.rs, loom/src/native_worker/supervisor/preflight.rs, loom/src/native_worker/supervisor/preflight_tests.rs, loom/src/native_worker/supervisor/agy_tests.rs, loom/src/native_worker/prompt.rs, loom/src/native_worker/prompt_tests.rs, loom/src/native_worker/testkit/peer.rs | AcpMachine from w1; agy-boundary's launch builder and RunHome | doc/plans/briefs/agy-support/agy-worker-lane/w2-supervisor.md |
| w3-records-admission | Provider rules in admission, selector-carrying chains, neutral shared texts, Codex-only thread feed, job provider | sonnet | loom/src/native_worker/admission.rs, loom/src/native_worker/admission_tests.rs, loom/src/native_worker/admission_chain.rs, loom/src/native_worker/admission_brief.rs, loom/src/native_worker/admission_control.rs, loom/src/native_worker/runner_chain.rs, loom/src/native_worker/runner_chain_tests.rs, loom/src/native_worker/index.rs, loom/src/native_worker/index_tests.rs, loom/src/native_worker/index_tests_damage.rs, loom/src/native_worker/index_jobs.rs, loom/src/native_worker/index_tests_jobs.rs, loom/src/native_worker/gate_tests.rs, loom/src/relay/payload.rs, loom/src/relay/payload_tests.rs, loom/src/orchestrator/core/inbox_drain/worker_control.rs, loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs, loom/src/orchestrator/skip.rs, loom/src/orchestrator/core/inbox_drain/commit.rs, loom/src/commands/stage/commit.rs, loom/src/commands/stage/skip_retry.rs, loom/src/commands/stage/state/loop_recovery/mod.rs, loom/src/commands/stage/complete_pipeline.rs, loom/src/host_verify/submit_native_hold_tests.rs, loom/src/commands/verify_timing_tests.rs, loom/src/relay/matrix.rs (doc text only), loom/src/relay/kind.rs (doc text only), loom/src/verify/completion/knowledge_scope.rs (message text only) | Start payload after holds selectors (with w4) | doc/plans/briefs/agy-support/agy-worker-lane/w3-records-admission.md |
| w4-cli-wait-views | --provider agy, agy: selectors, provider-checked binding, displays, fix-lane text, WorkerKind::Agy | sonnet | loom/src/commands/subagents/**, loom/tests/integration/subagents_dispatch_e2e.rs, loom/tests/integration/mod.rs (one pub mod line) | Selector forms and texts shared with w3; the frozen contract files in its directory stay read-only | doc/plans/briefs/agy-support/agy-worker-lane/w4-cli-wait-views.md |
| w5-guards-lane-probe | Relay grammar, progress watch key, shell hooks and tests; BusyOp::AgyLaneProbe, parity, zod enum, bundle, agy lane note and alert, loom run advisory | haiku (effort high) | loom/src/hooks/guard/relay/control_subagents/grammar.rs, loom/src/hooks/guard/relay/control_subagents/mod.rs, loom/src/hooks/guard/relay/control_subagents/tests.rs, loom/src/hooks/guard/discipline/progress/subagents.rs, loom/src/hooks/guard/discipline/progress/tests.rs, loom-hooks/_progress-classification.sh, loom-hooks/tests/loom-control-subagents.sh, loom-hooks/tests/loom-relay-kinds.sh, loom-hooks/tests/poll-guard-subagent-waits.sh, loom/src/orchestrator/busy.rs, loom/src/orchestrator/busy_tests.rs, loom/src/commands/status/web/schema_parity.rs, web/src/api/busy-schema.ts, web/dist/**, loom/src/orchestrator/scheduling_report.rs, loom/src/orchestrator/scheduling_report_tests.rs, loom/src/orchestrator/scheduling_report_agy.rs, loom/src/orchestrator/core/orchestrator.rs, loom/src/orchestrator/core/stage_executor.rs, loom/src/commands/run/checks.rs, loom/src/commands/run/mod.rs, loom/src/context/refresh/semantic.rs | none | doc/plans/briefs/agy-support/agy-worker-lane/w5-guards-lane-probe.md |

Tiers. Every row starts at haiku. w0 and w5 stay there: their briefs name each file, line,
enum arm, text and test to copy. w3 moves to sonnet because the shared-text sweep and the
selector rules need it to find and judge every pinning test across modules, and the chain
texts must stay byte-identical for Codex while gaining agy. w4 moves to sonnet for the same
reason across about twenty CLI and wait files whose tests pin output. w1 moves to opus: a
state machine whose correctness rests on ordering (a pre-empted prompt's answer, the
cancel then hand-off sequence, message delivery tied to a superseded answer) with no peer
to test against but scripted frames. w2 moves to opus: it changes the supervisor's process
lifecycle around a boundary another stage built, and decides when a credential-bearing run
home may be deleted.

Risk checklist.
1. Untrusted input applies: provider names and selectors from the CLI and the relay, and
   frames from a model-driven agy process. Contracts guard-pins-agy-start-and-selectors,
   status-refuses-a-codex-selector-on-an-agy-unit and acp-permission-request-is-rejected.
2. Filesystem paths: the run home's paths are created and removed by agy-boundary's
   RunHome, whose contracts cover them; this stage decides when `remove` runs, in
   finish_run_home, which the contract run-home-kept-unless-released pins (removed after a
   proven release, kept otherwise), with w2's unit tests for the settle path.
3. Process I/O volume: agy's tool_call_update frames can be large; the existing reader skips
   an oversized frame (pinned by loom/src/native_worker/supervisor/tests.rs:283), which
   costs at most one tool-boundary marker. No new contract.
4. Configuration propagation applies: the unit's model and effort must reach agy as one
   model id. Contract acp-start-sends-family-effort-model-id (non-default effort low).
5. Lifecycle and concurrency applies: pre-emption by a steer, cancel, deadline then hand-off,
   and two starts of one unit id. Contracts acp-preempted-prompt-does-not-finish,
   acp-steer-delivered-on-superseded-answer, acp-cancel-waits-for-the-prompt-answer,
   acp-handoff-only-after-cancelled-answer, unit-id-keeps-its-provider (which also refuses an
   --after selector naming the wrong provider).
6. Reachability applies: contract supervisor-runs-agy-manifest-over-acp drives run_session
   with an agy record through settlement; reachable checks for AcpMachine, agy_task_text,
   includes_agy and agy_lane_note.
7. External data correctness applies: ACP frames and usage fields, with fixtures captured
   from agy 1.6.0. Contracts acp-report-is-text-after-last-tool and acp-usage-maps-each-field;
   a stop reason other than end_turn or cancelled failing the run is a unit test of w1.
8. Check-then-use and rule scope applies: lane and model checks per provider, the Codex-only
   thread feed, old manifests. Contracts admission-requires-the-agy-lane (lane, model and
   effort), stage-threads-skip-agy-units, manifest-without-provider-reads-codex.
9. Check-then-use across the relay applies: a message or cancel names its provider in the
   --worker selector, and admission compares it with the record where the file is written.
   Contract message-and-cancel-refuse-the-wrong-provider; the CLI cannot read records in a
   session, so a wrong-prefix --after is judged by admission alone (unit-id-keeps-its-provider).
10. Wire compatibility applies: a Codex record stays byte-identical. Contract
   codex-record-bytes-have-no-provider-key.
11. Untrusted frames and unbounded accumulation apply: ACP text arrives in many legal frames
   whose sum can pass the 4 MiB record limit, and a steer, its refusal and a queued old answer
   can arrive in any order. Contracts acp-report-text-is-bounded,
   acp-refused-steer-keeps-the-older-prompts-text and acp-late-refusal-keeps-the-held-answer.

Critical path: about 80 minutes after the contracts freeze (the contract session adds about
15): w0 about 15, the wave about 35 (w1 and w2, opus), one review round and its fixes
about 20, the gate about 15 (clippy over all targets, the module-filtered tests, three shell
hook files after one build, the web checks).

### Stage 3: agy-lane-guidance

The stage signal gains a `## Agy Implementers` section for every stage that lists agy, rendered
by the code that renders `## Codex Implementers`, so both lanes share one set of launch, wait,
harvest, sizing and blast-radius rules and the Codex text stays byte for byte as it is. A stage
licensed for both native lanes gets a short agy section that names only what differs; a stage
whose agy lane is unavailable gets a fallback that sends helium- and neon-tier work to Claude.
CLAUDE.md.template and the orchestration skill name agy wherever they name the native Codex lane,
inside raised byte ceilings. The plan-writer skill gains an agy reference and the tier words
`agy helium` and `agy neon`, the lead engineer may not start agy units, and README.md documents
the lane, `loom agy login` and `status`, the agy pressure review and the agy backend of
`loom ask`; it also drops its claim that the first listed lane is preferred.

Stage Necessity Test: Q1 yes. The signal section needs `AgyLane` and `crate::agy::agy_lane`
from agy-boundary and `Implementer::Agy` and `includes_agy` from agy-worker-lane, and the doctrine documents that
stage's `loom subagents start --provider agy` grammar, so it cannot share a stage with that
work; it runs beside agy-reviewer-backends on disjoint files.

Workers:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-signal-renderer | Shared native-lane renderer, agy signal section, context field, warning, wiring | sonnet | loom/src/orchestrator/signals/format/codex.rs, loom/src/orchestrator/signals/format/codex_native.rs, loom/src/orchestrator/signals/format/native_doctrine.rs, loom/src/orchestrator/signals/format/agy.rs, loom/src/orchestrator/signals/format/agy_tests.rs, loom/src/orchestrator/signals/format/codex_golden_tests.rs, loom/src/orchestrator/signals/format/fixtures/**, loom/src/orchestrator/signals/format/mod.rs, loom/src/orchestrator/signals/format/sections/semi_stable.rs, loom/src/orchestrator/signals/format/helpers.rs, loom/src/orchestrator/signals/format/sections_contract_tests.rs, loom/src/orchestrator/signals/types.rs, loom/src/orchestrator/signals/generate.rs, loom/src/orchestrator/signals/generate/context.rs, loom/src/orchestrator/signals/parse.rs | loom/src/agy* (read-only), frozen contracts (read-only) | doc/plans/briefs/agy-support/agy-lane-guidance/w1-signal-renderer.md |
| w2-doctrine-ceilings | Agy text in the template and orchestration skill, raised ceilings, lockstep pins | sonnet | CLAUDE.md.template, skills/loom-orchestration/SKILL.md, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, loom/src/orchestrator/signals/tests_doctrine_waiting.rs, loom/src/orchestrator/signals/tests_guidance_manifest.rs, CONTRIBUTING.md | frozen contracts (read-only) | doc/plans/briefs/agy-support/agy-lane-guidance/w2-doctrine-ceilings.md |
| w3-planwriter-readme | Plan-writer agy reference and tier words, lead-engineer rule, README | haiku | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/agy-implementers.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/stage-sizing.md, agents/loom-lead-engineer.md, README.md | frozen contracts (read-only) | doc/plans/briefs/agy-support/agy-lane-guidance/w3-planwriter-readme.md |

Tiers: every row started at haiku. W3 stays there: its brief gives every edit as exact text to
replace and the whole new reference file. W1 moved to sonnet because it restructures two files
whose output about thirty existing tests pin, and must keep the Codex text byte-identical while
splitting it into shared and per-lane parts; it also confirms the agy boundary wording against
agy-worker-lane's merged code. W2 moved to sonnet because its text is exact but the failures it
can meet are not: the template and skill are pinned verbatim in three test files and by needles
in a dozen doctrine tests, and a failing needle must be kept without cutting other guidance
under a byte ceiling. No row needs opus: no concurrency, security path or cross-module
invariant beyond the byte-identity that W1's golden fixtures check. All three start together;
none is expected past 35 minutes, W1 being the longest.

Risk-checklist walk:

- The behaviour the stage exists to add (a stage listing agy is taught to start and watch agy
  workers): `agy-stage-gets-agy-launch-doctrine`, `agy-full-doctrine-when-codex-unavailable`.
- Check-then-use and rule scope (one watch per wave with two native lanes; a section only for a
  listed lane, after the recorded mistake of gating on one scalar): `both-native-lanes-share-one-watch`,
  `agy-section-follows-the-list`.
- Behaviour the stage must keep (the Codex section, byte for byte, for every lane list and lane
  state): `codex-section-unchanged-for-every-list`, whose digests the contract session records
  at the stage base, so a re-blessed golden cannot absorb a Codex text change.
- Configuration propagation (the lane verdict reaches the signal; an unavailable lane routes to
  Claude): `agy-unavailable-routes-to-claude`; the context-builder test in W1's agy_tests.rs
  checks `agy_lane` comes from `crate::agy::agy_lane()`, which a contract cannot assert
  without the host's agy state.
- Rule scope on guidance surfaces (no lane is first or default; every surface names the agy
  tiers): `agy-intro-names-no-default-lane`, `doctrine-names-the-agy-lane`,
  `plan-writer-teaches-agy-tiers`, `readme-documents-agy-without-a-default-lane`.
- Reachability from the entry point: `reachable` checks from `format_semi_stable_section` and
  `build_signal_context`, and a `wiring` check on the shared context builder that fresh and
  recovery signals both use.
- Untrusted input, filesystem paths, process I/O, external data, lifecycle and concurrency: not
  touched; the stage renders text from values other stages compute.

Expected critical path: about 60 minutes (contracts 10, W1 35, review and one fix round 15).

### Stage 4: agy-reviewer-backends

agy joins the plan pressure test as a second reviewer beside Codex, in loom pressure and in the
planner's pressure run. It runs in the same round as Claude's /pressure, inside loom's boundary
with a read-only worktree, and loom writes its answer to agy-<plan file name> beside the plan;
/address then folds in whichever reviews exist. Two keys (pressure.agy_model, default
gemini-4-carbon; pressure.agy_effort, default high), two flags (--agy-model, --agy-effort), the
planner dialog, rail and activity pill carry the new reviewer. loom ask gains --backend agy, with an overridable --model, a
fixed effort of low and no configuration key; the two pressure keys are the only agy settings.
The agy summary backend is deferred: sealing a summary needs a lock file inside the planning runtime
directory, and the boundary grants only whole writable directories.

Stage Necessity Test: Q2 and Q4. It shares web/dist with the later web stages and sits after
agy-worker-lane, whose boundary and print run it calls; its own
size (five workers, about 350,000 tokens of orchestrator context) leaves no room to merge it with
agy-lane-guidance, with which it shares no file and runs in parallel.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-pipeline-and-terminal | shared pipeline types, agy review module and prompt, record line, terminal driver, dry run, flags, /address text | opus | loom/src/pressure/mod.rs, loom/src/pressure/steps.rs, loom/src/pressure/record.rs, loom/src/pressure/paths.rs, loom/src/pressure/models.rs, loom/src/pressure/agy_review.rs, loom/src/pressure/agy_review.md, loom/src/pressure/agy_env.rs, loom/src/pressure/agy_env/test_support.rs, loom/src/pressure/tests.rs, loom/src/pressure/record/tests.rs, loom/src/pressure/fallback_contract_tests.rs, loom/src/cli/types_pressure.rs, loom/src/cli/types.rs (the Pressure help line only), loom/src/commands/pressure/**, commands/address.md, loom/tests/pressure_pipeline_contracts.rs, loom/tests/pressure_pipeline_contracts/support.rs, loom/tests/pressure_gate_policy_contracts.rs, loom/src/planning/tests/pressure_tests.rs | common.md; pinned interfaces in its brief | doc/plans/briefs/agy-support/agy-reviewer-backends/w1-pipeline-and-terminal.md |
| w2-planner-server | AgyHalf, Reviewers, Live and teardown, recovery cleanup, view, options validation, start route, Rust wire | opus | loom/src/plan_server/pressure/driver.rs, loom/src/plan_server/pressure/driver/step.rs, loom/src/plan_server/pressure/driver/live.rs, loom/src/plan_server/pressure/driver/claude_only.rs, loom/src/plan_server/pressure/driver/reviewers.rs, loom/src/plan_server/pressure/agy.rs, loom/src/plan_server/pressure/codex.rs (call shape only), loom/src/plan_server/pressure/install.rs, loom/src/plan_server/pressure/recover.rs, loom/src/plan_server/pressure/view.rs, loom/src/plan_server/pressure/view/tests.rs, loom/src/plan_server/pressure/options.rs, loom/src/plan_server/pressure/options/tests.rs, loom/src/plan_server/pressure/routes.rs, loom/src/plan_server/pressure/mod.rs, loom/src/plan_server/pressure/tests.rs, loom/src/plan_server/pressure/tests/fake.rs, loom/src/plan_server/pressure/tests/runs.rs, loom/src/plan_server/pressure/tests/routes.rs, loom/src/plan_server/pressure/tests/duties.rs, loom/src/plan_server/pressure/tests/stalls.rs, loom/src/plan_server/pressure/tests/recovery_baseline.rs, loom/src/plan_server/pressure/tests/authoring.rs, loom/src/plan_server/pressure/tests/agy.rs, loom/src/plan_server/wire/pressure.rs, loom/src/plan_server/wire/tests_pressure.rs, loom/tests/plan_handoff_contracts/drive.rs | common.md; w1 names | doc/plans/briefs/agy-support/agy-reviewer-backends/w2-planner-server.md |
| w3-pressure-web | zod schema and fixtures, rail, dialog, activity pill, help, DESIGN.md | sonnet | web/src/plan/api/schema-pressure.ts, web/src/plan/api/schema-pressure.test.ts, web/src/plan/api/fixtures/pressure-options.json, web/src/plan/api/fixtures/pressure-run.json, web/src/plan/chat/pressure/*.ts, web/src/plan/chat/pressure/*.tsx, web/src/plan/chat/pressure/*.css, web/src/plan/chat/composer-gate.ts, web/src/plan/chat/composer-gate.test.ts, web/src/plan/chat/composer.tsx, web/src/plan/chat/resend-control.tsx, web/src/plan/header/use-activities.ts, web/src/plan/header/use-activities-test-kit.ts, web/src/plan/header/use-activities.test.tsx, web/src/plan/ui/activity-glyphs.tsx, web/src/plan/ui/activity-glyphs.test.tsx, web/src/plan/ui/DESIGN.md, web/src/plan/help/pressure-scene.tsx, web/src/plan/help/topics.ts, web/src/plan/help/*.test.tsx | common.md; design brief; wire block | doc/plans/briefs/agy-support/agy-reviewer-backends/w3-pressure-web.md |
| w4-config-keys | two config keys at user and project scope, --agy-model completion, config fixture, settings caption | haiku | loom/src/user_config/**, loom/src/fs/work_dir/config_sections/pressure_config.rs, loom/src/completions/dynamic/**, loom/src/commands/config/** (only where a count or row list pins the key set), loom/src/commands/status/web/config_api/tests/pressure_matrix.rs, web/src/api/fixtures/config.json, web/src/components/settings-model.ts, web/src/components/settings-model.test.ts | common.md; design brief | doc/plans/briefs/agy-support/agy-reviewer-backends/w4-config-keys.md |
| w5-ask-agy | loom ask --backend agy, ProcessLane split | sonnet | loom/src/commands/ask/backend.rs, loom/src/commands/ask/mod.rs, loom/src/commands/ask/agy.rs, loom/src/commands/ask/agy_tests.rs, loom/src/commands/ask/dispatch_tests.rs, loom/src/commands/ask/run.rs, loom/src/commands/ask/run_tests.rs, loom/src/commands/ask/eval.rs, loom/src/commands/ask/eval_tests.rs | common.md | doc/plans/briefs/agy-support/agy-reviewer-backends/w5-ask-agy.md |

No worker row owns web/dist/**: the main agent rebuilds the bundle after every worker returns
(the stage GATE).

Tiers: every row started at haiku. w4 stays there: its brief names each file, line and pattern
to copy. w5 moved to sonnet for the ProcessLane split, which moves four exhaustive matches and
reworks about ten test call sites, and for the PrintStop and poll loop around a boundary run and the dispatch-level tests. w3 moved
to sonnet for UI decisions the brief cannot settle in full (where the agy stop sits in the round
split, how the dialog row narrows its efforts) under the design brief. w1 moved to opus for a
cross-module invariant (both report files deleted every round, on Stop and on error, with the
second delete attempted even when the first fails, so a stale agy review can never reach
/address) and a concurrency risk (a background agy run beside a foreground Claude on the TTY,
stopped through its PrintStop on a Claude stop and on Ctrl-C, its deadline kept by its owner
thread whatever the terminal does). w2 moved to opus for concurrency and security risk: Stop arrives on another thread, the
agy run is stopped only through its PrintStop, which Live holds for the Stop thread, and
recovery must delete the agy report of an interrupted run.

Risk checklist:
- Untrusted input: agy's answer is model output that /address reads, and its error text reaches
  the browser. Only a Success with text is saved (contract agy-review-settles-only-success);
  errors render as text (w3, the untrusted-dialog test pattern).
- External plans: loom pressure and the planner enable agy only when agy_plan_visible says the
  canonical plan lies inside the canonical repository (an absolute path or a link out of it
  runs Claude and Codex only, with "agy review skipped: <reason>" in the terminal and dry run);
  no grant is widened (contracts agy-plan-outside-repo-is-skipped; w1 and w2 tests).
- Filesystem paths and symlinks: the report path derives from the resolved plan path and is
  agy-<plan file name> beside the plan (contract agy-report-sits-beside-plan); the write
  is a temp file and a rename in the plan's directory, which replaces a planted link instead of
  following it; recovery keeps its plain-path check and deletes both reports (w2 test).
  Contract steps-clear-both-reports.
- Process I/O volume: the review text stays out of the broadcast view (path only); loom ask
  refuses a payload over 180,000 bytes before starting (w5 test).
- Configuration propagation: flag, project, user, default for both agy slots; an effort the model
  does not offer is refused at run start and at the planner route (contract
  agy-effort-must-suit-model, and agy-label-refuses-unoffered-effort for the label loom
  pressure checks before it reads the lane); loom ask refuses an unknown agy model id and defaults to
  gemini-helium (contract ask-agy-model-is-checked).
- Lifecycle and concurrency: Stop, Ctrl-C, server shutdown and a Claude failure end the agy run
  through its PrintStop (stop_and_wait); the run's owner thread (crate::agy::print) is the only
  code that signals or reaps the boundary, and it ends the run at its deadline whether or not
  any caller polls; a stop before the spawn or after the end is harmless; the view never shows
  agy running after the run ends (contract run-view-ends-agy; w2 Stop test); after Record both
  reports are deleted and both deletes are attempted even when the first fails (contract
  final-cleanup-attempts-both-deletes; w1 tests with real files); the Codex kill tests keep
  crate::test_stand_in.
- Reachability: the reachable checks lead from execute, install_with and ask_documents to spawn_print, from retire_on_signal to stop_agy and from execute and accept to agy_plan_visible; the
  wiring entries name each consumer (terminal, planner half, both settle calls, the planner's
  agy_spawn, start route, models resolution, ask dispatch, /address text, rail step, dialog
  row, activity pill); the rail and progress counter draw
  the address step for an agy-only run (contract agy-only-run-rail).
- External data correctness: the record line, which the planner reads back as a dated list item,
  keeps its Codex-only and Claude-only forms (contract record-keeps-codex-lines) and names agy and its missing rounds
  (contract address-runs-on-either-review); loom ask counts cached input once (contract
  ask-agy-reply-counts-tokens-once).
- Check-then-use and rule scope: /address is gated by review_present on either report
  (contract address-runs-on-either-review); every agy run of this stage is read-only (contract
  agy-review-request-is-read-only); the agy lane is read once at start, and a later spawn
  failure stops the run with its reason.

Critical path: contract writer 12 minutes; the five workers in parallel, w1 and w2 the longest at about
50 minutes (w2 builds once w1's types are in); bundle rebuild and static check 8; one review
round 15; fixes and loom check 10. About 90 minutes. If it overruns, cut at w5: loom ask
--backend agy moves to its own stage after this one with no file in common.

### Stage 5: agy-quota

agy reports its subscription quota through `agy usage --json`: a five-hour and a weekly Gemini
bucket, each with the fraction left and a reset time. This stage reads it in the daemon's quota
poller through the agy boundary, caches it as `quota/agy.json` and keeps it in the quota history,
so the stage signal's `## Model Budget` section (and `loom usage --quota`), the TUI quota line,
the web meters, the time-left estimate and the statistics quota chart all show agy beside Claude
and Codex. A machine without agy sees exactly what it sees today: agy appears only once it has a
reading and never as a "no reading" placeholder. The Model Budget section routes work away from agy
when agy is under pressure, and offers agy as a lane when Claude or Codex is under pressure and agy
has room, by replacing that provider's routing line with one decision over the licensed lanes
(never an instruction to codex plus a second one to agy), without naming any lane first.

Stage Necessity Test: Q2 and Q4 force the stage. It shares `README.md` with agy-lane-guidance
before it and agy-accounting after it, `web/dist` with agy-reviewer-backends before it and
agy-accounting after it, and the web fixtures `snapshot.json` and `plan-stats-snapshot.json` with
agy-accounting,
and it needs both earlier stages merged (Q1: the agy lane wording and the `## Agy Implementers`
section its routing text points to, and the web bundle chain). Merged with agy-accounting it would
pass the 500,000-token orchestrator budget.

Workers:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-quota-core | agy usage parser, poller, history store for three providers, time-left inputs, statistics provider list | sonnet | loom/src/quota/agy.rs, loom/src/quota/agy_tests.rs, loom/src/quota/model.rs, loom/src/quota/model_tests.rs, loom/src/quota/mod.rs, loom/src/quota/poller.rs, loom/src/quota/poller_tests.rs, loom/src/quota/history.rs, loom/src/quota/history_store.rs, loom/src/quota/history_store_tests.rs, loom/src/tokens/model.rs, loom/src/tokens/quota_points.rs, loom/src/tokens/quota_points_tests.rs, loom/src/tokens/pass_memo.rs, loom/src/global_stats/quota.rs | loom/src/agy/ (read-only, from agy-boundary) | doc/plans/briefs/agy-support/agy-quota/w1-quota-core.md |
| w2-budget-and-tui | Agy line and routing text in the Model Budget section; agy group in the TUI quota line; QuotaSnapshot literals in signal and ledger tests | sonnet | loom/src/orchestrator/signals/format/budget.rs, loom/src/orchestrator/signals/format/budget_tests.rs, loom/src/orchestrator/signals/budget_contract_tests.rs, loom/src/orchestrator/signals/tests_model_budget.rs, loom/src/commands/status/ui/tui/ledger/quota.rs, loom/src/commands/status/ui/tui/ledger/quota_tests.rs, loom/src/commands/status/ui/tui/ledger/header.rs, loom/src/commands/status/ui/tui/ledger/tests_tokens.rs, loom/src/commands/status/ui/tui/ledger/tests_tokens_contracts.rs | design brief quoted in the brief | doc/plans/briefs/agy-support/agy-quota/w2-budget-and-tui.md |
| w3-web-meters | Optional agy key in the quota and token schemas, agy meter group, fixtures and their Rust test, help topic, bundle, README | sonnet | web/src/api/schema.ts, web/src/api/schema.test.ts, web/src/api/token-schema.ts, web/src/lib/quota.ts, web/src/lib/quota.test.ts, web/src/components/quota-meters.tsx, web/src/components/quota-meters.test.tsx, web/src/api/fixtures/snapshot.json, web/src/api/fixtures/plan-stats-snapshot.json, web/src/plan/help/topics.ts, web/src/plan/help/topics.test.tsx, loom/src/commands/status/web/model_tests.rs, web/dist/**, README.md | design brief quoted in the brief | doc/plans/briefs/agy-support/agy-quota/w3-web-meters.md |

Frozen contract files (written before the workers start, read-only to them):
`loom/src/quota/agy_contract_tests.rs`, `loom/src/orchestrator/signals/format/budget/contract_tests.rs`,
`loom/src/commands/status/ui/tui/ledger/quota/contract_tests.rs`,
`loom/src/tokens/quota_points/contract_tests.rs`, `loom/src/global_stats/quota/contract_tests.rs`,
`web/src/components/quota-meters-agy.contract.test.tsx`.

Tiers: every row started at haiku. w1 moved to sonnet because the history store's provider list
is mirrored in fixed two-element arrays and indexes the compiler does not flag (`history_store.rs`
`load_history_files`, `bound_history`, `oldest_file_index`, `files[index]`), the poller's
failure path is refactored under a pinned Codex behaviour, its shutdown path is driven through a
function-pointer seam, and the parser must be shaped against
a real output sample; no row moved to opus, because the boundary, the credential handling and the
process lifecycle of the agy call belong to agy-boundary and this stage only calls
`usage_json` with a deadline and the poller's shutdown flag. w2 moved to sonnet because the routing choice over three pressure
flags must keep three pinned strings byte-identical in exactly today's cases, and the TUI strings
at three widths must be re-derived from the layout fallback. w3 moved to sonnet because the
schema, the fixtures and the Rust fixture test must move together, the strict token schema hides
a whole block on one wrong enum value, and the footer layout must hold at three widths. The three
start together; w1 and w2 each make their part of the widened struct compile as their first
step. No worker is expected past 35 minutes.

Risk-checklist walk:

- External data correctness (the `agy usage --json` shape: bucket ids, an integer fraction, an
  absent reset time, an error status): `agy-buckets-matched-by-id`, `agy-full-bucket-has-no-reset`,
  `agy-error-output-fails-the-poll`; `agy-poll-writes-cache-and-history` proves a reading
  reaches the cache and the history and that a lane that went away clears the cache.
- Untrusted input (agy output reaching the cache and the logs): the error text goes through
  `inline_safe` on the way into the cache (`cache::record_failure`) and on read
  (`cache::sanitize`); w1 unit tests cover clamping. No contract: the path is the existing one.
- Configuration propagation and wire compatibility (an optional field on a struct that is a cache
  file, a status frame and three pinned fixtures): `agy-snapshot-key-is-optional`,
  `web-agy-group-renders`, `web-agy-never-ghosts`.
- Check-then-use and rule scope (one provider list mirrored in the history store, the time-left
  pass and the statistics reader): `agy-history-is-kept`, `agy-time-left`,
  `agy-statistics-series`.
- Behaviour the stage must keep (routing text and TUI lines pinned today):
  `agy-absent-keeps-routing`, `no-agy-ghost-in-tui`.
- The behaviour the stage exists to add: `agy-pressure-routes-away`, `claude-pressure-offers-agy`,
  `agy-multi-pressure-names-providers`, `three-groups-fit-120`.
- Lifecycle and concurrency (a hung or stopped agy call in the poller thread): the poller hands
  its shutdown flag to the agy call (`agy::poll_once(now, shutdown)` builds a PrintStop sharing
  it), so a stop makes the boundary's owner thread kill and retire the run itself within the
  daemon's 5 s join (Linux: the group kill, then the namespace census inside REAP_GRACE_SECS;
  macOS adds the EOF grace of retire_mac). `poll_agy_with` rechecks the flag after the lane
  qualifies and before the read, and on a stop (or an error that races it) publishes nothing and
  records no failure; a real deadline (TimedOut) is still a recorded failure.
  `agy-stop-publishes-nothing` and the poller tests drive a blocked fake read
  (`shutdown_during_a_blocked_agy_read_joins_within_the_budget`). The release of the boundary and
  the state of the run directory and lease after a real stop belong to agy-boundary's tests
  (`stop_during_run_retires_and_reports_stopped`, `shared_flag_stops_a_run`,
  `stop_with_an_unverified_boundary_keeps_the_run_directory_and_lease`) and to operator step 23.
  A boundary not proven released keeps its run directory and lease for the sweep: the one explicit
  exception. The planning server runs the same poller thread detached; its stop sets the same flag
  and never waits on agy, so `loom plan` polls agy as well.
- Reachability from the entry point: `reachable: poll_agy from start_server_threads`, plus wiring
  on each consumer of the new provider (poller, time-left pass, TUI line, statistics reader).
- Filesystem paths and process I/O volume: one new cache file and one new history file under the
  existing quota directory, written by the existing writers; one `agy usage` call per 180 s.

Expected critical path: about 75 minutes (contracts 15, the three workers in parallel 35, bundle
rebuild, `loom check` and the final review round 25).

### Stage 6: agy-accounting

agy workers write no transcript loom can read; agy-worker-lane makes the worker supervisor
append one usage event per answered prompt to the invocation's journal. This stage reads
those events into the live token tracker, the per-model and per-lane totals, the
working-agents series, plan and global statistics and loom usage, and shows agy agents and
jobs under their own provider in the TUI and the web dashboard. The tracker reads each agy
journal as a source of per-prompt deltas, opened once the session id is recorded; loom usage
reads the same events from the project's native-worker records with direct stage
attribution. The checkpoint and plan-statistics versions go up with the new agy column;
the global-statistics wire keeps version 1. One-shot agy runs (pressure review, loom
ask, quota read, live status probe) stay out of these totals, as Codex one-shot runs do.

Stage Necessity Test: Q2 and Q4. The stage reads journal events that agy-worker-lane
produces and edits the web bundle chain after agy-quota, so it cannot run before either,
and its territory (tokens, statistics, usage, job views) is disjoint from every other
stage's.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1 | Tracker, plan totals, working column, checkpoint, dashboard job wire | sonnet | loom/src/tokens/mod.rs, loom/src/tokens/model.rs, loom/src/tokens/model_tests.rs, loom/src/tokens/agy_line.rs, loom/src/tokens/agy_line_tests.rs, loom/src/tokens/discover.rs, loom/src/tokens/discover_agy.rs, loom/src/tokens/discover_agy_tests.rs, loom/src/tokens/accumulate.rs, loom/src/tokens/accumulate_tests_models.rs, loom/src/tokens/flow_build.rs, loom/src/tokens/flow_build_tests.rs, loom/src/tokens/plan_totals.rs, loom/src/tokens/plan_totals_tests.rs, loom/src/tokens/working.rs, loom/src/tokens/working_tests.rs, loom/src/tokens/checkpoint.rs, loom/src/tokens/checkpoint_tests.rs, loom/src/tokens/tests_fixture.rs, loom/src/status/data/codex_jobs.rs, loom/src/status/data/codex_jobs_tests.rs, loom/src/status/data/sanitize_token_flow.rs, loom/src/status/data/sanitize_token_flow_tests.rs, loom/tests/token_flow_contracts.rs | doc/plans/briefs/agy-support/common.md | doc/plans/briefs/agy-support/agy-accounting/w1-tracker-and-jobs.md |
| w2 | Plan and global statistics, version bump, Rust fixture builders and the three JSON fixtures | haiku | loom/src/plan_stats/mod.rs, loom/src/plan_stats/record.rs, loom/src/plan_stats/build.rs, loom/src/plan_stats/sanitize.rs, loom/src/plan_stats/tests_working.rs, loom/src/plan_stats/tests.rs, loom/src/plan_stats/contract_tests.rs, loom/src/global_stats/wire.rs, loom/src/global_stats/working.rs, loom/src/global_stats/working_tests.rs, loom/src/global_stats/tests.rs, loom/src/global_stats/contract_tests.rs, loom/src/commands/status/web/model_tests_tokens.rs, loom/src/commands/status/web/model_tests_codex.rs, loom/src/commands/status/web/model_tests_plan_stats.rs, loom/src/commands/status/web/statistics_contract_tests.rs, loom/src/commands/status/web/tests/statistics.rs, web/src/api/fixtures/snapshot.json, web/src/api/fixtures/plan-stats-snapshot.json, web/src/api/fixtures/statistics.json | doc/plans/briefs/agy-support/common.md | doc/plans/briefs/agy-support/agy-accounting/w2-statistics-and-fixtures.md |
| w3 | loom usage provider agy, native usage projection, README | sonnet | loom/src/native_worker/index.rs, loom/src/native_worker/index_jobs.rs, loom/src/native_worker/index_tests_jobs.rs, loom/src/commands/usage/mod.rs, loom/src/commands/usage/args.rs, loom/src/commands/usage/provider_types.rs, loom/src/commands/usage/provider.rs, loom/src/commands/usage/provider_report.rs, loom/src/commands/usage/native_threads.rs, loom/src/commands/usage/native_threads_tests.rs, loom/src/commands/usage/agy_provider.rs, loom/src/commands/usage/agy_provider_tests.rs, loom/src/commands/usage/comparison_token.rs, loom/src/commands/usage/comparison_validation.rs, loom/src/commands/usage/run_evidence.rs, loom/src/commands/usage/usage_tests.rs, loom/src/commands/usage/quota_history_tests.rs, loom/src/commands/usage/sections/attribution/tests.rs, loom/src/commands/usage/comparison_rules_tests.rs, loom/src/commands/usage/run_evidence_provenance_tests.rs, loom/tests/usage_accounting_contracts.rs, loom/tests/usage_accounting_contracts/support.rs, README.md | doc/plans/briefs/agy-support/common.md | doc/plans/briefs/agy-support/agy-accounting/w3-usage-provider.md |
| w4 | TUI tokens pane: agy labels, colour, job join by provider | haiku | loom/src/commands/status/ui/tui/ledger/mod.rs, loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs, loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs, loom/src/commands/status/ui/tui/ledger/tokens_pane.rs, loom/src/commands/status/ui/tui/ledger/tokens_pane_tests.rs | doc/plans/briefs/agy-support/common.md, design brief in the w4 and w5 briefs | doc/plans/briefs/agy-support/agy-accounting/w4-tui-ledger.md |
| w5 | Web schemas, lanes, jobs, statistics views, agy mark, bundle | sonnet | web/src/api/token-schema.ts, web/src/api/schema.ts, web/src/api/statistics.ts, web/src/api/schema.test.ts, web/src/api/plan-stats-fixture.test.ts, web/src/api/statistics.test.ts, web/src/api/working-schema.test.ts, web/src/lib/tokens.ts, web/src/lib/tokens.test.ts, web/src/lib/codex-jobs.ts, web/src/lib/codex-jobs.test.ts, web/src/lib/agents-working.ts, web/src/lib/agents-working.test.ts, web/src/lib/statistics/params.ts, web/src/lib/statistics/params.test.ts, web/src/lib/statistics/view.ts, web/src/lib/statistics/tokens.ts, web/src/lib/statistics/effort.ts, web/src/lib/statistics/concurrency.ts, web/src/lib/statistics/concurrency.test.ts, web/src/lib/statistics/test-data.ts, web/src/components/provider-mark.tsx, web/src/components/stage-token-lanes.tsx, web/src/components/stage-token-lanes.css, web/src/components/stage-token-lanes.test.tsx, web/src/components/stage-tokens.tsx, web/src/components/stage-tokens.test.tsx, web/src/components/stage-token-jobs.test.tsx, web/src/components/agents-panel.test.tsx, web/src/components/statistics/selection-line.tsx, web/src/components/statistics/selection-line.test.tsx, web/src/components/statistics/controls.tsx, web/src/components/statistics/controls.test.tsx, web/src/components/statistics/model-effort.tsx, web/src/components/statistics/model-effort.test.tsx, web/src/components/statistics/agents-math.ts, web/src/components/statistics/agents-math.test.ts, web/src/components/statistics/agents-working.tsx, web/src/components/statistics/agents-working.test.tsx, web/src/components/statistics/statistics-insights.css, web/src/components/plan-overview/models-table.tsx, web/src/components/plan-overview/sample-record.ts, web/src/components/plan-overview/plan-stats-schema.test.ts, web/src/components/plan-overview/plan-overview.contract.test.tsx, web/src/index.css, web/dist/** | doc/plans/briefs/agy-support/common.md, design brief in the w4 and w5 briefs | doc/plans/briefs/agy-support/agy-accounting/w5-web-dashboard.md |

The contract session writes loom/src/tokens/agy_line/contract_tests.rs,
loom/src/tokens/discover_agy/contract_tests.rs, loom/src/commands/usage/agy_contract_tests.rs,
loom/src/plan_stats/agy_contract_tests.rs,
loom/src/commands/status/ui/tui/ledger/tokens_agy_contract_tests.rs,
web/src/components/agy-token-lane.contract.test.tsx and
web/src/lib/statistics/agy-lane.contract.test.ts; they are read-only for every worker.

Tiers. Every row starts at haiku. w2 and w4 stay there: their briefs settle every file, the
exact fields, labels and literals, and the check command; the version bump is a listed set
of literal edits, and the fixture JSON fragments are given in full. w1 moves to sonnet
because it must confirm how the existing source reader treats a journal that loom appends
to and repair may truncate (offset, inode, restart) before wiring a new source kind into
it, and converge the tracker tests that the new column and kind break. w3 moves to sonnet
because it adds a provider to a normalizer whose diagnostics, completeness reasons and
comparison arms are spread over a dozen files and needs open reading to find every arm the
compiler does not flag. w5 moves to sonnet for the breadth of the web change (strict
schemas, five lane maps, two views) and a layout that must hold at three widths. No row needs
opus: the stage adds no concurrency, the tracker reuses its reader, and no input crosses a
trust boundary beyond the journal loom writes itself, which the parser treats as
untrusted text.

Risk checklist. Parsers: the journal line parser is pinned by agy-usage-line-maps-fields
(thought counted once, cache reads outside input, non-usage lines not unreadable). State
and incremental reading: agy-worker-tokens-reach-the-flow (deltas summed once across two
passes, no re-read from offset 0) and agy-session-required-for-a-lane (no source before the
session id). Accounting arithmetic and cross-provider mapping:
agy-usage-provider-rows (vector shape, thinking, stage attribution). Persistence and
sanitizers: plan-stats-keep-the-agy-lane (the lane and the column survive publish and the
archive scan). Identity joins: tui-job-joins-by-provider (no cross-provider join) and, on
the web, agy-lane-is-its-own-provider (provider styling, queued state, agy wording).
Dispatch and cross-provider limits: the test agy_worker_journal_reaches_loom_usage_json runs
the built binary over a seeded agy journal (loom usage --provider agy and all), and
comparison_rules_tests proves a run assigned to three providers validates; the old two-vector
cap is gone. Exhaustive labels and filters: agy-lane-counts-only-agy-workers (the two-way lane
test in the concurrency view). Risks that do not apply: concurrency and locking (no new thread or
lock), security boundaries and sandbox (no process is started), network (none), platform
gating (all code is portable), and migrations (none by rule; old checkpoints and plan
records are refused as today).

Expected critical path: 75 minutes (contracts 10, the w1 and w5 rows about 40 in parallel
with the others, one review round and fixes 15, gate 10).

### Stage 7: integration-verify

Runs the full Rust suite, clippy as errors, format, rustdoc, the web gate (`bun run check`) and
the web build with zero tolerance, then six commands that prove `loom agy`,
`loom agy status --live`, `loom subagents start --provider agy`, `loom pressure --agy-model`,
`loom ask --backend agy` and `loom usage --provider agy` parse on the built binary; behaviour is
proven by the stage contracts and by the dispatch-level tests those stages add, which run the
built binary or the real command path (agy status --live without a login, subagents start,
message and cancel tickets, loom ask and loom pressure through dispatch, loom usage over a
seeded agy journal); the six help checks remain as grammar checks. No stage session and no criterion can run a real agy (criteria run confined with no
network, a stage session cannot start an agy boundary and holds no login), so the stage proves
the rest with the contract suites, `loom map` reach checks, dry runs and a read of the merged
code, and writes the checks that need a signed-in agy into a memory note for the operator. One
logic prober runs first over the boundary, run home, ACP machine, supervisor and agy token
reader. Reviewers, one per group and each given its file list:

1. Boundary and credential handling on Linux and macOS.
2. ACP machine, supervisor, admission, selectors and guards (receives the Probe Report).
3. Pressure pipeline, planner and `loom ask`.
4. Quota and token accounting.
5. Stage signal, doctrine, README and all web and TUI UI.

Every finding is fixed or disputed; none is deferred.

### Stage 8: knowledge-distill

Applies the stale-knowledge corrections listed in the stage (Codex-only boundary, worker lane,
pressure and quota sections, wrong module paths and size figures), adds topics for the agy worker
lane, the agy boundary and agy quota and accounting, records the plan's limits as concerns (no
agy summary backend, uncounted one-shot runs, unmeasured macOS and token refresh behaviour,
borrowed sizing, rejected older plan records) together with the operator checklist, and curates
the stage memories.

## After the Run

Run these in order on a Linux host after the plan merges and the new binary is installed. Every
step needs a network connection and a Google account with agy access.
Record each result; a failure is a bug report against the plan.

1. `loom agy login`: the sign-in completes and `<loom user dir>/agy/home/.gemini/antigravity-cli/antigravity-oauth-token` exists with mode 0600; your own `~/.gemini` is unchanged.
2. `loom agy status --live`: prints `live: SUCCESS` with non-zero input and output tokens (first proof that a copied file token authenticates a fresh state directory).
3. After step 2: `<loom user dir>/agy/runs` and `<loom user dir>/agy/leases` hold no directory. If a run directory remains, or the live run does not report its boundary released, add `--no-server` to the print arguments (one contract replacement) and record it.
4. Create a scratch plan with one stage listing `implementers: [agy, claude]` and one listing `[codex, claude]`, and `loom run` it.
5. From the agy stage's main session: `loom subagents start --provider agy --unit-id iv-a --brief <absolute brief asking for one file and a one-line report> --model gemini-helium --effort high` exits 0, and the record's `manifest.json` under `.loom/work/native-workers/<stage>/` holds `"provider":"agy"`.
6. `loom subagents watch --worker agy:iv-a --timeout 900` ends with the worker succeeded, and the file the brief asked for exists in the worktree.
7. `loom subagents result --worker agy:iv-a` prints the report.
8. The invocation's `events.jsonl` holds, in order: ThreadStarted, TurnStarted, TurnCompleted end_turn, one usage event with non-zero input and output, ReportStored, Terminal succeeded, OwnershipReleased.
9. `<loom user dir>/agy/runs/<invocation id>` and `<loom user dir>/agy/leases/<invocation id>` no longer exist and `~/.gemini` is unchanged.
10. `loom subagents status --worker codex:iv-a` exits 3 and names `agy:iv-a`.
11. Start iv-b with a brief that runs for minutes, then `loom subagents message --worker agy:iv-b --invocation <inv> --delivery steer --message-id m1 --text "Also write NOTE.md"`: the journal gains a TurnCompleted superseded and a Message delivered, and iv-b still finishes with NOTE.md written.
12. Start iv-c and `loom subagents cancel --worker agy:iv-c --invocation <inv> --reason test`: the journal ends with Terminal cancelled within the grace period, and no agy process of it remains.
13. In the codex-only stage, `loom subagents start --provider agy ...` is refused with "does not license the agy lane".
14. In the agy stage, a unit started with `--after agy:iv-a` queues and starts once iv-a has succeeded; `--after codex:iv-a` is refused because iv-a is an agy unit.
15. Rename the login home and restart the daemon: `loom run` prints the agy lane advisory, the dashboard shows "Agy lane unavailable: ...", and a start fails in supervisor preflight with the sign-in reason. Rename it back.
16. `loom pressure <a small plan> --dry-run` lists, per round, the agy review with gemini-4-carbon-high and read-only, and /address. A plan file outside the repository (a copy under the temporary directory) prints "agy review skipped:" with a reason naming the repository and shows no agy step.
17. A real one-round `loom pressure <a small plan>`: `agy-<plan file name>` exists before /address starts, /address cites its findings, the plan's "## Pressure tests" line names "Agy gemini-4-carbon-high", and no report file remains afterwards.
18. Press Ctrl-C during the agy wait of a `loom pressure` run: within 5 seconds no agy process of that run remains and no `agy-<plan file name>` file is left.
19. In the planner, the pressure dialog shows the Agy row (choosing gemini-4-carbon removes xhigh), a started run draws an Agy stop and the activity pill lists "Agy reviewing"; Stop during the agy review ends the run stopped with no agy process left; killing `loom plan` mid-review and starting it again prints "pressure run: interrupted when the last server stopped: <plan>".
20. `loom ask --backend agy --question "<question>" --paths README.md` prints an answer and a usage line.
21. With the daemon running, within 180 s `.loom/work/quota/agy.json` holds a five-hour and a seven-day window and `plan` null; its five-hour `used_percent` equals (1 - the gemini-5h `remaining_fraction`) * 100 of `agy usage --json` run by hand, and the `usage` member of that output reports zero model tokens (if not, record the cost per call).
22. `loom usage --quota` prints an `Agy: 5h ...; 7d ...` line after the Codex line; `loom status --live` and `loom status --web` show an agy quota group (check the TUI line at 120, 90 and 64 columns and the web footer at 1280, 768 and 360 px); removing `agy.json` and reloading removes the group with no placeholder; the statistics page's quota chart lists an "Agy" series.
23. Start the daemon and stop it about 1 s later, while its first agy read is in flight (the poller calls agy at once and the call takes about 3 s): it exits within its 5 s bounded join, no agy, proxy or bwrap process started by loom outlives it, `.loom/work/quota/agy.json` is unchanged or absent with no error text, and the daemon log has no "quota: agy:" failure line. Then list `<loom user dir>/agy/runs` and `<loom user dir>/agy/leases`: both are empty when the boundary was proven released. A leftover pair is the explicit unverified exception: it stays (it holds a copy of the login token) until the boundary is proven released or the machine reboots, and `loom agy status` removes it as soon as its lease proves that; record which case occurred. Repeat with `loom plan`: stopping the plan server returns without waiting for agy, and the agy process still ends within 5 s.
24. While an agy unit runs, `.loom/work/tokens/flow.json` holds an agent of kind "agy" whose id is `agy-` plus the first 8 characters of the ThreadStarted session id, and its input, cache_read, cache_write and output equal the sums over the journal's usage lines.
25. The `loom status --live` token pane shows a row "agy <unit>"; the web stage dialog's Tokens section shows the agy lane with the Agy mark and the job outcome, and the statistics page offers the agy lane, at 360, 768 and 1280 px.
26. `loom usage --provider agy --project . --json` lists one row per answered prompt with source_kind "agy-native"; `--provider all` lists claude, codex and agy.
27. Kill and restart the daemon mid-run: the agy agent's total still equals the journal's sum.
28. Finish the scratch plan: its archived record under `~/.loom/stats/plans/` has schema_version 2 and a model row with lane "agy"; the statistics page's Lane control offers Agy.
29. On a Mac: repeat steps 1 and 2 (first proof of the agy Seatbelt home and the file-token login inside the profile).
30. On a Mac: repeat steps 4 to 9 with one agy worker.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  auto_merge: null
  sandbox:
    enabled: true
    auto_allow: true
    excluded_commands: []
    filesystem:
      deny_read:
      - ~/.ssh/**
      - ~/.aws/**
      - ~/.config/gcloud/**
      - ~/.gnupg/**
      deny_write:
      - ../../**
      allow_write: []
    network:
      allowed_domains:
      - crates.io
      - index.crates.io
      - static.crates.io
      - registry.npmjs.org
      additional_domains: []
      allow_local_binding: false
      allow_unix_sockets: []
      allow_all_unix_sockets: false
      web_tools: []
    linux:
      enable_weaker_nested: false
    command_confinement: confined
  ratchet_files:
  - loom/maintainability-baseline.txt
  - doc/loom/knowledge/check-baseline.txt
  provision:
  - working_dir: web
    command: >-
      test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile
      --ignore-scripts --backend=copyfile --config=/dev/null
  stages:
  - id: agy-boundary
    name: agy module, provider-neutral boundary and loom agy login/status
    description: |
      Add the crate::agy module (models, path lookup, lane verdict, loom-owned login home,
      private per-run home, launch descriptions, confined one-shot runner), make the native
      worker boundary take a provider launch description on Linux and macOS with the Codex
      launch unchanged, split host-only qualification from the Codex nesting probe, and add
      loom agy login and loom agy status [--live]. Read first: the plan's Overview, Decisions
      and the agy-boundary stage section (doc/plans/, by line range), then
      doc/plans/briefs/agy-support/common.md (sections 2 to 4 pin the agy facts and every name
      this stage gives to later stages).
      Use parallel subagents and skills to maximize performance.

      PUBLIC SURFACE (the contract session writes against these; paths under loom/src):
      - native_worker/boundary/launch_spec.rs (new, compiled on every host; boundary/mod.rs
        re-exports pub use launch_spec::{HomeKind, PackageKind, ProviderLaunch}):
        #[derive(Debug, Clone, PartialEq, Eq)] pub struct ProviderLaunch { pub program: PathBuf,
        pub args: Vec<OsString>, pub package: PackageKind, pub home: HomeKind,
        pub extra_env: Vec<(String, String)>, pub protected: Vec<String>,
        pub worktree_writable: bool }.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PackageKind { CodexRelease,
        Executable } (Executable: the canonical file alone, bound read-only at its own path; a
        script is refused). #[derive(Debug, Clone, PartialEq, Eq)] pub enum HomeKind {
        Codex { codex_home: PathBuf }, Agy { run_dir: PathBuf } }.
        pub fn ProviderLaunch::codex(codex_home: PathBuf, codex_program: PathBuf) -> Self:
        args are APP_SERVER_ARGS, package CodexRelease, home Codex, extra_env empty, protected
        [".codex"], worktree_writable true.
      - native_worker/boundary/mod.rs: pub struct BoundarySpec { pub worktree: PathBuf,
        pub launch: ProviderLaunch, pub proxy_socket: PathBuf, pub loom_program: PathBuf,
        pub stage_cache: Option<StageCache>, pub invocation: String } (codex_home and
        codex_program are gone); pub fn BoundarySpec::codex(worktree: PathBuf, codex_home:
        PathBuf, codex_program: PathBuf, proxy_socket: PathBuf, loom_program: PathBuf,
        stage_cache: Option<StageCache>, invocation: String) -> Self.
        pub use probe::{host_boundary_qualified, native_backend_qualified}.
      - native_worker/boundary/probe.rs: pub fn host_boundary_qualified() -> Result<(), String>
        (Linux: the bubblewrap --size gate, the payload boundary and the own pid namespace
        check; macOS: sandbox_exec and payload_boundary; cached in its own OnceLock, measured
        afresh under the same test override native_backend_qualified honours).
        native_backend_qualified keeps its signature and answers. #[cfg(any(target_os =
        "macos", test))] pub(crate) fn qualify_macos_host_from(probes: &impl MacHostProbes) ->
        Result<(), String> asks sandbox_exec, then payload_boundary, stops at the first failure
        and never asks codex_home_honoured. Fixture to copy: FakeMac in
        native_worker/boundary/probe_contract_tests.rs:5-47. #[cfg(target_os = "linux")]
        pub(crate) fn qualify_host_from(probes: &impl HostProbes) -> Result<(), String> asks
        bwrap_help (the --size gate, SIZE_REQUIRED when it is missing), boundary and
        own_pid_namespace, and never nesting; HostProbes and Nesting become pub(crate) so the
        contract can fake them; qualify_from is qualify_host_from, then nesting_gate, with every
        message kept. On a host that is neither Linux nor macOS, host_boundary_qualified returns
        the new constant UNSUPPORTED_HOST_NEUTRAL = "native workers need Linux or macOS",
        declared beside UNSUPPORTED_HOST, which keeps its Codex text for
        native_backend_qualified.
      - native_worker/boundary/seatbelt_profile.rs: #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum SeatbeltHome { Codex(PathBuf), Agy { run_dir: PathBuf, denied: Vec<PathBuf> }
        }. SeatbeltBoundarySpec replaces codex_home: PathBuf with pub home: SeatbeltHome and
        gains pub worktree_writable: bool. For
        SeatbeltHome::Agy: tmp lies below run_dir; run_dir and run_dir/.gemini are canonical
        directories; reads and writes are allowed below run_dir; every denied path is neither
        readable nor writable (rendered after the map-store re-allows), and run_dir is
        re-allowed for reads and writes after those denies. Protected paths are rendered
        whether or not they exist. Validation refuses a worktree that is, contains or lies inside a
        denied path, and a read root inside a denied path other than run_dir and below it. worktree_writable false leaves the
        worktree readable and grants no write below it. profile(spec) (cfg test) and
        profile_with(spec, host) keep their signatures. SBPL reader and fixture to copy:
        native_worker/boundary/seatbelt_profile_contract_tests.rs:25-271 (reader) and :274-297
        (fixture). pub(crate) fn agy_seatbelt_home(run_dir: &Path, host_home: Option<&Path>,
        agy_root: &Path) -> SeatbeltHome builds the SeatbeltHome::Agy of an agy launch with its
        denied list ($HOME/.gemini, $HOME/.config/antigravity and the agy root); it is
        compiled on every host and is the only builder of an agy SeatbeltHome that
        macos_spec.rs uses.
      - native_worker/boundary/private_root.rs: reclaim_into(mac: Option<&MacIdentity>,
        quiescence: Quiescence, host_sessions: Option<&Path>) -> Result<Quiescence, String> and
        remove(root: &Path, invocation: &str) -> std::io::Result<()> keep their signatures and
        also accept an agy run root, the absolute <...>/agy/runs/<invocation>: reclaim removes
        it after Released and moves no rollout from it. Fixture to copy:
        native_worker/boundary/private_root_rollouts_tests.rs:20-40 (MacIdentity and a
        sessions tree).
      - native_worker/boundary/private_fs.rs (new, pub(crate) mod, every unix host): the
        no-follow helpers moved out of private_root.rs: pub(crate) fn walk(path: &Path) ->
        std::io::Result<OwnedFd>; pub(crate) fn owned_dir(parent: BorrowedFd<'_>, name: &str,
        exclusive: bool) -> anyhow::Result<OwnedFd>; pub(crate) fn copy_private(source_dir:
        &Path, name: &str, target: BorrowedFd<'_>) -> anyhow::Result<()> (unchanged, the macOS
        Codex caller); pub(crate) fn copy_private_at(source: BorrowedFd<'_>, name: &str, target:
        BorrowedFd<'_>) -> anyhow::Result<()> (the source opened relative to a walked directory
        with O_NOFOLLOW); pub(crate) fn walk_or_create(path: &Path) -> anyhow::Result<OwnedFd>
        (walk; a missing leaf is created 0700 under its walked parent; an existing directory is
        never chmodded).
      - native_worker/proxy/mod.rs: pub(crate) const SOCKET_NAME and pub(crate) fn socket_dir.
        native_worker/supervisor/mod.rs: pub(crate) use teardown::{retire_recorded, stop_unrecorded},
        with pub(crate) fn retire_recorded(process: &mut OwnedProcess, identity: &BoundaryIdentity)
        -> Quiescence and pub(crate) fn stop_unrecorded(boundary: SpawnedBoundary) -> Quiescence
        (body unchanged); run_from_dir builds its spec with BoundarySpec::codex.
      - native_worker/boundary/linux_home.rs: an agy launch refuses any bind source (worktree,
        read roots, stage cache root, package root) whose canonical path is, contains or lies
        inside the agy root, except the home bind run_dir/.gemini -> <HOME>/.gemini; with a
        writable worktree each absent protected name is created (mkdirat at an O_NOFOLLOW
        worktree descriptor, a symlink refused) and bound read-only. The Codex plan does
        neither.
      - agy/mod.rs (new, every host): the constants and functions of common.md section 4 with
        those exact names and values, all pub, plus pub const AGY_CLI_MISSING: &str = "agy CLI
        not found in PATH or common install locations" and pub const AGY_NOT_SIGNED_IN: &str =
        "agy is not signed in for loom; run loom agy login". pub fn agy_efforts(model: &str) ->
        &'static [&'static str]; pub fn resolve_agy_model(id: &str) -> Option<&'static str>;
        pub fn agy_model_id(model: &str, effort: &str) -> Option<String>; pub fn find_agy_path()
        -> anyhow::Result<PathBuf>. Modules: pub mod home; pub mod launch; pub mod print;
        pub(crate) mod lane; pub use lane::{agy_lane, AgyLane}.
      - agy/lane.rs: #[derive(Debug, Clone, PartialEq, Eq)] pub enum AgyLane {
        Unavailable(String), Native } with impl Default giving Unavailable(String::new()) (as
        CodexLane in codex_backend.rs; the signal stage's EmbeddedContext derives Default);
        pub fn agy_lane() -> AgyLane, which starts no agy process and is cheap to call
        repeatedly (a path search, host_boundary_qualified cached once per process, a static
        sign-in check); pub(crate) fn
        lane_from(cli_found: bool, host: Result<(), String>, signed_in: bool) -> AgyLane: not
        found gives AGY_CLI_MISSING, else a host Err gives its text, else not signed in gives
        AGY_NOT_SIGNED_IN, else Native.
      - agy/home.rs (with the #[path] child home_sweep.rs): pub const TOKEN_FILE: &str =
        "antigravity-oauth-token"; pub const SESSION_FILE: &str =
        "antigravity-oauth-token-unified-session"; pub fn login_home() -> anyhow::Result<PathBuf>
        (<loom user dir>/agy/home, creates nothing); pub fn agy_root_of(loom_user_dir: &Path) ->
        PathBuf; pub fn ensure_agy_roots(home: Option<&Path>, loom_user_dir: Option<&Path>) ->
        anyhow::Result<()> (creates <home>/.loom/agy and <loom_user_dir>/agy, 0700, each only
        under an existing parent; an existing one is left as it is); pub fn signed_in(login_home:
        &Path) -> bool (TOKEN_FILE under login_home/.gemini/antigravity-cli, reached with no link
        at any component, is a regular non-empty file; no process starts); pub struct RunHome;
        pub fn RunHome::create(login_home: &Path, run_id: &str, rules: Option<&str>) ->
        anyhow::Result<RunHome>; pub fn root(&self) -> &Path; pub fn state_dir(&self) -> &Path;
        pub fn run_id(&self) -> &str; pub fn mark_spawn_begun(&self) -> anyhow::Result<()>; pub
        fn record_boundary(&self, identity: &BoundaryIdentity) -> anyhow::Result<()>; pub fn
        finish(self, quiescence: &Quiescence) -> anyhow::Result<bool> (Released removes the run
        directory then the lease, true; Unverified keeps both, false); pub fn remove(self) ->
        anyhow::Result<()> (already gone is Ok; an error holding "spawn began" once
        mark_spawn_begun ran); pub fn sweep_run_homes() -> anyhow::Result<usize>; pub(crate) fn
        sweep_runs_in(agy_root: &Path) -> anyhow::Result<usize> (count reclaimed). Layout: the
        agy root is login_home's parent; root() is <agy root>/runs/<run_id> (0700) and run_id
        must be an invocation id (native_worker::ids::validate_invocation_id); state_dir() is
        root()/.gemini; root()/tmp exists; the two token files are copied to
        state_dir()/antigravity-cli, 0600, SESSION_FILE skipped when absent, TOKEN_FILE missing
        is an error holding AGY_NOT_SIGNED_IN, a symlinked token, a symlinked ancestor or a
        non-regular token is an error and leaves no run directory and no lease; rules are
        written to state_dir()/GEMINI.md, 0600, and rules over 24,000 bytes are refused; nothing
        else of the login home is read. The lease is <agy root>/leases/<run_id>/ (0700), written
        before the run directory and removed after it: owner "<pid> <start> <pidns> <boot id>"
        (start from crate::process::process_start_time, pidns the link target of
        /proc/self/ns/pid on Linux, boot id from crate::process::boot_id::os_boot_id; each "-"
        when unavailable), spawn (empty, from mark_spawn_begun) and boundary.json (from
        record_boundary). sweep_runs_in keeps a lease whose pidns is not "-" and differs from the
        caller's, a lease whose owner runs with its recorded start, and a lease under 600 s old
        whose owner file is missing or unparseable; for a gone owner it reclaims (run directory,
        then lease) a run with no spawn marker, a run whose boot id differs from the current
        one, and a run whose boundary.json verify_quiescent proves Released; it keeps an
        Unverified run and a spawn without boundary.json. A run directory with no lease is
        removed once its mtime is 600 s old. Nothing inside a run directory is read. create runs
        sweep_runs_in first.
      - agy/launch.rs: pub const AGY_ENV: [(&str, &str); 2] =
        [("AGY_CLI_FORCE_FILE_TOKEN_STORAGE", "1"), ("AGY_CLI_DISABLE_AUTO_UPDATE", "1")];
        pub const AGY_PROTECTED: [&str; 4] = [".claude", ".codex", ".agents", ".gemini"];
        pub fn worker_launch(program: PathBuf, run: &RunHome) -> ProviderLaunch (args ["acp",
        "--dangerously-skip-permissions"], worktree writable); pub fn print_launch(program:
        PathBuf, run: &RunHome, request: &PrintRequest) -> anyhow::Result<ProviderLaunch> (args
        exactly ["--input-format", "stream-json", "--output-format", "stream-json", "--model",
        "<model>-<effort>", "--dangerously-skip-permissions", "-p", ""]; worktree_writable =
        request.writable; extra_env = AGY_ENV then
        request.extra_env, a request variable named like an AGY_ENV entry refused; an unknown
        model or effort refused); pub fn usage_launch(program: PathBuf, run: &RunHome) ->
        ProviderLaunch (args ["usage", "--json"], worktree read-only). Every launch has package
        Executable, home HomeKind::Agy { run_dir: run.root() }, protected AGY_PROTECTED and
        extra_env starting with AGY_ENV. No launch puts the prompt in args.
      - agy/print.rs, print_stop.rs, print_parse.rs and print_run.rs: the PrintRequest (no
        extra_writable), PrintStatus, AgyUsage, PrintOutcome, PrintStop, AgyRunEnd, PrintEnd,
        PrintRun, spawn_print, run_print and usage_json of common.md section 4, with
        #[derive(Debug, Clone)] on PrintRequest, #[derive(Debug, Clone, Copy, PartialEq, Eq)] on
        PrintStatus, #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] on AgyUsage,
        #[derive(Debug, Clone, PartialEq)] on PrintOutcome, #[derive(Debug, Clone, Default)] on
        PrintStop and #[derive(Debug)] on AgyRunEnd, all fields pub. pub const
        AGY_PROMPT_MAX_BYTES: usize = 180_000; pub const AGY_RESULT_LINE_MAX: usize = 8 * 1024 *
        1024; pub const AGY_SANDBOX_REFUSAL: &str = "agy needs loom's own sandbox and cannot
        start inside another one"; pub fn prompt_line(prompt: &str) -> String (one JSON object
        {"event":"user","message":{"content":<prompt>}} serialised with serde_json, then one
        newline); pub fn parse_print_outcome(stdout: &[u8]) -> anyhow::Result<PrintOutcome> (the
        last line that parses as a JSON object whose "event" is "result"; status "SUCCESS" or
        "ERROR"; usage fields mapped by name, missing ones 0; duration_seconds into
        duration_secs; no result line is an Err whose text holds "no result event"); pub fn
        collect_result_lines(reader: impl std::io::BufRead) -> std::io::Result<Vec<u8>> (reads
        through crate::process::lines::read_bounded_line, retains at most
        AGY_RESULT_LINE_MAX + 1 bytes of any line, drops an overlong or unterminated line, keeps
        only the last line holding a result event). pub struct PrintStop with pub fn new() ->
        Self, pub fn from_flag(flag: Arc<AtomicBool>) -> Self, pub fn stop(&self), pub fn
        is_stopped(&self) -> bool, pub fn stop_and_wait(&self, limit: Duration) -> bool. pub enum
        AgyRunEnd<T> { Exited(anyhow::Result<T>), TimedOut { after: Duration }, Stopped } with
        pub fn into_result(self) -> anyhow::Result<T> (TimedOut: Err "agy did not finish within
        <n> s"; Stopped: Err "agy run stopped"); pub type PrintEnd = AgyRunEnd<PrintOutcome>. pub
        fn spawn_print(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<PrintRun>; pub
        struct PrintRun (Send) with pub fn is_finished(&self) -> bool, pub fn stopper(&self) ->
        PrintStop, pub fn wait(self) -> PrintEnd; pub fn run_print(request: &PrintRequest) ->
        anyhow::Result<PrintOutcome>; pub fn usage_json(timeout: Duration, stop: &PrintStop) ->
        anyhow::Result<AgyRunEnd<String>>. spawn_print refuses a prompt over AGY_PROMPT_MAX_BYTES
        with an error holding "180000" before it resolves the binary, the login or the boundary,
        and creates no run directory then. One owner thread per run spawns the boundary, writes
        the prompt, enforces request.timeout and the stop handle whether or not any caller polls,
        and tears down: retire_recorded with the recorded identity, stop_unrecorded when
        identity_for failed, on a stop or deadline a Linux SIGKILL of the group first (the leader
        still unreaped), then RunHome::finish, so the run directory and lease go only on
        Released. Exit is polled only with OwnedProcess::wait_unreaped. There is no pid() and no
        cancel(); other threads end a run only through its PrintStop. print_run.rs starts the
        run's proxy with exactly crate::agy::AGY_SANDBOX_DOMAINS as its allowlist.
      - commands/agy/mod.rs: pub fn run_agy_login() -> anyhow::Result<()>; pub fn
        run_agy_status(live: bool) -> anyhow::Result<()>. cli/types_agy.rs: pub enum
        AgyCommands { Login, Status { #[arg(long)] live: bool } }; Commands::Agy { command:
        AgyCommands }; cli/dispatch.rs: fn dispatch_agy(command: AgyCommands) ->
        anyhow::Result<()>, with the Commands::Agy arm in whichever loom/src/cli/dispatch*.rs
        file holds the main dispatch match (located by symbol; a sibling plan may move it to
        cli/dispatch_commands.rs). Status output lines (stdout, in order): "agy: <path>" or
        "agy: not found"; "login home: <path> (signed in)" or "login home: <path> (not signed
        in; run loom agy login)"; "lane: native" or "lane: unavailable: <reason>"; with --live
        one more line, one of "live: <SUCCESS|ERROR> \"<response>\" in <secs> s; tokens input
        <n>, output <n>, thinking <n>, cache read <n>, total <n>", "live: failed: <error>", or,
        when the lane is not native, "live: skipped: <reason>". Status and login never start
        agy outside loom's boundary except the login command's own agy login --no-browser.
        login refuses, before anything else, when LOOM_STAGE_ID or LOOM_SESSION_ID is set and
        non-blank, with an error holding "loom session". CLI fixture:
        loom/tests/agy_cli_contracts.rs declares #[path = "test_support/mod.rs"] mod
        test_support; (as loom/tests/worktree_cleanup_guidance.rs:6-7 does) and spawns the
        binary only through test_support::loom_command() (loom/tests/test_support/mod.rs), which
        removes every LOOM_* variable; the file never names CARGO_BIN_EXE_loom, so
        integration::binary_spawn_guard passes without listing it.
      - sandbox/settings/policy.rs: pub(crate) const AGY_DEFAULT_ROOT_DENY: &str = "~/.loom/agy";
        pub(crate) fn agy_root_denies(home: Option<&Path>, loom_user_dir: Option<&Path>) ->
        Vec<String> (AGY_DEFAULT_ROOT_DENY, then "/" + the canonical-or-lexical
        <loom_user_dir>/agy unless it equals the canonical-or-lexical <home>/.loom/agy);
        deny_read_patterns chains it after mandatory_deny_read. plan_session/sandbox/reads.rs
        read_denies adds <home>/.loom/agy and <planning root's parent>/agy (when different),
        canonical-or-lexical, after the home planning root. Entries are plain directories, never
        globs. ensure_agy_roots runs before every stage capsule and planning sandbox is written
        (orchestrator/terminal/launch/prepare/host.rs, plan_session/sandbox/mod.rs
        write_session_sandbox); its failure is logged and never blocks a session.
        commands/ask/payload.rs is_sandbox_denied also covers both agy roots.
      Contract files hold only contract tests; write any helper they need inside the file.
      Tests set HOME and LOOM_HOME to temporary directories and never read the host's agy
      login.

      KEPT SIGNATURES: mounts::worktree(command, w, claude) stays as the Codex wrapper, and a new
      mounts::worktree_with(command, w, protected: &[String], require_claude: bool, writable:
      bool) serves both providers (the wrapper calls it); linux::Plan::payload(worktree,
      Option<&Path>, program, args), Plan::codex, spawn_payload and
      spawn_payload_with_codex_home keep their signatures and behaviour. Their callers in
      native_worker/boundary/tests.rs, tmp_tests.rs, probe_host_tests.rs, scratch_tests.rs and
      policy_tests.rs, native_worker/runtime_contract_tests.rs, and
      native_worker/supervisor/tests.rs and supervisor/teardown_tests.rs stay unedited.

      SIZE RULES: no production function may pass 50 lines (FUNCTION_LINE_LIMIT in
      loom/tests/maintainability/scanner.rs, enforced by the maintainability criterion).
      linux::command (48 lines), macos_spec::plan (47), macos::started (47), Plan::real and
      supervisor run_from_dir (50) take each provider branch as a helper instead of growing;
      BoundarySpec::codex(..) in run_from_dir adds no line. No production file may pass 400
      lines: native_worker/boundary/linux_home.rs is required (the agy home binds, the
      executable package, protected-name preparation and the exposure checks, a #[path] child of
      linux.rs), and macos.rs (316 lines) puts the agy launch in the #[path] child
      native_worker/boundary/macos_agy.rs. agy/home.rs puts the lease reader and the sweep in the
      #[path] child agy/home_sweep.rs, and agy/print.rs puts PrintStop in agy/print_stop.rs.

      CODEX LAUNCH PROOF: the Seatbelt profile is frozen by the contract codex-launch-unchanged.
      The Linux Codex argv has no byte-level contract, because linux::command resolves bwrap on
      PATH (os_confine/bwrap.rs base) and its read roots and Cargo scratch come from the host;
      it is covered by the position tests in native_worker/boundary/tests.rs, codex_home_tests.rs
      and policy_tests.rs, which pass unedited, and by the reviewer's read of the diff. The agy
      Linux binds are frozen by the contract agy-linux-plan-binds-only-the-run-home; w1's
      agy_linux_tests.rs boundary tests skip where bubblewrap cannot nest, so the exposure rule
      rests on that contract.

      WORKERS: the table in the plan's agy-boundary section is authoritative. Territories are
      DISJOINT. Workers NEVER spawn subagents. Spawn all six BY AGENT TYPE in ONE message, each
      with the fixed prompt plus "Your brief: <path>. Read it in full before anything else.":
      w1-boundary-core, w2-boundary-macos and w3-agy-home as loom-senior-software-engineer
      (opus), w4-agy-print as loom-software-engineer (sonnet, effort high), w5-agy-surface as
      loom-software-developer (haiku), w6-session-denies as loom-software-engineer (sonnet, effort
      high). Briefs are in doc/plans/briefs/agy-support/agy-boundary/:
      w1-boundary-core.md, w2-boundary-macos.md, w3-agy-home.md, w4-agy-print.md,
      w5-agy-surface.md, w6-session-denies.md. Name the frozen contract files read-only in every prompt. This stage
      starts no codex unit. A worker that fails clear acceptance moves up one tier with its
      evidence. Route review fixes in boundary code to one loom-senior-software-engineer, the
      rest to one loom-software-engineer.

      INVARIANTS: the Codex launch is unchanged byte for byte on both platforms (Linux argv
      and environment, the Seatbelt profile text, the macOS environment); the login home and
      every agy run directory but the current one and every lease are neither readable nor writable
      inside a boundary on either platform, and the agy tree is denied to every stage and planning
      session; nothing is ever copied from a run directory back into the
      login home; the prompt reaches agy on stdin only; every agy launch carries AGY_ENV; on
      macOS every agy launch carries the boundary marker variable naming its run id (the
      quiescence scan finds its processes by it); reclaim never moves a rollout out of an agy
      run root; host_boundary_qualified never runs Codex; each agy one-shot run has one owner
      thread that spawns, enforces the deadline and the stop handle, signals and reaps
      (bubblewrap's --die-with-parent follows the spawning thread,
      native_worker/boundary/linux.rs:338); a run directory and its lease are removed only after
      a proven release; on a writable agy worktree every protected name is read-only inside the
      boundary whether or not it existed before.
      Exposure facts the reviewers check against and knowledge records: the token copy is
      readable by every process inside an agy boundary; the proxy inspects no TLS; with agy's
      own sandbox off, a command an agy worker runs can reach the three allowlisted hosts
      through the bridge (the Codex lane relies on Codex's seccomp for that; agy has none).

      INTEGRITY: expected edits to existing test files, none of which changes an assertion
      statement: native_worker/boundary/codex_home_tests.rs and
      native_worker/boundary/read_roots_contract_tests.rs (the BoundarySpec literal becomes
      BoundarySpec::codex), native_worker/boundary/seatbelt_profile_kernel_tests.rs and
      seatbelt_profile_kernel_cargo_tests.rs (macOS only, same change),
      native_worker/boundary/seatbelt_profile_tests.rs and
      native_worker/boundary/seatbelt_profile_contract_tests.rs (the SeatbeltBoundarySpec
      literal takes home: SeatbeltHome::Codex(..) and
      worktree_writable: true, and reads of spec.codex_home read a local binding of the
      same path), native_worker/boundary/probe_tests.rs (added tests only),
      native_worker/boundary/probe_mac_fixture.rs (the BoundarySpec struct literal only),
      native_worker/boundary/seatbelt_profile_contract_tests.rs (also the SBPL reader made
      pub(super), no assertion), sandbox/settings/policy/tests.rs
      (adds_mandatory_credentials_and_filters_parent_traversal installs a user-config redirect and
      its expected list gains "~/.loom/agy" and the redirected agy root: the one changed assertion
      of the stage; other tests are added), plan_session/sandbox/tests_kinds_fixture.rs
      (expected_read_denies gains the two agy roots), plan_session/guard/tests_reads.rs,
      commands/ask/payload_tests.rs and loom/tests/credential_guard_read_contracts.rs (added tests
      only). Any other TI-edit event is a defect. Paste this line into every
      reviewer prompt.

      GATE: run loom check agy-boundary once beside the final review round; fix failures and
      re-check with --criterion <n>. macOS clippy runs from Linux as an acceptance criterion
      (aarch64-apple-darwin target, stub cc and ar); macOS runtime behaviour is run by no gate
      and is the operator's steps 29 and 30 under "After the Run".

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Adds the agy module, a loom-owned agy login (loom agy login) and a status check
      (loom agy status), and lets the native worker boundary run agy as well as Codex,
      with agy's credentials copied into a private per-run home.
    dependencies: []
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: >-
        d="${TMPDIR:-/tmp}/loom-mac-stubs" && mkdir -p "$d" &&
        printf '#!/bin/sh\nwhile [ $# -gt 0 ]; do [ "$1" = -o ] && : > "$2"; shift; done\n' > "$d/cc" &&
        printf '#!/bin/sh\nfor a; do case $a in *.a) : > "$a";; esac; done\n' > "$d/ar" &&
        chmod +x "$d/cc" "$d/ar" &&
        CC_aarch64_apple_darwin="$d/cc" AR_aarch64_apple_darwin="$d/ar"
        CARGO_TARGET_DIR="$d/target" cargo clippy --manifest-path loom/Cargo.toml
        --target aarch64-apple-darwin --all-targets -- -D warnings
      timeout_secs: 1800
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib agy::'
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib native_worker::supervisor
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib native_worker::proxy
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::agy
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan_session::guard
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::ask::payload
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test credential_guard_read_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test agy_cli_contracts
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --test integration --
        binary_spawn_guard stand_in_signal_guard
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    setup: []
    files:
    - loom/src/lib.rs
    - loom/src/agy/**
    - loom/src/native_worker/boundary/**
    - loom/src/native_worker/supervisor/mod.rs
    - loom/src/native_worker/supervisor/teardown.rs
    - loom/src/native_worker/proxy/mod.rs
    - loom/src/cli/mod.rs
    - loom/src/cli/types.rs
    - loom/src/cli/types_agy.rs
    - loom/src/cli/dispatch*.rs
    - loom/src/commands/mod.rs
    - loom/src/commands/agy/**
    - loom/src/process/sandbox_probe/needs.rs
    - loom/tests/agy_cli_contracts.rs
    - loom/src/sandbox/settings/policy.rs
    - loom/src/sandbox/settings/policy/tests.rs
    - loom/src/plan_session/sandbox/reads.rs
    - loom/src/plan_session/sandbox/mod.rs
    - loom/src/plan_session/sandbox/tests_kinds_fixture.rs
    - loom/src/plan_session/guard/tests_reads.rs
    - loom/src/orchestrator/terminal/launch/prepare/host.rs
    - loom/src/commands/ask/payload.rs
    - loom/src/commands/ask/payload_tests.rs
    - loom/tests/credential_guard_read_contracts.rs
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/agy/mod.rs
    - loom/src/agy/lane.rs
    - loom/src/agy/home.rs
    - loom/src/agy/home_sweep.rs
    - loom/src/agy/launch.rs
    - loom/src/agy/print.rs
    - loom/src/agy/print_stop.rs
    - loom/src/agy/print_parse.rs
    - loom/src/agy/print_run.rs
    - loom/src/native_worker/boundary/launch_spec.rs
    - loom/src/native_worker/boundary/linux_home.rs
    - loom/src/native_worker/boundary/private_fs.rs
    - loom/src/native_worker/boundary/seatbelt_validate.rs
    - loom/src/native_worker/boundary/macos_agy.rs
    - loom/src/commands/agy/mod.rs
    - loom/src/commands/agy/login.rs
    - loom/src/commands/agy/status.rs
    - loom/src/cli/types_agy.rs
    wiring:
    - source: loom/src/native_worker/supervisor/mod.rs
      pattern: BoundarySpec::codex(
      description: the Codex worker supervisor builds its boundary through the Codex constructor
      literal: true
    - source: loom/src/cli/dispatch*.rs
      pattern: Commands::Agy
      description: the top-level dispatcher routes loom agy to its subcommands
      literal: true
    - source: loom/src/agy/print_run.rs
      pattern: AGY_SANDBOX_DOMAINS
      description: the one-shot runner starts its proxy with the agy allowlist
      literal: true
    - source: loom/src/native_worker/boundary/macos_spec.rs
      pattern: agy_seatbelt_home(
      description: the macOS launch builds its agy Seatbelt home through the shared builder
      literal: true
    - source: loom/src/sandbox/settings/policy.rs
      pattern: agy_root_denies(
      description: the stage deny list chains the agy root denies after the mandatory credentials
      literal: true
    - source: loom/src/plan_session/sandbox/reads.rs
      pattern: '.join("agy")'
      description: the planning read denies cover the default and the effective agy roots
      literal: true
    - source: loom/src/orchestrator/terminal/launch/prepare/host.rs
      pattern: ensure_agy_roots(
      description: the agy roots exist before a stage capsule is written
      literal: true
    - source: loom/src/plan_session/sandbox/mod.rs
      pattern: ensure_agy_roots(
      description: the agy roots exist before a planning sandbox is written
      literal: true
    - source: loom/src/agy/print_run.rs
      pattern: stop_unrecorded(
      description: the one-shot runner retires a boundary without a recorded identity through the shared path
      literal: true
    - source: loom/src/agy/print_run.rs
      pattern: record_boundary(
      description: the one-shot runner records the boundary identity in the run's lease
      literal: true
    - source: loom/src/agy/print_parse.rs
      pattern: read_bounded_line(
      description: the result collector reads stdout with the bounded line reader
      literal: true
    reachable:
    - symbol: run_agy_status
      from: dispatch_agy
      description: loom agy status is dispatched from the CLI
    - symbol: run_agy_login
      from: dispatch_agy
      description: loom agy login is dispatched from the CLI
    - symbol: spawn_print
      from: run_agy_status
      description: loom agy status --live runs its prompt through the confined runner
    - symbol: host_boundary_qualified
      from: agy_lane
      description: the agy lane verdict asks the host-only qualification
    - symbol: sweep_runs_in
      from: run_agy_status
      description: loom agy status sweeps leftover run directories
    - symbol: agy_root_denies
      from: capsule_settings
      description: every stage capsule denies the agy roots
    - symbol: ensure_agy_roots
      from: write_session_sandbox
      description: planning sessions create the agy roots before denying them
    before_stage:
    - command: >-
        rg -U -q 'pub struct BoundarySpec \{[^}]*\n\s*(pub(\([a-z]+\))? )?codex_home:'
        loom/src/native_worker/boundary/mod.rs
      exit_code: 0
      description: BoundarySpec still carries the Codex home as a field of its own
    after_stage:
    - command: >-
        rg -U -q 'pub struct BoundarySpec \{[^}]*\n\s*(pub(\([a-z]+\))? )?codex_home:'
        loom/src/native_worker/boundary/mod.rs
      exit_code: 1
      description: BoundarySpec no longer carries the Codex home as a field of its own
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    contracts:
    - id: lane-names-the-missing-login
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        lane_from(true, Ok(()), false), lane_from(false, Err(x), false) and
        lane_from(true, Err(boundary reason), true); checks Unavailable(AGY_NOT_SIGNED_IN),
        Unavailable(AGY_CLI_MISSING) and Unavailable(boundary reason), and that
        lane_from(true, Ok(()), true) is Native
      rejects: >-
        a lane that reports Native for a host without a loom login, so every agy run waits
        60 s on a sign-in URL and fails
    - id: print-takes-last-result-event
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        parse_print_outcome over an init line, two step_update lines and a last line
        {"event":"result","result":{"status":"SUCCESS","response":"OK","duration_seconds":3.5,
        "usage":{"input_tokens":13085,"output_tokens":12,"thinking_tokens":7,
        "cache_read_tokens":0,"total_tokens":13097}}}; checks status Success, response OK,
        usage 13085, 12, 7, 0, 13097 in field order and duration_secs 3.5; then
        parse_print_outcome over an init line and a step_update line only; checks it returns
        Err whose text contains 'no result event'
      rejects: >-
        a parser that reads the first JSON line, one that adds thinking_tokens to input, or one
        that returns an empty Success when agy died before its result line (the boundary
        collapses agy's exit status, so stdout is the only evidence)
    - id: large-output-keeps-the-result
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        collect_result_lines over a reader of 40,000 step_update lines of 1,000 bytes each
        followed by one result line; checks parse_print_outcome of the returned bytes is
        Success and the returned buffer is shorter than 1 MiB
      rejects: >-
        a reader that keeps the first N bytes of stdout and drops the result line once a
        run's output outgrows the cap
    - id: prompt-line-survives-quotes-and-newlines
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        prompt_line over a prompt holding a double quote, a backslash, two newlines and a
        multi-byte character; checks the result ends with exactly one newline, holds no other
        newline, and parses as JSON whose event is user and message.content equals the prompt
      rejects: >-
        a line built with format! that breaks on a quote or splits the prompt into several
        stdin lines
    - id: print-launch-keeps-the-prompt-off-argv
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        a RunHome created from a temporary login home holding a token file, then print_launch
        for a PrintRequest whose prompt is PROMPT-MARKER-7, model gemini-helium, effort high,
        writable false; checks args equal the nine pinned print arguments with model
        gemini-helium-high, no arg contains PROMPT-MARKER-7, worktree_writable is false and
        home is HomeKind::Agy with run_dir equal to the run home's root
      rejects: >-
        a launch that passes the prompt as the -p value, where every local process can read
        it and long prompts hit the argument limit
    - id: agy-launch-forces-file-tokens
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        worker_launch and usage_launch for a RunHome from a temporary login home; checks each
        extra_env holds AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1 and AGY_CLI_DISABLE_AUTO_UPDATE=1,
        protected holds .agents and .gemini, package is PackageKind::Executable and the worker
        args are acp and --dangerously-skip-permissions
      rejects: >-
        a launch that leaves agy on its keyring, which needs a D-Bus session bus the boundary
        does not have, or lets the worker rewrite the project's agy hooks
    - id: run-home-copies-only-tokens
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        a temporary agy root whose home/.gemini holds antigravity-cli/{TOKEN_FILE,
        SESSION_FILE, settings.json}, config/hooks.json, config/mcp_config.json and GEMINI.md;
        RunHome::create with a minted invocation id and rules RULES-TEXT; checks state_dir
        holds exactly GEMINI.md (RULES-TEXT, mode 0600) and antigravity-cli with the two token
        files (mode 0600, contents equal), and that root is <agy root>/runs/<id>; then a login
        home whose TOKEN_FILE is a symlink to a file outside the agy root; checks
        RunHome::create returns Err and the runs directory holds no entry for that id; then a
        login home whose .gemini is a symlink to a directory holding a regular token file; checks
        RunHome::create returns Err and neither runs nor leases holds an entry for that id
      rejects: >-
        a copy of the whole login .gemini, which hands the worker the operator's hooks, MCP
        servers and rules, or a copy through std::fs::copy that follows the link and puts
        another file's contents into a model-readable run directory, or a final-component
        O_NOFOLLOW that a linked ancestor walks around
    - id: sweep-removes-only-dead-owners
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        an agy root with four leases and their run directories: a lease whose owner names this
        process with its real start time and pidns; one naming this pid with that start time
        plus one, this pidns and no spawn marker; one naming a pid that is not running with pidns
        "pid:[1]"; one naming a pid that is not running with this pidns, the current boot id, a
        spawn marker and no boundary.json; plus a run directory with no lease whose mtime is
        601 s old, and a run directory holding a forged owner file naming a dead pid while its
        lease names this process; sweep_runs_in(agy root); checks it returns 2, the reused-pid
        run with its lease and the lease-less old run directory are gone, and every other run
        directory and lease remains
      rejects: >-
        a sweep that checks the pid alone, so a reused pid keeps a dead run's token copy on disk
        forever; one that removes a live run started from another PID namespace; one that trusts
        a marker a worker can write inside its run directory; or one that removes a run whose
        boundary began spawning and was never proven released
    - id: oversized-prompt-refused-before-start
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        LOOM_HOME and HOME pointed at an empty temporary directory under a serial guard, then
        spawn_print for a prompt of AGY_PROMPT_MAX_BYTES + 1 bytes; checks Err whose text
        contains 180000 and that the temporary directory holds no agy directory afterwards
      rejects: >-
        a runner that hands agy the whole prompt, which agy cuts by about 108,000 bytes
        without saying so
    - id: host-qualification-skips-codex-probe
      file: loom/src/native_worker/boundary/agy_contract_tests.rs
      scenario: >-
        qualify_macos_host_from over a fake macOS host whose codex_home_honoured fails;
        checks Ok(()) and that only sandbox_exec and payload_boundary were asked, in that
        order; then a fake whose payload_boundary fails gives that probe's reason; in a
        #[cfg(target_os = "linux")] block, qualify_host_from over a fake HostProbes whose
        nesting() panics and whose other probes pass gives Ok(()), and a fake whose bwrap_help
        text lacks --size gives Err(SIZE_REQUIRED)
      rejects: >-
        an agy lane built on native_backend_qualified or on the Codex nesting probe, which
        refuses agy on every host where Codex is missing or its sandbox cannot nest
    - id: agy-profile-hides-login-home
      file: loom/src/native_worker/boundary/agy_contract_tests.rs
      scenario: >-
        a SeatbeltBoundarySpec whose home is agy_seatbelt_home(<root>/loom/agy/runs/<id>,
        Some(<root>/home), <root>/loom/agy), tmp at run_dir/tmp and a read root <root>/loom;
        checks the home is SeatbeltHome::Agy whose denied list holds <root>/home/.gemini,
        <root>/home/.config/antigravity and <root>/loom/agy, then file-read-data is denied on
        <root>/loom/agy/home/.gemini/antigravity-cli/antigravity-oauth-token, on another run
        directory's file and on <root>/home/.gemini/x, and read and write are granted on
        run_dir/.gemini/antigravity-cli/x and run_dir/tmp/x
      rejects: >-
        a profile that leaves the login home readable through a read root, or re-allows the
        whole agy root after the deny
    - id: agy-root-reclaim-moves-no-rollout
      file: loom/src/native_worker/boundary/agy_contract_tests.rs
      scenario: >-
        a run root <tmp>/agy/runs/<id> holding codex-home/sessions/rollout-x.jsonl, a
        MacIdentity whose scratch_root is that root and invocation that id, then reclaim_into
        with Quiescence::Released and an empty host sessions directory; checks Ok(Released),
        the host sessions directory is still empty and the run root is gone
      rejects: >-
        a reclaim generalised by parent name only that still moves rollouts, so a worker can
        plant a rollout in the operator's Codex sessions tree
    - id: codex-launch-unchanged
      file: loom/src/native_worker/boundary/agy_contract_tests.rs
      scenario: >-
        the Codex fixture of seatbelt_profile_contract_tests.rs (worktree, tmp, codex-home and
        toolchain under one canonical temp root, the PROTECTED entries, PROXY_SOCKET and
        BRIDGE_PORT) with home SeatbeltHome::Codex(<root>/codex-home), worktree_writable true,
        rendered with profile_with and HostFiles::default(); every
        occurrence of the temp root in the text is replaced by /ROOT; checks the SHA-256 and the
        byte length of the result equal the values the contract session recorded by the same
        render and replacement at the stage base (codex_home in place of home) before writing
        the test
      rejects: >-
        an agy refactor of the Seatbelt renderer that reorders, drops or adds a rule of the
        Codex profile
    - id: agy-linux-plan-binds-only-the-run-home
      file: loom/src/native_worker/boundary/agy_contract_tests.rs
      scenario: >-
        a #[cfg(target_os = "linux")] test that spawns nothing: a temp layout with a host HOME
        <tmp>/home, an agy root <tmp>/loom/agy holding home/.gemini and
        runs/<id>/.gemini, a worktree and an executable copy of /bin/true as the agy program; a
        BoundarySpec whose launch is a ProviderLaunch with package Executable and home
        HomeKind::Agy { run_dir: <agy root>/runs/<id> }; linux::Plan::real and linux::command
        render the bubblewrap argv (bwrap must be on PATH, which linux::command resolves; the
        test asserts it and never skips); checks the only bind whose destination lies under
        <tmp>/home is <tmp>/home/.gemini with source runs/<id>/.gemini, and that no bind source
        lies under the agy root outside runs/<id>
      rejects: >-
        a Linux agy plan that binds the login home, another run's directory or the whole agy
        root into the boundary, which hands a model-driven process the operator's token
    - id: status-starts-no-agy
      file: loom/tests/agy_cli_contracts.rs
      scenario: >-
        loom agy status run with HOME and LOOM_HOME in a temporary directory and PATH
        starting with a directory holding an executable agy script that creates a marker file
        when run, and $LOOM_HOME/agy/runs/<a valid invocation id>/ seeded with no lease
        and a modification time 700 s in the past (std::fs::File::set_modified on the opened
        directory); checks exit 0, stdout contains the script's path and 'not signed in', the
        marker file does not exist and the seeded run directory is gone
      rejects: >-
        a status that asks agy itself (agy --version or agy login --status) outside loom's
        boundary, where agy reads the operator's own state
    - id: login-refused-in-stage-session
      file: loom/tests/agy_cli_contracts.rs
      scenario: >-
        loom agy login run with LOOM_STAGE_ID=s1, a temporary HOME and LOOM_HOME and the same
        marker-writing agy script first on PATH; checks a non-zero exit, stderr contains
        'loom session', the marker file does not exist and LOOM_HOME holds no agy directory
      rejects: >-
        a login that a stage agent can start, which would put a sign-in prompt in an
        unattended session and write the loom login from inside a stage
    - id: overlong-line-keeps-the-result
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        collect_result_lines over a reader of one 9 MiB line of 'x' ending in a newline, then a
        result line, then 9 MiB of 'y' with no newline; checks parse_print_outcome of the
        returned bytes is Success and the returned buffer is shorter than 1 KiB
      rejects: >-
        a collector that buffers a whole line before checking its length (read_until), so one
        unterminated line from a hung agy allocates without bound, or one that loses the result
        behind an overlong line
    - id: sessions-deny-the-agy-roots
      file: loom/src/agy/contract_tests.rs
      scenario: >-
        crate::sandbox::settings::policy::agy_root_denies(Some(<tmp>/home), Some(<tmp>/redir))
        equals ["~/.loom/agy", "/" + <tmp>/redir/agy]; with Some(<tmp>/home/.loom) as the loom
        user dir it equals ["~/.loom/agy"]; then
        crate::plan_session::sandbox::read_denies(<tmp>/home, <project>, <tmp>/redir/plan/rt,
        <session>) holds <tmp>/home/.loom/agy and <tmp>/redir/agy in denied
      rejects: >-
        a credential checkpoint that hides the agy tree from boundaries but leaves the loom
        login, sibling runs' token copies and leases readable to a stage or planning session of
        the same user, under the default or a redirected LOOM_HOME
    - id: status-live-skips-without-login
      file: loom/tests/agy_cli_contracts.rs
      scenario: >-
        test fn status_live_skips_without_login: loom agy status --live run through
        test_support::loom_command() with HOME and LOOM_HOME in a temporary directory, no login
        home, and PATH starting with a directory holding an executable agy script that creates a
        marker file when run; checks exit 0, stdout's last line starts with "live: skipped: ",
        the line before it starts with "lane: unavailable: ", and the marker file does not exist
      rejects: >-
        a --live branch that dispatch never reaches, or one that starts agy, inside or outside
        the boundary, without a loom login
  - id: agy-worker-lane
    name: Run agy as a native worker lane
    description: |
      Make agy a native worker provider: a stage that lists agy in implementers starts agy
      workers with loom subagents start --provider agy, and loom admits, supervises over ACP,
      steers, cancels, times out with a hand-off report, watches, harvests and shows them under
      the same rules as Codex workers. Read first: the plan's Overview and Decisions and this
      stage's section (doc/plans/, by line range), doc/plans/briefs/agy-support/common.md, and
      doc/loom/knowledge/architecture/codex-concurrency.md (Record Store; Supervisor, Runner and
      Settlement; Admission and Ingress).
      Use parallel subagents and skills to maximize performance.

      PUBLIC SURFACE (the contract session writes against these; Rust paths are crate paths,
      integration tests reach them as loom::...):
      - loom/src/native_worker/model.rs: pub enum Provider { Codex, Agy } (Debug, Clone, Copy,
        Default = Codex, PartialEq, Eq, Hash, Serialize, Deserialize; serde lowercase "codex" /
        "agy"); pub fn as_str(self) -> &'static str; pub fn parse_selector(value: &str) ->
        Option<(Provider, &str)>; pub fn selector(self, unit: &str) -> String; Display = as_str;
        FromStr with Err = String; pub fn is_codex(&self) -> bool. NativeManifest gains
        #[serde(default, skip_serializing_if = "Provider::is_codex")] pub provider: Provider
        (last field; the struct keeps deny_unknown_fields). Predecessor gains the same
        attribute and field. NativeEvent gains Usage { turn_id: String, model: String,
        effort: String, input: u64, cache_read: u64, cache_write: u64, output: u64, thought: u64 }
        (wire kind "usage"). Fixture for a manifest literal:
        loom/src/native_worker/testkit/mod.rs:40-53 (add provider).
      - loom/src/native_worker/acp/mod.rs (new, pub mod acp in native_worker/mod.rs):
        #[derive(Debug, Clone)] pub struct AcpConfig { pub cwd: PathBuf, pub model: String,
        pub effort: String, pub task_text: String, pub client_version: String }; pub struct
        AcpMachine; impl AcpMachine { pub fn new(config: AcpConfig) -> Self; pub fn step(&mut
        self, input: Input) -> Vec<Action>; pub fn is_finished(&self) -> bool } with Input and
        Action from loom/src/native_worker/machine/mod.rs:54-89 and Incoming / RpcError from
        loom/src/native_worker/protocol/frame.rs:60-80. Frames loom sends carry "jsonrpc":
        "2.0". Start sends initialize {protocolVersion: 1, clientCapabilities: {}, clientInfo:
        {name: "loom", version}}; its answer -> session/new {cwd, mcpServers: []}; the answer
        {sessionId} -> Persist ThreadStarted { thread_id: sessionId } and session/set_model
        {sessionId, modelId: "<model>-<effort>"}; its answer -> session/prompt {sessionId,
        prompt: [{type: "text", text: task_text}]}, Persist TurnStarted { turn_id: "p<id>" },
        ArmDeadline. A prompt answer {stopReason, usage: {inputTokens, outputTokens,
        cachedReadTokens, cachedWriteTokens, thoughtTokens}} persists TurnCompleted { turn_id,
        status } (status "superseded" when the prompt is no longer the newest, else
        stopReason) then Usage (model and effort from the unit's manifest, as given to loom subagents start). Report text: the
        agent_message_chunk text after the prompt's last tool_call or tool_call_update, else all
        its text. end_turn on the newest prompt with nothing queued: StoreReport { text,
        complete: true } then Teardown Succeeded. Other stop reasons than end_turn and
        cancelled: Teardown Failed with a reason containing the stop reason. Steer (Control
        with Delivery::Steer) while a prompt runs: Persist Message Dispatching, send a new
        session/prompt; the superseded answer persists Message Delivered with turn_id the steer
        prompt's turn id and never tears down. Cancel: Persist CancelRequested, send the
        session/cancel notification (no id), ArmGrace; the prompt's answer tears down
        Cancelled. Deadline: Persist DeadlineExpired, session/cancel, ArmGrace; only after the
        running prompt answers, a session/prompt with the text of
        loom/src/native_worker/machine/handoff.rs:14-18 (HANDOFF_PROMPT) and ArmHandoff; its
        end_turn answer stores "TIMED OUT: partial work" + blank line + report with complete:
        false and tears down TimedOut. session/request_permission (a server request, string
        id) is answered {"outcome": {"outcome": "selected", "optionId": <the reject_once
        option's id>}} and persisted ServerRequestRefused { method }; any other server request
        gets error -32601. TransportClosed: Teardown Failed "agy acp closed its output".
        Frame shapes to copy into fixtures: session/update params {sessionId, update:
        {sessionUpdate: "agent_message_chunk", content: {type: "text", text}}} and {sessionId,
        update: {sessionUpdate: "tool_call", toolCallId, status}}; options [{optionId: "allow",
        name: "Allow", kind: "allow_once"}, {optionId: "deny", name: "Deny", kind:
        "reject_once"}]. Fixture pattern for driving a reducer:
        loom/src/native_worker/machine/test_support.rs:16-38 and :105-140 (copy the helpers
        into the contract file).
      - loom/src/native_worker/acp prompt slots and text bounds: the machine keeps every prompt
        it sent and has not seen answered, oldest first, at most 4 (a fifth steer is Rejected
        "too many prompts in flight"); a session/update frame belongs to the oldest one and
        sending a prompt resets nothing. An answer to a prompt with a newer one outstanding
        persists TurnCompleted "superseded" and Usage, delivers the next steer message and is
        held; an error answer to a steer prompt rejects its message only when no older answer
        delivered it, and when no prompt remains the held answer is applied as the newest answer
        (no second TurnCompleted or Usage; reason "turn completed (a steer prompt was refused:
        <message>)" when the message was already Delivered). A newest answer that would finish
        the run while an older prompt is unanswered persists itself, stores the finish and waits
        for the older answers or ArmGrace. Each message ends in exactly one of Delivered,
        Rejected, DeliveryUnknown, CancelledBeforeDelivery. Each text buffer holds at most
        MAX_ACP_TEXT_BYTES = 1048576 bytes; a report taken from a truncated buffer ends with
        "[report truncated: loom kept the first 1048576 bytes]", is stored with complete false,
        and the run finishes Succeeded with reason "turn completed (report truncated)".
      - loom/src/native_worker/supervisor/mod.rs: pub fn run_session<T: Transport>(dir: &Path,
        transport: &mut T, clock: &dyn Clock, mode: SandboxMode) -> Result<(Outcome, String)>
        (unchanged signature; an agy manifest runs the ACP machine, mode is ignored for it);
        pub fn settle (supervisor/teardown.rs:122). Fixtures: testkit::agy_invocation()
        (new, loom/src/native_worker/testkit/mod.rs; provider Agy, model gemini-helium,
        effort high), testkit::SteppingClock, the Transport trait of protocol/frame.rs and the
        peer pattern of loom/src/native_worker/testkit/peer.rs:43-134 (write an ACP peer
        inside the contract file; it must queue a prompt's updates before its answer and echo
        the request id). Chain pattern: loom/src/commands/subagents/native_cli_e2e_tests.rs:21-60.
      - loom/src/native_worker/admission.rs: StartRequest gains pub provider: Provider and its
        after holds selectors ("codex:a", "agy:b"); admit_start(work_dir, stage, owner,
        &request) -> Result<AdmissionOutcome, String> (admission.rs:81) refuses an unlicensed
        provider with "stage '<id>' does not license the <provider> lane", an agy model not
        in crate::agy::AGY_MODELS or an effort not in crate::agy::agy_efforts(model) with an
        error naming the value, and a unit id whose existing record has the other provider
        with "unit '<unit>' already belongs to provider <provider> in stage '<stage>'; a unit
        id belongs to one provider", and an --after selector whose provider differs from the
        predecessor record's provider with an error naming the right selector (agy:<unit> or
        codex:<unit>). Fixture: loom/src/native_worker/ingress_contract_tests.rs:41-87.
      - loom/src/native_worker/admission.rs, admission_control.rs and relay/payload.rs, the
        provider on message and cancel: MessageRequest and CancelRequestIn gain pub provider:
        Provider; WorkerControlPayload::Message and ::Cancel gain a required provider: Provider
        (a payload without it fails to decode). accept_message and accept_cancel compare it with
        the running unit's manifest.provider after the unit is found running and before any file
        is written, and refuse a mismatch with crate::native_worker::model::provider_mismatch(
        selector_provider, actual, unit) = "<selector>:<unit> does not match the unit's
        provider; use --worker <actual>:<unit>"; the operator cancel (invocation_id None) passes
        through the same check. Fixture for a non-default pair:
        testkit::agy_invocation_with(model, effort) (agy_invocation() with another pair).
      - loom/src/native_worker/index.rs: threads_in(records: &StageRecords) -> Vec<NativeThread>
        (index.rs:256) and stage_threads(work_dir, stage_id) -> Vec<NativeThread> (index.rs:251,
        which calls threads_in) return Codex units only (agy-accounting relies on threads_in);
        crate::native_worker::index::NativeJob (re-exported from the private mod jobs,
        index_jobs.rs) gains pub provider: Provider. Fixture for records with ThreadStarted
        events: store::create_invocation and EventLog::append as in
        loom/src/native_worker/index_tests.rs:10-60.
      - loom/src/commands/subagents/native_view.rs: status_in(args: StatusArgs, env_stage:
        Option<&str>, work_dir: &Path, out: &mut dyn Write, err: &mut dyn Write) ->
        Result<i32> (:86, pub(super), signature unchanged) returns 3 and writes "does not
        match the unit's provider" with the right selector to err when the selector's
        provider differs from the record's; StatusArgs at native_args.rs:63-71. Fixture:
        native_cli_e2e_tests.rs:12-19 (the private testkit include) with agy_invocation().
      - loom/src/hooks/guard/relay/control_subagents/grammar.rs: pin(raw: &str, binary: &str)
        -> Result<String, String> (:42, pub(super)) accepts --provider agy, agy:<unit>
        selectors for --worker and --after, and mixed --after providers; refuses any other
        provider or prefix. Fixture: control_subagents/tests.rs:10-14.
      - loom/src/native_worker/machine/mod.rs: pub use handoff::{HANDOFF_PROMPT,
        HANDOFF_REPORT_HEADER}; beside the existing pub use handoff::HANDOFF_TURN_SECS (the
        module handoff is private, and loom/tests/agy_acp_contracts.rs names the prompt as
        loom::native_worker::machine::HANDOFF_PROMPT).
      - loom/src/native_worker/supervisor/mod.rs: pub(crate) fn finish_run_home(home:
        Option<RunHome>, quiescence: Quiescence) -> anyhow::Result<bool> (Quiescence is
        crate::native_worker::boundary::Quiescence): Released removes the run home and returns
        true; Unverified keeps it for sweep_run_homes and returns false; None returns false.
        The settle path of supervise_boundary calls it with the quiescence teardown measured,
        beside keep_scratch_unless_released. The agy proxy starts in supervisor/mod.rs with
        crate::agy::AGY_SANDBOX_DOMAINS, beside the Codex call that passes
        CODEX_SANDBOX_DOMAINS; the agy lane check (crate::agy::agy_lane() must be Native, else
        the record settles unspawned with the lane's reason) lives in supervisor/preflight.rs.
      Contract files hold only contract tests; write every helper they need inside the file.
      The contract session's freeze scaffold adds the out-of-line mod declarations of the four
      Rust contract files (supervisor/agy_contract_tests.rs, provider_contract_tests.rs,
      commands/subagents/native_provider_contract_tests.rs and
      control_subagents/provider_contract_tests.rs). W1, W2, W4 and W5 keep those lines and add
      one only if it is absent (a second declaration is E0428); W2's move of Session into
      supervisor/session.rs keeps mod agy_contract_tests; in supervisor/mod.rs. If the lib test
      target does not compile after W0 because a frozen contract names a symbol W1 to W5
      create, W0 reports the compiler error and stops; it writes no stub.

      TESTKIT: every new pub(crate) item in native_worker/testkit/mod.rs and testkit/peer.rs
      carries #[allow(dead_code)], because several test modules compile the testkit as a
      private #[path] copy and clippy -D warnings is the first criterion; a new test module
      that includes the testkit declares it with #[allow(clippy::duplicate_mod, dead_code)].

      WORKERS: the table in the plan's stage section is authoritative. Territories are
      disjoint within the wave. Workers never spawn subagents. W0 (loom-software-developer,
      haiku, effort high) runs ALONE first; when it returns, spawn W1 and W2
      (loom-senior-software-engineer, opus, effort medium), W3 and W4 (loom-software-engineer,
      sonnet, effort medium) and W5 (loom-software-developer, haiku, effort high) in ONE
      message, each with the fixed prompt plus "Your brief: <path>. Read it in full before
      anything else." Briefs are in doc/plans/briefs/agy-support/agy-worker-lane/:
      w0-seams.md, w1-acp-machine.md, w2-supervisor.md, w3-records-admission.md,
      w4-cli-wait-views.md, w5-guards-lane-probe.md. Name the frozen contract files read-only
      in every prompt. This stage starts no native worker. A worker that fails clear acceptance
      moves up one tier with its evidence. Route review fixes to one loom-software-engineer,
      or one loom-software-developer when every finding is mechanical. W5 runs cd web && bun
      run build and leaves the rebuilt web/dist in the tree; the main agent runs it again before
      the final review round when anything under web/ changed after W5 built it. The gate's
      build criterion writes nothing into web/dist: it builds into a temp directory and diffs
      it against the committed bundle.

      INVARIANTS: a Codex manifest runs the Codex machine with byte-identical frames and
      texts, and a Codex record stays byte-identical on disk (manifest.json, the journal and a
      Queued event's predecessors carry a provider key only for agy units); a manifest without
      provider reads as Codex; a unit id never has records of two
      providers in one stage; a superseded prompt answer never ends a run; the hand-off prompt
      is sent only after the cancelled prompt answered; no permission request is ever
      answered with an allow option; the agy run home is removed only after the boundary is
      proven released, and never copied back; capacity, queue, deadline and brief limits count
      both providers together.

      INTEGRITY: expected TI-edit events, each because the test pins a field or a text this
      stage changes and still asserts the rest in full: the one-field provider additions to
      the NativeManifest, Predecessor, StartRequest, MessageRequest, CancelRequestIn and
      WorkerControlPayload::Start, ::Message and ::Cancel literals in
      loom/src/native_worker/{runner_recover_contract_tests.rs, handoff_contract_tests.rs,
      ingress_contract_tests.rs, store_contract_tests.rs, core_contract_tests.rs,
      chain_contract_tests.rs}, loom/src/commands/stage/native_gate_contract_tests.rs,
      loom/src/commands/subagents/wait/native_contract_tests.rs and
      loom/tests/queued_native_wait_contracts.rs (field only, no assertion changes); W0's
      change of the after helper of loom/src/native_worker/chain_contract_tests.rs to after:
      vec![format!("codex:{after}")] (the start request's after now holds selectors; no
      assertion changes); W0's "provider": "codex" key in the raw JSON of decodes_worker_start,
      decodes_worker_message and decodes_worker_cancel in
      loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs, and in the cancel JSON of
      loom/src/orchestrator/core/inbox_drain/test_support.rs and tests_matrix.rs; the
      "native Codex workers" to "native workers" text (the source texts in loom/src/relay/matrix.rs,
      loom/src/relay/kind.rs and loom/src/verify/completion/knowledge_scope.rs change with no
      test edit) in loom/src/native_worker/{index_tests.rs,
      index_tests_damage.rs, admission_tests.rs, gate_tests.rs}, loom/src/orchestrator/skip.rs,
      loom/src/orchestrator/core/inbox_drain/commit.rs, loom/src/commands/stage/{commit.rs,
      skip_retry.rs, state/loop_recovery/mod.rs, complete_pipeline.rs},
      loom/src/host_verify/submit_native_hold_tests.rs and
      loom/src/commands/verify_timing_tests.rs; the guard labels in
      loom/src/hooks/guard/relay/control_subagents/tests.rs (:213, :266, :346, :497); the
      --worker refusal text in the commands/subagents tests; the busy-op lists in
      loom/src/orchestrator/busy_tests.rs. Paste this paragraph into every reviewer prompt.

      SIZE: about 95 minutes with the contract session, over the 90-minute target.

      GATE: run loom check agy-worker-lane once beside the final review round; fix failures
      and re-check with --criterion <n>. The shell hook criteria build the binary first.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation
      stage); NEVER Claude Code auto-memory.
    summary: >-
      Stages that list agy can start, steer, cancel, watch and harvest agy workers with loom
      subagents, inside the same boundary and under the same limits as Codex workers. Each
      answered agy prompt records its token usage in the worker's journal.
    dependencies:
    - agy-boundary
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib native_worker
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::subagents
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::discipline::progress
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib models::stage
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan::schema::validation
      timeout_secs: 1200
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib relay::'
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib verify::completion
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::busy
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::skip
      timeout_secs: 1200
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::run::'
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::stage_executor
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::schema_parity
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::stage
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::native_hold_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib status::data::codex_jobs
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test agy_acp_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test queued_native_wait_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test subagent_owned_wait
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test token_flow_contracts
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --test integration --
        binary_spawn_guard stand_in_signal_guard
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --test integration --
        subagents_dispatch_e2e
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
      timeout_secs: 1200
    - command: >-
        cargo build --manifest-path loom/Cargo.toml &&
        LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/loom-control-subagents.sh
      timeout_secs: 1800
    - command: >-
        cargo build --manifest-path loom/Cargo.toml &&
        LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/loom-relay-kinds.sh
      timeout_secs: 1800
    - command: >-
        cargo build --manifest-path loom/Cargo.toml &&
        LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/poll-guard-subagent-waits.sh
      timeout_secs: 1800
    - command: >-
        cd web && bun run typecheck && bun run lint && bun run format:check &&
        bun run test src/lib/daemon-line-busy.test.ts src/plan/ui/busy-text.test.tsx
      timeout_secs: 900
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/agy-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
        node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist
      timeout_secs: 900
    setup: []
    files:
    - loom/src/native_worker/*.rs
    - loom/src/native_worker/acp/**
    - loom/src/native_worker/machine/**
    - loom/src/native_worker/protocol/**
    - loom/src/native_worker/supervisor/**
    - loom/src/native_worker/testkit/**
    - loom/src/commands/subagents/**
    - loom/src/relay/payload.rs
    - loom/src/relay/payload_tests.rs
    - loom/src/relay/matrix.rs
    - loom/src/relay/kind.rs
    - loom/src/verify/completion/knowledge_scope.rs
    - loom/src/orchestrator/core/inbox_drain/worker_control.rs
    - loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs
    - loom/src/orchestrator/core/inbox_drain/test_support.rs
    - loom/src/orchestrator/core/inbox_drain/tests_matrix.rs
    - loom/src/orchestrator/core/inbox_drain/commit.rs
    - loom/src/orchestrator/core/orchestrator.rs
    - loom/src/orchestrator/core/stage_executor.rs
    - loom/src/orchestrator/busy.rs
    - loom/src/orchestrator/busy_tests.rs
    - loom/src/orchestrator/scheduling_report.rs
    - loom/src/orchestrator/scheduling_report_tests.rs
    - loom/src/orchestrator/scheduling_report_agy.rs
    - loom/src/orchestrator/skip.rs
    - loom/src/hooks/guard/relay/control_subagents/**
    - loom/src/hooks/guard/discipline/progress/**
    - loom/src/models/stage/implementers.rs
    - loom/src/plan/schema/**
    - loom/src/commands/run/checks.rs
    - loom/src/commands/run/mod.rs
    - loom/src/context/refresh/semantic.rs
    - loom/src/commands/status/web/schema_parity.rs
    - loom/src/commands/stage/commit.rs
    - loom/src/commands/stage/skip_retry.rs
    - loom/src/commands/stage/state/loop_recovery/mod.rs
    - loom/src/commands/stage/complete_pipeline.rs
    - loom/src/commands/stage/human_review_tests.rs
    - loom/src/commands/stage/native_gate_contract_tests.rs
    - loom/src/commands/verify_timing_tests.rs
    - loom/src/host_verify/submit_native_hold_tests.rs
    - loom/src/status/data/codex_jobs_tests.rs
    - loom/tests/agy_acp_contracts.rs
    - loom/tests/queued_native_wait_contracts.rs
    - loom/tests/test_support/native_thread.rs
    - loom/tests/subagent_owned_wait/native_progress.rs
    - loom/tests/integration/mod.rs
    - loom/tests/integration/subagents_dispatch_e2e.rs
    - loom-hooks/_progress-classification.sh
    - loom-hooks/tests/loom-control-subagents.sh
    - loom-hooks/tests/loom-relay-kinds.sh
    - loom-hooks/tests/poll-guard-subagent-waits.sh
    - web/src/api/busy-schema.ts
    - web/dist/**
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/native_worker/acp/mod.rs
    - loom/src/native_worker/supervisor/driver.rs
    - loom/src/orchestrator/scheduling_report_agy.rs
    - loom/src/native_worker/acp/prompts.rs
    - loom/src/native_worker/acp/wire.rs
    - loom/src/native_worker/acp/report.rs
    - loom/src/native_worker/supervisor/session.rs
    - loom/src/native_worker/admission_control.rs
    - loom/tests/integration/subagents_dispatch_e2e.rs
    reachable:
    - symbol: AcpMachine
      from: run_from_dir
      description: the supervisor drives an agy manifest with the ACP machine
    - symbol: agy_task_text
      from: run_from_dir
      description: an agy worker's first prompt carries the developer instructions and the brief
    - symbol: includes_agy
      from: admit_start
      description: admission checks the agy lane of the stage
    - symbol: agy_lane_note
      from: start_ready_stages
      description: the scheduler publishes the agy lane verdict beside the Codex one
    - symbol: finish_run_home
      from: run_from_dir
      description: a supervised agy run decides the removal of its run home after settlement
    - symbol: provider_mismatch
      from: apply_worker_control
      description: a relayed message or cancel is refused when its selector names the other provider
    wiring:
    - source: loom/src/commands/subagents/native_args.rs
      pattern: '"agy"'
      description: loom subagents start accepts --provider agy
      literal: true
    - source: loom-hooks/_progress-classification.sh
      pattern: 'codex:?* | agy:?*)'
      description: the shell progress classifier counts agy worker watches
      literal: true
    - source: web/src/api/busy-schema.ts
      pattern: '"agy-lane-probe"'
      description: the dashboard parses the agy lane probe busy op
      literal: true
    - source: loom/src/commands/run/mod.rs
      pattern: advisory_native_lane_preflight(
      description: loom run prints the native lane advisory, which covers the agy lane
      literal: true
    - source: loom/src/orchestrator/scheduling_report_agy.rs
      pattern: 'Agy lane unavailable:'
      description: the scheduling report raises the agy lane alert
      literal: true
    - source: loom/src/native_worker/supervisor/mod.rs
      pattern: crate::agy::AGY_SANDBOX_DOMAINS
      description: an agy worker's proxy starts with the agy allowlist
      literal: true
    - source: loom/src/native_worker/supervisor/preflight.rs
      pattern: agy_lane()
      description: the supervisor preflight refuses an agy record when the agy lane is not native
      literal: true
    - source: loom/src/native_worker/supervisor/mod.rs
      pattern: finish_run_home(
      description: the supervisor's settle path removes the run home only through finish_run_home
      literal: true
    - source: loom/src/native_worker/model.rs
      pattern: 'skip_serializing_if = "Provider::is_codex"'
      description: a Codex record is written without the provider key
      literal: true
    - source: loom/src/native_worker/admission_control.rs
      pattern: provider_mismatch(
      description: message and cancel admission refuse a selector that names the other provider
      literal: true
    - source: loom/src/native_worker/acp/report.rs
      pattern: MAX_ACP_TEXT_BYTES
      description: the ACP report buffers are bounded
      literal: true
    before_stage:
    - command: rg -qF 'agy-lane-probe' web/src/api/busy-schema.ts
      exit_code: 1
      description: the dashboard does not know the agy lane probe yet
    after_stage:
    - command: rg -qF 'agy-lane-probe' web/src/api/busy-schema.ts
      exit_code: 0
      description: the dashboard parses the agy lane probe
    - command: rg -qF 'agy acp closed its output' loom/src/native_worker/acp
      exit_code: 0
      description: the ACP machine names agy when its transport closes
    - command: rg -qF 'Provider::is_codex' loom/src/native_worker/model.rs
      exit_code: 0
      description: Codex records are written without the provider key
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    contracts:
    - id: acp-start-sends-family-effort-model-id
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        an AcpMachine with model gemini-helium, effort low, cwd /worktree and
        task_text 'Write the file.'; Start, then Ok answers to initialize, to
        session/new with {sessionId: s-1} and to session/set_model with {}, each
        answer carrying the id of the request it answers; checks the set_model
        frame's params.modelId is gemini-helium-low, the actions include Persist
        ThreadStarted { thread_id: s-1 } before the set_model send, and the
        session/prompt frame is sent only after the set_model answer with
        prompt[0].text equal to the task text; then Input::TransportClosed yields
        Action::Teardown { outcome: Outcome::Failed, reason: 'agy acp closed its
        output' } and is_finished() is true
      rejects: >-
        a machine that sends the bare family as the model id, sends session/prompt
        before set_model is answered so the prompt runs on agy's default model, or
        reports a closed agy transport with the Codex app-server text
    - id: acp-report-is-text-after-last-tool
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, notifications agent_message_chunk 'Planning the parser.',
        tool_call call_1, agent_message_chunk 'All done.', then an Ok answer to the
        prompt {stopReason: end_turn, usage: {inputTokens: 15122, outputTokens: 188,
        cachedReadTokens: 17133, cachedWriteTokens: 0, thoughtTokens: 81,
        totalTokens: 32443}}; checks StoreReport { text: 'All done.', complete: true
        } and a Teardown with Outcome::Succeeded
      rejects: >-
        a report that concatenates every chunk of the turn, so the planning text
        before the tool call reaches the stored report
    - id: acp-usage-maps-each-field
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        the same answer as acp-report-is-text-after-last-tool; checks the persisted
        NativeEvent::Usage has turn_id equal to the persisted TurnStarted turn id,
        model gemini-helium, effort low, input 15122, cache_read 17133, cache_write
        0, output 188, thought 81, and comes after the TurnCompleted { status:
        end_turn } of that turn
      rejects: >-
        a mapping that books cachedReadTokens as input or totalTokens as output, or
        that writes no usage event for an answered prompt
    - id: acp-preempted-prompt-does-not-finish
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, a Control steer message m1 with text 'Also add tests.'; then
        an Ok end_turn answer (with usage) to the FIRST prompt's id; checks the
        steer sent a second session/prompt, the first answer persists TurnCompleted
        with status superseded, no Teardown and no StoreReport come from it and
        is_finished() is false; then an end_turn answer to the second prompt yields
        Teardown Succeeded
      rejects: >-
        a machine that treats any end_turn answer as the end of the run, so a
        steered worker settles while its steered prompt is still running
    - id: acp-steer-delivered-on-superseded-answer
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        the steer sequence of acp-preempted-prompt-does-not-finish; checks the steer
        persists Message { message_id: m1, state: Dispatching } and the first
        prompt's answer persists Message { message_id: m1, state: Delivered,
        turn_id: Some(<second prompt's turn id>) }
      rejects: >-
        a machine that marks the steer Delivered when it sends the new prompt,
        before agy has answered the pre-empted one, or never marks it at all
    - id: acp-cancel-waits-for-the-prompt-answer
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, Input::Cancel { reason: 'operator stop' }; checks the actions
        are Persist CancelRequested, a session/cancel frame without an id and
        ArmGrace, with no Teardown; then an Ok answer {stopReason: cancelled} to the
        prompt yields Teardown Cancelled with reason 'operator stop'
      rejects: >-
        a cancel that tears the worker down at once without telling agy, or that
        reads the cancelled answer as Failed
    - id: acp-handoff-only-after-cancelled-answer
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup and one agent_message_chunk, Input::Deadline; checks Persist
        DeadlineExpired, a session/cancel frame and ArmGrace, and no session/prompt
        among them; then the prompt's answer {stopReason: cancelled} yields a
        session/prompt whose text equals HANDOFF_PROMPT plus ArmHandoff; then
        agent_message_chunk 'Finished: a. Remaining: b.' and an end_turn answer to
        the hand-off prompt's id yield StoreReport { text: 'TIMED OUT: partial work'
        + two newlines + 'Finished: a. Remaining: b.', complete: false } and
        Teardown TimedOut
      rejects: >-
        a deadline that sends the hand-off prompt at once, which agy treats as a
        pre-emption so the cancelled prompt's end_turn answer is read as the
        hand-off's report
    - id: acp-permission-request-is-rejected
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        a ServerRequest with id String '1', method session/request_permission and
        options [{optionId: allow, kind: allow_once}, {optionId: deny, kind:
        reject_once}]; checks the reply frame has id '1' and result {outcome:
        {outcome: selected, optionId: deny}} and a Persist ServerRequestRefused {
        method: session/request_permission } follows
      rejects: >-
        a reply that selects the first option, which is allow_once, so a confined
        agy gets permission for whatever it asked
    - id: supervisor-runs-agy-manifest-over-acp
      file: loom/src/native_worker/supervisor/agy_contract_tests.rs
      scenario: >-
        testkit::agy_invocation(), an ACP peer written in the contract file that
        answers initialize, session/new {sessionId: sess-1}, session/set_model {}
        and one session/prompt with an agent_message_chunk 'Parser done.' followed
        by the answer {stopReason: end_turn, usage: {...}} carrying the request id;
        run_session with a SteppingClock, then settle with Quiescence::Released;
        checks the outcome is Succeeded, the peer received no thread/start frame,
        read_events holds ThreadStarted { thread_id: sess-1 }, one Usage and
        ReportStored, that ThreadStarted, TurnStarted, TurnCompleted, Usage,
        ReportStored and Terminal appear in that order, and the report file text is
        'Parser done.'
      rejects: >-
        a supervisor that drives every manifest with the Codex machine, or a journal
        that refuses the usage event so the agy run settles Unknown
    - id: run-home-kept-unless-released
      file: loom/src/native_worker/supervisor/agy_contract_tests.rs
      scenario: >-
        two RunHomes created with RunHome::create from a temporary agy root whose
        login home holds a token file; finish_run_home(Some(first),
        Quiescence::Released), finish_run_home(Some(second),
        Quiescence::Unverified('members remain')) and finish_run_home(None,
        Quiescence::Released); checks Ok(true) with the first run directory gone,
        Ok(false) with the second run directory and its token copy still on disk, and
        Ok(false)
      rejects: >-
        a supervisor that removes the run home on every settle, so a token copy
        disappears under agy processes the boundary has not proven gone, or one that
        never removes it after a proven release
    - id: manifest-without-provider-reads-codex
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        serde_json::from_str::<NativeManifest> of a manifest JSON written before
        this stage (every current field, no provider key) and of the same JSON with
        provider agy; checks the first is Provider::Codex, the second Provider::Agy,
        and serializing the second contains "provider":"agy"
      rejects: >-
        a provider field without a serde default, so every existing record reads as
        Corrupt and its stage gate stays blocked
    - id: admission-requires-the-agy-lane
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        the fixture of ingress_contract_tests.rs:41-87 with implementers [codex,
        claude]; admit_start with a StartRequest of provider Agy, model
        gemini-helium, effort high and a valid brief; checks Err containing does not
        license the agy lane and no invocation directory under the stage; then the
        same fixture with implementers [agy] and StartRequests of provider Agy with
        model gpt-6.1-terra, then model gemini-4-carbon with effort xhigh; checks both
        are Err naming the refused value and no invocation directory exists
      rejects: >-
        an admission that keeps checking includes_codex for every provider, so an
        agy start runs on a stage that never licensed agy, one that validates every
        provider against the Codex model table, or one that accepts any listed agy
        family with any effort
    - id: unit-id-keeps-its-provider
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        implementers [codex, agy]; admit a Codex start for unit u1 (Admitted), then
        an agy start for unit u1 with another brief; checks Err containing already
        belongs to provider codex and exactly one invocation directory for the stage;
        then an agy start for unit u2 with after [agy:u1]; checks Err containing
        codex:u1 and no invocation directory for u2
      rejects: >-
        an idempotency key without the provider, so the second start is either
        refused as 'already running with a different request' only while u1 runs, or
        admitted beside it after u1 ends, or an --after selector bound by unit id
        alone, so agy:u1 chains on a Codex unit
    - id: stage-threads-skip-agy-units
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        two records in one stage created with store::create_invocation, a Codex unit
        with ThreadStarted { thread_id: thr-c } and an agy unit with ThreadStarted {
        thread_id: sess-a }; checks index::stage_threads returns one thread, thr-c,
        and crate::native_worker::index::jobs_in over load_stage returns both jobs
        (crate::native_worker::index::NativeJob) with providers
        Codex and Agy
      rejects: >-
        a thread feed that hands the ACP session id to the Codex rollout search,
        which then walks the sessions tree for a file that will never exist
    - id: status-refuses-a-codex-selector-on-an-agy-unit
      file: loom/src/commands/subagents/native_provider_contract_tests.rs
      scenario: >-
        testkit::agy_invocation() record; native_view::status_in with StatusArgs {
        worker: codex:r1, stage: Some(native-runtime), json: false }; checks the
        code is 3 and err contains agy:r1; then the same call with worker agy:r1
        returns 0 and out contains worker: agy:r1
      rejects: >-
        a selector parser that strips any known prefix and binds by unit id alone,
        so codex:r1 silently shows and controls an agy worker
    - id: guard-pins-agy-start-and-selectors
      file: loom/src/hooks/guard/relay/control_subagents/provider_contract_tests.rs
      scenario: >-
        grammar::pin with binary /opt/loom/bin/loom on: 'loom subagents start
        --provider agy --unit-id p1 --brief /w/b.md --model gemini-helium --effort
        high --after codex:a --after agy:b', 'loom subagents message --worker agy:p1
        --invocation inv-0123456789abcdef0123456789abcdef --delivery steer
        --message-id m-1 --text hi' and the same start with --provider gemini;
        checks the first two return Ok starting with /opt/loom/bin/loom and the
        third returns Err containing --provider
      rejects: >-
        a guard that still accepts only --provider codex and codex: selectors, so
        the main agent cannot start or steer an agy worker through the relay
    - id: message-and-cancel-refuse-the-wrong-provider
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        implementers [codex, agy]; an Admitted agy record (testkit::agy_invocation()) and an
        Admitted Codex record for another unit; accept_message with a MessageRequest whose
        provider is Codex against the agy unit and whose provider is Agy against the Codex
        unit, and accept_cancel in the same two directions, each with the invocation id and
        once with invocation_id None; checks every call is Err containing 'does not match the
        unit's provider' and the right selector (use --worker agy:<unit> or codex:<unit>),
        and that no control/msg-*.json and no control/cancel.json exists in either invocation
        directory; then the matching provider returns Ok and writes the file; a Message and a
        Cancel payload JSON without provider fail to decode as WorkerControlPayload
      rejects: >-
        an admission that checks the unit and the invocation only, so a Codex-prefixed message
        or cancel reaches an agy worker or the reverse, or a payload that can drop the
        provider on the way to admission
    - id: codex-record-bytes-have-no-provider-key
      file: loom/src/native_worker/provider_contract_tests.rs
      scenario: >-
        a Codex NativeManifest serialized with serde_json, and a Queued event naming one Codex
        predecessor; checks neither text contains 'provider' and the Queued line is exactly
        {"kind":"queued","after":[{"unit_id":"a","invocation_id":"inv-" + 32 zeros}]}; then
        store::create_invocation for a Codex record and for an agy record; checks manifest.json
        and events.jsonl of the Codex record contain no provider key and those of the agy record
        contain "provider" with value agy
      rejects: >-
        a serde default without skip_serializing_if, which writes provider codex into every
        Codex record and breaks the stage's byte-identity guarantee for Codex records
    - id: acp-refused-steer-keeps-the-older-prompts-text
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, agent_message_chunk 'Part one.', a Control steer m1, agent_message_chunk
        'Part two.', an Err answer 'busy' to the steer prompt's id, then an end_turn answer to
        the first prompt's id; checks m1's only terminal Message state is Rejected with detail
        busy, StoreReport { text: 'Part one.Part two.', complete: true } and Teardown Succeeded
      rejects: >-
        a machine that clears its text buffers when it sends the steer prompt, so a refused
        steer loses the report text collected before and after it
    - id: acp-late-refusal-keeps-the-held-answer
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, agent_message_chunk 'Plan done.', a Control steer m1, an Ok end_turn
        answer with usage to the first prompt's id, then an Err answer to the steer prompt's
        id; checks m1 is Delivered exactly once and never Rejected, exactly one Usage event for
        the first prompt, StoreReport { text: 'Plan done.', complete: true } and Teardown
        Succeeded
      rejects: >-
        a machine that drops a superseded answer, so a refused steer leaves no prompt running
        and the run waits for the deadline, or one that marks the message Rejected after it was
        Delivered
    - id: acp-report-text-is-bounded
      file: loom/tests/agy_acp_contracts.rs
      scenario: >-
        after startup, twelve agent_message_chunk updates of 512 KiB each (6 MiB, every frame
        under the frame limit), then an end_turn answer; checks the StoreReport text is at most
        1048576 bytes plus a truncation marker line, complete is false, the text is far under
        4194304 bytes, and Teardown is Succeeded with a reason containing 'report truncated'
      rejects: >-
        accumulators that grow with the sum of the chunks, whose report the record store
        refuses at 4194304 bytes and aborts the supervisor loop
  - id: agy-lane-guidance
    name: Teach the stage signal, doctrine, plan-writer and README the agy lane
    description: |
      Give the agy lane its stage-signal section and name it on every guidance surface that names
      the native Codex lane. Read the plan's Overview, Decisions, the agy-worker-lane section and
      this stage's section (doc/plans/, by line range), then
      doc/plans/briefs/agy-support/common.md, before starting.
      Use parallel subagents and skills to maximize performance.

      PUBLIC SURFACE (the contract session writes against these; all crate-internal):
      - From agy-boundary and agy-worker-lane (merged): crate::agy::{AgyLane, agy_lane, AGY_MODEL_HELIUM,
        AGY_MODEL_NEON, AGY_MODEL_CARBON, AGY_MODELS}; enum AgyLane { Unavailable(String),
        Native } with Debug, Clone, PartialEq, Eq and Default (= Unavailable(String::new()));
        crate::models::stage::Implementer::Agy; Implementers::new(Vec<Implementer>) and
        Implementers::includes_agy(&self) -> bool.
      - loom/src/orchestrator/signals/types.rs: EmbeddedContext gains
        pub agy_lane: crate::agy::AgyLane (beside pub codex_lane: CodexLane; the struct keeps
        #[derive(Debug, Clone, Default)]).
      - loom/src/orchestrator/signals/format/mod.rs: #[cfg(test)] pub fn
        format_signal_content(session: &Session, stage: &Stage, worktree: &Worktree,
        dependencies_status: &[DependencyStatus], handoff_file: Option<&str>, git_history:
        Option<&GitHistory>, embedded_context: &EmbeddedContext) -> String (unchanged). The
        semi-stable block renders "## Codex Implementers" when implementers.includes_codex()
        and then "## Agy Implementers" when implementers.includes_agy(), whatever the lane
        verdicts. Agy section forms: Unavailable(reason) routes helium- and neon-tier work to
        sonnet (loom-software-engineer) and boilerplate and simple unit tests to haiku
        (loom-software-developer), adds "Reason: <reason>" when the reason is not empty, and
        names no start command; Native with codex listed and codex_lane Native is a short
        form holding "follow every rule of the Codex Implementers section", the start command
        and the agy:<unit-id> selector, and no WAIT bullet; Native otherwise is the full native
        doctrine with the agy names (one "WAIT with ONE background" bullet). Every command
        string sits on one line: "loom subagents start --provider agy", "--worker agy:<unit-id>",
        "--model gemini-helium", "--model gemini-4-neon --effort medium". A mixed list's intro
        holds "PER SUBAGENT" and "no lane is first or default".
        Fixture pattern: signal_with_implementers in
        loom/src/orchestrator/signals/tests_cache.rs:286-303 (a stage from create_test_stage()
        with implementers set, an EmbeddedContext { implementers, codex_lane, agy_lane,
        ..Default::default() }, then format_signal_content with create_test_session() and
        create_test_worktree()); those helpers are pub fns in
        loom/src/orchestrator/signals/tests.rs:27,34,49, reached as super::tests::* from a
        module directly under signals, and format_signal_content as
        super::format::format_signal_content.
      - Doctrine text: super::test_prose::{CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL,
        PLAN_WRITER_SKILL} (loom/src/orchestrator/signals/test_prose.rs:9-13); other files by
        include_str! relative to the contract file, as in
        loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs:9-15
        (../../../../README.md, ../../../../agents/loom-lead-engineer.md,
        ../../../../skills/loom-plan-writer/references/agy-implementers.md).
      Contract files hold only contract tests; write any helper they need inside the file. The
      contract session's freeze scaffold adds #[cfg(test)] mod agy_lane_contract_tests; and
      #[cfg(test)] mod agy_doctrine_contract_tests; to loom/src/orchestrator/signals/mod.rs; no
      worker removes or repeats them.

      PLAN-WRITER REFERENCES (w3): four sentences gain agy, each edited in place:
      skills/loom-plan-writer/references/parallelization.md "the main agent starts Codex
      workers outside the Workflow with `loom subagents start --provider codex`" becomes "the
      main agent starts Codex or agy workers outside the Workflow with `loom subagents start
      --provider codex|agy`"; its "assign Codex rows to the main agent. The worker table names
      their implementer as `codex`" becomes "assign Codex and agy rows to the main agent. The
      worker table names their implementer as `codex` or `agy`";
      skills/loom-plan-writer/references/stage-sizing.md "for background spawns and Codex units
      run ONE background" becomes "for background spawns and Codex or agy units run ONE
      background"; its "A failing test or finding in code codex wrote starts at sonnet and
      never returns to codex." becomes "A failing test or finding in code codex or agy wrote
      starts at sonnet and never returns to that lane." Every table and the "Spawn ONE" line
      that loom/tests/routing_guidance_contracts.rs pins stay as they are.

      CEILINGS (w2): CLAUDE.md.template measures 21,044 bytes and the orchestration skill
      26,144 at the stage base; the ceilings 21,300 and 26,550 are those bases plus the agy
      text (+225 and +371 bytes) rounded up to 50. W2 measures both files at the stage base
      first; when a base differs, it recomputes each ceiling the same way, sets that value, and
      records the new figures with loom memory decision so the operator updates Decision 10.
      CONTRIBUTING.md's sentence "is capped at 21,062 bytes by `tests_size.rs`" becomes "is
      capped by `tests_size.rs`", with no number.

      WORKERS: the table in the plan's agy-lane-guidance section is authoritative. Territories
      are DISJOINT. Workers NEVER spawn subagents. Spawn all three BY AGENT TYPE in ONE message,
      each with the fixed prompt plus "Your brief: <path>. Read it in full before anything
      else.": w1 and w2 as loom-software-engineer (sonnet), w3 as loom-software-developer
      (haiku, effort high). Briefs are in doc/plans/briefs/agy-support/agy-lane-guidance/:
      w1-signal-renderer.md, w2-doctrine-ceilings.md, w3-planwriter-readme.md. Name the frozen
      contract files read-only in every prompt. This stage starts no native unit and needs no
      opus worker; a worker that fails clear acceptance moves up one tier with its evidence.
      Route a review round's fixes to one loom-software-engineer, or one
      loom-software-developer when every finding is mechanical. Never edit loom-hooks/,
      loom/src/agy*, loom/src/models/stage/implementers.rs, the files of
      agy-reviewer-backends, or orchestrator/signals/format/budget*.rs,
      budget_contract_tests.rs and tests_model_budget.rs.

      INVARIANTS: the Codex Implementers section is byte-identical to the pre-stage text for
      every lane list and both lane states (W1 pins four renderings in
      format/codex_golden_tests.rs before refactoring); a signal names one watch per wave;
      no surface calls a lane first, preferred or default; a section appears only for a lane
      the stage lists.

      INTEGRITY: expected TI-edit events, each because the test pins text this stage changes
      on purpose and still asserts it in full: loom/src/orchestrator/signals/tests_size.rs and
      delegation_doctrine_contract_tests.rs (template ceiling 21_062 -> 21_300, skill ceiling
      26_373 -> 26_550; the agy text measured 21,269 and 26,515 bytes), tests_doctrine_blocks.rs
      (BLOCK_B mirrors the skill's Rule 7 block, which gains the agy tiers),
      tests_doctrine_waiting.rs (BLOCK_C and its fragment name Codex or agy units),
      tests_guidance_manifest.rs (the template's wait line names Codex or agy workers),
      format/sections_contract_tests.rs (the standard semi-stable digest moves with the new
      Ultracode sentence and the response-budget wording; the re-recorded row may differ from
      the base only in those two sentences, which the reviewer checks by diffing the rendered
      text; the Codex section itself is frozen by the contract
      codex-section-unchanged-for-every-list, whose digests the contract session records at
      the stage base). The inline tests of format/codex.rs and format/codex_native.rs stay
      unedited. Paste this line into every reviewer prompt.

      GATE: run loom check agy-lane-guidance once beside the final review round; fix failures
      and re-check with --criterion <n>.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Stage signals tell the main agent how to start, watch and size agy workers, or send
      their work to Claude when agy is unavailable; the doctrine, plan-writer skill and
      README name the agy lane without making any lane the default.
    dependencies:
    - agy-worker-lane
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals
      timeout_secs: 1800
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        assets::tests::skill_references
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        codex::limits_contract_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - rg -qF 'gemini-4-neon' CLAUDE.md.template
    - rg -qF -- '--worker agy:<unit-id>' skills/loom-orchestration/SKILL.md
    - rg -qF 'agy helium' skills/loom-plan-writer/SKILL.md
    - rg -qF 'Never start a native Codex or agy unit' agents/loom-lead-engineer.md
    - rg -qF '### Native agy workers' README.md
    setup: []
    files:
    - loom/src/orchestrator/signals/mod.rs
    - loom/src/orchestrator/signals/agy_lane_contract_tests.rs
    - loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
    - loom/src/orchestrator/signals/types.rs
    - loom/src/orchestrator/signals/parse.rs
    - loom/src/orchestrator/signals/generate.rs
    - loom/src/orchestrator/signals/generate/context.rs
    - loom/src/orchestrator/signals/format/mod.rs
    - loom/src/orchestrator/signals/format/codex.rs
    - loom/src/orchestrator/signals/format/codex_native.rs
    - loom/src/orchestrator/signals/format/native_doctrine.rs
    - loom/src/orchestrator/signals/format/agy.rs
    - loom/src/orchestrator/signals/format/agy_tests.rs
    - loom/src/orchestrator/signals/format/codex_golden_tests.rs
    - loom/src/orchestrator/signals/format/fixtures/**
    - loom/src/orchestrator/signals/format/helpers.rs
    - loom/src/orchestrator/signals/format/sections/semi_stable.rs
    - loom/src/orchestrator/signals/format/sections_contract_tests.rs
    - loom/src/orchestrator/signals/tests_size.rs
    - loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
    - loom/src/orchestrator/signals/tests_doctrine_blocks.rs
    - loom/src/orchestrator/signals/tests_doctrine_waiting.rs
    - loom/src/orchestrator/signals/tests_guidance_manifest.rs
    - CLAUDE.md.template
    - skills/loom-orchestration/SKILL.md
    - skills/loom-plan-writer/SKILL.md
    - skills/loom-plan-writer/references/agy-implementers.md
    - skills/loom-plan-writer/references/codex-implementers.md
    - skills/loom-plan-writer/references/authoring-detail.md
    - skills/loom-plan-writer/references/parallelization.md
    - skills/loom-plan-writer/references/stage-sizing.md
    - agents/loom-lead-engineer.md
    - README.md
    - CONTRIBUTING.md
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/orchestrator/signals/format/agy.rs
    - loom/src/orchestrator/signals/format/native_doctrine.rs
    - skills/loom-plan-writer/references/agy-implementers.md
    reachable:
    - symbol: format_agy_implementers_section
      from: format_semi_stable_section
      description: the semi-stable block renders the agy section for a stage that lists agy
    - symbol: log_agy_lane_warning
      from: build_signal_context
      description: signal generation warns when a stage lists agy and the lane is unavailable
    wiring:
    - source: loom/src/orchestrator/signals/generate/context.rs
      pattern: crate::agy::agy_lane()
      description: the shared context builder, used by fresh and recovery signals, records the agy verdict
      literal: true
    before_stage:
    - command: rg -qF 'first = preferred' README.md
      exit_code: 0
      description: the README still calls the first listed lane preferred
    - command: rg -qF 'in preference order' loom/src/orchestrator/signals/types.rs
      exit_code: 0
      description: the implementers field doc still claims a preference order
    after_stage:
    - command: rg -qF 'first = preferred' README.md
      exit_code: 1
      description: the README no longer calls any lane preferred
    - command: rg -qF 'in preference order' loom/src/orchestrator/signals/types.rs
      exit_code: 1
      description: the implementers field doc no longer claims a preference order
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    contracts:
    - id: agy-stage-gets-agy-launch-doctrine
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        a stage with implementers [agy, claude], agy_lane Native and codex_lane
        Unavailable("codex CLI not found"); checks the signal contains '## Agy Implementers',
        'loom subagents start --provider agy', '--worker agy:<unit-id>', '--model
        gemini-helium', '--model gemini-4-neon --effort medium' and 'WAIT with ONE
        background', and contains none of '## Codex Implementers', '--provider codex' and
        'codex:codex-rescue'
      rejects: >-
        a stage that lists agy and gets no launch doctrine, or an agy section copied from the
        Codex text that still starts codex units
    - id: both-native-lanes-share-one-watch
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        implementers [codex, agy, claude] with codex_lane and agy_lane both Native; checks
        '## Codex Implementers' and '## Agy Implementers' each occur once, 'WAIT with ONE
        background' occurs once, and the text after '## Agy Implementers' contains 'follow
        every rule of the Codex Implementers section', 'loom subagents start --provider agy'
        and '--worker agy:<unit-id>'
      rejects: >-
        two full native doctrines in one signal, which tell the main agent to arm two watches
        for one wave, or a short agy section without its start command
    - id: agy-full-doctrine-when-codex-unavailable
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        implementers [codex, agy] with codex_lane Unavailable("codex CLI not found") and
        agy_lane Native; checks the text after '## Agy Implementers' contains 'WAIT with ONE
        background' and '--worker agy:<unit-id>' and does not contain 'follow every rule of
        the Codex Implementers section'
      rejects: >-
        a short agy section that points at Codex rules the signal shows only as an
        unavailable fallback
    - id: agy-unavailable-routes-to-claude
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        implementers [agy, claude] with agy_lane Unavailable("agy is not signed in for loom;
        run loom agy login"); checks the signal contains '## Agy Implementers' and the text
        after it contains 'UNAVAILABLE', 'Reason: agy is not signed in for loom; run loom agy
        login', 'loom-software-engineer' and 'loom-software-developer', and the signal
        contains neither 'loom subagents start' nor 'gpt-6.1-terra'
      rejects: >-
        a fallback that still tells the main agent to start agy units, or one that routes by
        the Codex model names
    - id: agy-section-follows-the-list
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        agy_lane Native and codex_lane Native with implementers [codex, claude], then with
        implementers [claude]; checks neither signal contains '## Agy Implementers'
      rejects: >-
        a section gated on the lane verdict, which teaches agy launches on stages that never
        licensed agy
    - id: agy-intro-names-no-default-lane
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        implementers [agy, claude] with agy_lane Native; checks the text after '## Agy
        Implementers' contains 'PER SUBAGENT' and 'no lane is first or default'
      rejects: >-
        an intro that routes routine work to whichever lane is listed first
    - id: codex-section-unchanged-for-every-list
      file: loom/src/orchestrator/signals/agy_lane_contract_tests.rs
      scenario: >-
        for implementers [codex], [codex, claude], [claude, codex], [codex, agy] and [agy,
        codex, claude], each with codex_lane Native and with Unavailable("native worker
        boundary is unqualified"), and agy_lane set explicitly to AgyLane::Native (so the file
        fails to compile at base); takes the text from '## Codex Implementers' to the next
        '\n## ' and checks its SHA-256 equals the digest the contract session recorded for
        that case from the stage base before writing the test
      rejects: >-
        a shared native-lane renderer, or a re-blessed golden, that changes one byte of the
        Codex section for any lane list or lane state
    - id: doctrine-names-the-agy-lane
      file: loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
      scenario: >-
        CLAUDE_MD_TEMPLATE and ORCHESTRATION_SKILL each contain AGY_MODEL_HELIUM,
        AGY_MODEL_NEON and AGY_MODEL_CARBON; the template contains '`loom subagents start
        --provider codex|agy`', the skill contains '--worker agy:<unit-id>', and
        agents/loom-lead-engineer.md contains 'Never start a native Codex or agy unit'
      rejects: >-
        doctrine that leaves the main agent without an agy tier rule, or a lead engineer that
        may start agy units it cannot start
    - id: plan-writer-teaches-agy-tiers
      file: loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
      scenario: >-
        PLAN_WRITER_SKILL contains 'references/agy-implementers.md', '`agy helium`', '`agy
        neon`' and 'no lane is first or default'; references/agy-implementers.md contains
        'loom agy status' and 'loom agy login'
      rejects: >-
        a plan-writer that cannot route a row to agy, or that orders lanes by preference
    - id: readme-documents-agy-without-a-default-lane
      file: loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs
      scenario: >-
        README.md contains 'loom agy login', '--agy-model', 'pressure.agy_model',
        '--backend claude|codex|agy', '--provider codex|agy' and 'list order means nothing',
        and contains neither 'first = preferred' nor 'summary_agy'
      rejects: >-
        a README that leaves the agy commands and keys undocumented or still calls the first
        listed lane preferred
  - id: agy-reviewer-backends
    name: agy as a pressure reviewer and a loom ask backend
    description: |
      Read first: doc/plans/briefs/agy-support/common.md, then the five worker briefs under
      doc/plans/briefs/agy-support/agy-reviewer-backends/, then
      doc/loom/knowledge/architecture/planning-document-model.md section "One Pipeline, Two
      Drivers" and doc/loom/knowledge/mistakes/completion-runner-blocks.md section "A Pressure
      Run Waited Forever on a Session That Had Nothing to Do".

      Use parallel subagents and skills to maximize performance.

      UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
      Design language to keep: the planner visual system of web/src/plan/ui/DESIGN.md (the
      pressure rail grammar, the Status dot and arrow rules, existing tokens only). The design
      brief is the "Design brief" section of w3-pressure-web.md, quoted verbatim in
      w4-config-keys.md.

      Scope: agy becomes a second, read-only pressure reviewer beside Codex in loom pressure and
      in the planner server, writes nothing itself (loom saves its answer to agy-<plan file
      name> beside the plan), and /address folds in whichever reviews exist. loom ask gains
      --backend agy. The agy summary backend (plan.summary_backend = agy and the
      plan.summary_agy_* keys) is NOT built here: loom plan summary seal needs the lock file
      <runtime>/summaries.lock and the repository summaries directory, and the boundary's
      PrintRequest grants only whole writable directories, so a summary job would need the whole
      planning runtime directory writable (other sessions' launch scripts and permission
      answers). It waits for a boundary grant of single files.

      PUBLIC SURFACE (contracts are written against these before implementation):
      - loom/src/pressure/agy_review.rs (new; module declared in loom/src/pressure/mod.rs):
        pub(crate) fn agy_review_prompt(invocation: &str) -> String;
        pub(crate) fn agy_review_request(repo_root: &Path, invocation: &str, model: &str,
          effort: &str, timeout: Duration) -> crate::agy::print::PrintRequest;
          (writable false, extra_env empty, cwd repo_root, prompt holds
          the invocation and no {{PLAN}})
        pub(crate) fn agy_model_label(model: &str, effort: &str) -> anyhow::Result<String>;
          (Ok "<model>-<effort>"; Err "agy effort <e> is not offered by <model>; it offers <list>");
          loom pressure validates the label before it reads the agy lane, so a label error fails
          the run, the dry run included, whatever the lane verdict
        pub(crate) enum AgyReview { Written, Empty, Failed(String), Stopped }
        pub(crate) fn settle_agy_review(end: &PrintEnd, report: &Path)
          -> anyhow::Result<AgyReview>;
          (PrintEnd is crate::agy::print::PrintEnd = AgyRunEnd<PrintOutcome>; Written only for
          Exited(Ok(Success with text)); TimedOut { after } is Failed("agy did not finish within
          <n> s"); Stopped writes nothing)
        pub(crate) fn agy_plan_visible(repo_root: &Path, plan: &Path) -> Result<(), String>;
          (Ok when the canonical plan lies inside the canonical repo_root; else Err holding the
          plan and "is outside the repository")
        pub(crate) trait AgyProcess: Send { fn is_finished(&self) -> bool;
          fn wait(self: Box<Self>) -> PrintEnd; }
        pub(crate) type AgySpawn = fn(&PrintRequest, &PrintStop)
          -> anyhow::Result<Box<dyn AgyProcess>>;
        pub(crate) fn spawn_print_run(request: &PrintRequest, stop: &PrintStop)
          -> anyhow::Result<Box<dyn AgyProcess>>;
      - loom/src/pressure/agy_env.rs (new): pub(crate) fn agy_lane() -> AgyLane; fn agy_spawn()
        -> AgySpawn; fn codex_availability() -> CodexAvailability. The production values that
        loom pressure and loom ask read; under cfg(test) a thread-local seam
        (agy_env/test_support.rs) installs a fake lane, spawn and Codex lookup so dispatch tests
        run the real command path.
      - loom/src/pressure/mod.rs: PressureResult gains pub agy_model_used: Option<String>;
        PressureDriver::run_pressure(&mut self, round: u32, claude: &str, codex: Option<&str>,
        agy: Option<&str>) -> Result<PressureResult>; PipelineInput gains pub agy_report: &'a
        Path and pub agy: bool. Fake driver pattern: loom/src/pressure/fallback_contract_tests.rs:53.
      - loom/src/pressure/steps.rs: Step::Pressure { claude, codex: Option<String>, agy:
        Option<String> }; pub fn plan_steps(rounds: u32, invocation: &str, report: &Path,
        agy_report: &Path, codex: bool, agy: bool) -> Vec<Step>.
      - loom/src/pressure/paths.rs: pub fn agy_report_path(fs_path: &Path) -> PathBuf, the
        file agy-<plan file name> in the plan's own directory (agy_report_path of
        /r/doc/plans/PLAN-x.md is /r/doc/plans/agy-PLAN-x.md), as codex_report_path builds
        codex-<plan file name>.
      - loom/src/pressure/record.rs: RecordLine gains pub agy_models: Vec<String>, pub
        agy_missing_rounds: Vec<u32>, pub agy: bool. Literal pattern:
        loom/src/pressure/record/tests.rs:11.
      - loom/src/pressure/models.rs: PressureModels gains pub agy: String, pub agy_effort:
        String; loom/src/cli/types_pressure.rs: PressureModelFlags gains pub agy_model:
        Option<String>, pub agy_effort: Option<String> (--agy-model, --agy-effort).
      - loom/src/user_config: UserConfig::pressure_agy_model(&self) -> &str,
        pressure_agy_effort(&self) -> &str; PressureConfig::agy_model(&self) -> Option<&str>,
        agy_effort(&self) -> Option<&str>; keys pressure.agy_model, pressure.agy_effort.
      - loom/src/plan_server/wire/pressure.rs: PressureStepKind::Agy ("agy"); pub enum AgyState
        { Running, ReviewWritten, NoReview, Failed }; pub struct AgyStatus { pub model: String,
        pub state: AgyState, pub report_path: Option<String>, pub error: Option<String> };
        PressureStepView.agy: Option<AgyStatus>; PressureSlots.agy_model, .agy_effort: String;
        PressureOptions.agy_missing: Option<String>, .agy_models: Vec<String>, .agy_efforts:
        BTreeMap<String, Vec<String>>; PressureRunView.agy: bool. Literal pattern:
        loom/src/plan_server/pressure/options/tests.rs:36.
      - loom/src/plan_server/pressure/options.rs: fn validate_slots(slots: &PressureSlots) ->
        Result<(), String> (private; a child contract module calls it; signature unchanged)
        refuses an agy pair agy_efforts does not offer with "invalid_model". Pattern:
        loom/src/plan_server/pressure/options/fallback_contract_tests.rs:1. pub fn
        validate_start(project: &Project, start: &PressureStart, agy_lane: &AgyLane) ->
        Result<(), String> takes the lane verdict the start route already reads (Tools.agy_lane);
        when the lane is not Native it replaces agy_model and agy_effort with
        DEFAULT_PRESSURE_AGY_MODEL and DEFAULT_PRESSURE_AGY_EFFORT before validate_slots, so a
        configured pair that suits no model never blocks a Claude-only or Codex-only start.
        default_slots falls back to the same default pair when the configured pair fails
        agy_efforts.
      - loom/src/plan_server/pressure/view.rs: RunView::new(plan: &str, rounds: u32, codex:
        bool, agy: bool); begin_agy(&mut self, round: u32, model: &str, effort: &str);
        agy_alone(&mut self); finish_agy(&mut self, round: u32, state: StepState, status:
        AgyStatus); end(&mut self, end: PressureEnd) turns a running agy status into NoReview.
        Pattern: loom/src/plan_server/pressure/view/tests.rs:1.
      - loom/src/commands/ask: pub enum Backend { Claude, Codex, Agy }; Backend::process(self)
        -> Option<ProcessLane>; pub enum ProcessLane { Claude, Codex }; ask/agy.rs
        pub(super) const ASK_AGY_EFFORT: &str = "low"; pub(super) fn reply(outcome:
        &PrintOutcome) -> anyhow::Result<WorkerReply>; AskRequest::model() refuses an unknown
        agy id with "unknown agy model". Pattern: loom/src/commands/ask/contract_tests.rs:6.
      - web/src/plan/api/schema-pressure.ts mirrors the wire; rail-model.ts RailRound gains
        agy: RailStop | null; steps.ts pressureProgress counts one stop per reviewer plus the
        address step. Pattern:
        web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx:95.
      PrintOutcome, PrintStatus and AgyUsage come from stage agy-boundary with crate-visible
      fields, so contracts construct them directly.

      WORKERS (table and briefs in doc/plans/briefs/agy-support/agy-reviewer-backends/):
      - contracts first: one contract writer writes the five contract files listed under
        contracts; they are frozen before any worker starts. The freeze scaffold adds each Rust
        contract file's #[cfg(test)] mod line (in pressure/mod.rs, options.rs, view.rs and
        commands/ask/mod.rs); workers keep those lines and add one only if it is absent (a
        second declaration is E0428).
      - w4-config-keys (haiku), w1-pipeline-and-terminal (opus), w2-planner-server (opus),
        w3-pressure-web (sonnet), w5-ask-agy (sonnet) start together. w1 lands the shared
        pipeline types and the agy_env seam first (its brief's Order); w2 writes against the pinned names and builds
        once w1's types are in. w4's two getters close w1's only outside dependency.
      - Fix rounds go to a Claude worker of the same tier as the code's author.

      INVARIANTS:
      - Both report files (codex-<plan> and agy-<plan>) are deleted at the start of every round,
        at the end of the run, on a Stop and on an error, whether or not each reviewer runs.
        After Record, run_pipeline runs every remaining DeleteReport step, keeps the first
        cleanup error and returns the record outcome; its Err and Stop arms delete both reports
        through one helper that attempts the second delete even when the first fails. The
        record error (or the step error) stays primary over a cleanup error. W1's unit tests
        in loom/src/pressure/tests.rs cover this with real files, a failing first delete and a
        counting driver that records each delete path; steps-clear-both-reports covers only the
        step list and final-cleanup-attempts-both-deletes the pipeline.
      - commands/address.md names both reviews (codex-<basename of $1> and agy-<basename of
        $1>, read whichever exist) and stops only when neither exists; the sentence "IF THAT
        REVIEW FILE DOES NOT EXIST, STOP." is gone, and "An empty review file counts as
        missing." and the completion sentence stay.
      - The loom pressure help line in loom/src/cli/types.rs (the Pressure variant's doc
        comment) reads "Pressure-test a plan with Claude, Codex and agy review rounds", on one
        line.
      - /address runs only when at least one report holds a non-whitespace byte
        (review_present); otherwise address_skipped.
      - agy runs with writable false and no extra grants; only loom writes the agy report, and
        only after a Success result with text.
      - A failed or empty agy review never stops a run; a spawn failure stops it.
      - A Codex-only or Claude-only run renders the same record line, terminal lines and web
        words as before the stage.
      - Stop, Ctrl-C and server shutdown end a running agy review through its PrintStop
        (stop_and_wait, registered before the spawn); each run is owned by the runner's owner
        thread (crate::agy::print), which enforces the deadline whether or not any caller polls,
        and no other thread signals a pid or group. The terminal's Ctrl-C handler calls
        stop_agy on the AgyStopSlot the main thread filled before the spawn, then retires Codex
        and exits 130.
      - A plan that resolves outside the repository gets no agy review: agy_plan_visible is
        checked before agy is enabled, in loom pressure (live and dry run) and in the planner
        start, and a skipped run never calls the AgySpawn.
      - loom ask --backend agy runs at a fixed effort (low) with an overridable --model and has
        no configuration key; pressure.agy_model and pressure.agy_effort are the only agy
        settings of this stage.
      - Codex tests that terminate a recorded child keep crate::test_stand_in after
        require_orphan_signals!() (pattern: loom/src/plan_server/pressure/tests/duties.rs), so
        integration::stand_in_signal_guard passes; agy tests start no child.
      - Dispatch-level tests run `loom ask` and `loom pressure` through crate::cli::dispatch in a
        child of the test binary (the ctrlc crate allows one handler per process), with the
        agy_env test seam; they assert the PrintRequest fields and the files left behind.

      INTEGRITY (existing tests this stage edits, and why):
      - loom/src/pressure/fallback_contract_tests.rs, loom/src/commands/pressure/fallback_contract_tests.rs,
        loom/tests/pressure_pipeline_contracts/support.rs: frozen contracts of an earlier plan;
        the run_pressure signature and struct literals gain the agy argument and fields. One
        assertion changes, in loom/src/pressure/fallback_contract_tests.rs: the exact call list of
        a_run_without_codex_is_claude_only. plan_steps now deletes both reports at every
        boundary even with both extra reviewers off, so Call::Delete becomes Call::Delete(PathBuf)
        (the fake records the path of each delete), both stale files are seeded, and the list is
        Delete(codex report), Delete(agy report), Pressure(1), Delete(codex report), Delete(agy
        report), Pressure(2), Delete(codex report), Delete(agy report); both files must be gone
        afterwards. Its other assertions stay: no Codex invocation, no Address or Skipped call,
        the record line ends "2 rounds, Claude review only (Codex not installed)" and holds no
        ", Codex "; one added assertion: no ", Agy ". The other two files pin no delete count.
        loom/src/pressure/tests.rs expectations that list deletes (the two-round order, the
        record-failure, failed-step and interior-refusal tests and the plan_steps tests) change
        to the doubled sequence.
      - loom/tests/pressure_gate_policy_contracts.rs: the agy prompt file joins its list with one
        added assert_eq on the question list.
      - loom/tests/plan_handoff_contracts/drive.rs:67 and
        loom/src/planning/tests/pressure_tests.rs:57: struct literals gain fields.
      - loom/src/plan_server/wire/tests_pressure.rs: exhaustive enum matches gain Agy and
        AgyState.
      - loom/src/commands/ask/run_tests.rs, eval_tests.rs: Backend::<x>.parse becomes
        ProcessLane::<x>.parse.
      - pressure, user_config, config_api and completion unit tests and the web pressure tests:
        literals and fixtures gain the agy fields; text expectations change only for runs
        with agy.

      GATE: after every worker returns, the main agent rebuilds the bundle with cd web && bun
      run build and leaves web/dist in the tree (the gate's build criterion writes nothing into
      web/dist), then runs loom check <stage-id> --static, then one review round
      (loom-code-reviewer with focus on process lifetime, report cleanup and the read-only
      boundary request), then loom check once beside it.

      SIZE: about 90 minutes. Fallback cut if the stage overruns: w5-ask-agy (loom ask
      --backend agy) moves to its own stage after this one; it shares no file with the other
      rows.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too, including a loom memory decision that the agy summary backend was left out and why;
      NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory. A PrintRun
      has no pid() and no cancel(): a consumer ends it through its PrintStop, and agy_lane()
      starts no agy process (common.md section 4); a worker that finds otherwise records it and
      reports.
    summary: >-
      Adds agy as a second, read-only reviewer in loom pressure and the planner's pressure run
      (report agy-<plan file name>, new keys pressure.agy_model and pressure.agy_effort, flags
      --agy-model and --agy-effort) and adds loom ask --backend agy. The agy summary backend is
      deferred until the boundary can grant single files.
    dependencies:
    - agy-worker-lane
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib pressure::'
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::tests_pressure
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::ask
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::pressure::agy_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::pressure::dispatch_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::ask::agy_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::ask::dispatch_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan_server::pressure::tests::agy
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib dispatch_tests -- --list
        | rg -c 'pressure_dispatch_runs_agy_and_cleans_reports|pressure_dispatch_flags_override_configured_agy_pair|pressure_dispatch_external_plan_skips_agy|pressure_dispatch_dry_run_lists_agy_and_both_deletes|ask_dispatch_agy_default_model_reaches_launch|ask_dispatch_agy_model_override_reaches_launch|ask_dispatch_agy_unknown_model_never_spawns'
        | rg -qx 7
      timeout_secs: 1800
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib pressure::tests -- --list
        | rg -c 'post_record_cleanup_attempts_both_deletes_when_the_first_fails|record_error_stays_primary_when_cleanup_also_fails|stop_deletes_both_reports_even_when_the_first_delete_fails|step_error_deletes_both_reports_and_keeps_its_error|both_reports_are_gone_after_ok_record_failure_and_stop'
        | rg -qx 5
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib user_config
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir::config_sections
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib completions::dynamic
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib cli::types_pressure
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib planning::tests::pressure_tests
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test pressure_pipeline_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test pressure_gate_policy_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_handoff_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test ask_contracts
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --test integration --
        binary_spawn_guard stand_in_signal_guard
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: >-
        cd web && bun run typecheck && bun run lint && bun run format:check &&
        bun run test src/plan/chat/pressure src/plan/api/schema-pressure.test.ts src/plan/header
        src/plan/ui/activity-glyphs.test.tsx src/plan/help src/plan/chat/composer
        src/components/settings-model.test.ts
      timeout_secs: 900
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/agy-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
        node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist
      timeout_secs: 900
    - command: cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
      timeout_secs: 1200
    setup: []
    files:
    - loom/src/pressure/**
    - loom/src/commands/pressure/**
    - loom/src/plan_server/pressure/**
    - loom/src/plan_server/wire/pressure.rs
    - loom/src/plan_server/wire/tests_pressure.rs
    - loom/src/commands/ask/**
    - loom/src/cli/types_pressure.rs
    - loom/src/cli/types.rs
    - loom/src/completions/dynamic/**
    - loom/src/user_config/**
    - loom/src/fs/work_dir/config_sections/**
    - loom/src/commands/config/**
    - loom/src/commands/status/web/config_api/**
    - loom/src/planning/tests/pressure_tests.rs
    - commands/address.md
    - loom/tests/pressure_pipeline_contracts.rs
    - loom/tests/pressure_pipeline_contracts/**
    - loom/tests/pressure_gate_policy_contracts.rs
    - loom/tests/plan_handoff_contracts/drive.rs
    - web/src/plan/**
    - web/src/components/settings-model.ts
    - web/src/components/settings-model.test.ts
    - web/src/api/fixtures/config.json
    - web/dist/**
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/pressure/agy_review.rs
    - loom/src/pressure/agy_review.md
    - loom/src/commands/pressure/agy.rs
    - loom/src/plan_server/pressure/agy.rs
    - loom/src/plan_server/pressure/driver/reviewers.rs
    - loom/src/commands/ask/agy.rs
    - loom/src/pressure/agy_env.rs
    - loom/src/pressure/agy_env/test_support.rs
    - loom/src/commands/pressure/agy_tests.rs
    - loom/src/commands/pressure/dispatch_tests.rs
    - loom/src/commands/ask/agy_tests.rs
    - loom/src/commands/ask/dispatch_tests.rs
    - loom/src/plan_server/pressure/tests/agy.rs
    - web/src/plan/chat/composer-gate.test.ts
    - web/src/plan/chat/pressure/agy-status.tsx
    wiring:
    - source: loom/src/commands/pressure/agy.rs
      pattern: agy_review_request
      description: the terminal driver builds its agy run from the shared read-only request
    - source: loom/src/plan_server/pressure/agy.rs
      pattern: agy_review_request
      description: the planner's agy half builds its run from the same shared request
    - source: loom/src/plan_server/pressure/routes.rs
      pattern: agy_lane
      description: a started run includes agy only when the agy lane is ready
    - source: loom/src/pressure/models.rs
      pattern: pressure_agy_model
      description: the agy model slot resolves flag, project, then user configuration
    - source: loom/src/commands/ask/mod.rs
      pattern: agy::ask
      description: loom ask sends the agy backend to the agy lane
    - source: commands/address.md
      pattern: agy-<basename of $1>
      description: /address reads the agy review beside the Codex one
      literal: true
    - source: web/src/plan/chat/pressure/rail-step.tsx
      pattern: agy-status
      description: the rail draws the agy stop with its status line
      literal: true
    - source: loom/src/commands/pressure/agy.rs
      pattern: settle_agy_review
      description: the terminal driver saves the agy review only through the shared settle
      literal: true
    - source: loom/src/plan_server/pressure/agy.rs
      pattern: settle_agy_review
      description: the planner's agy half saves the review only through the shared settle
      literal: true
    - source: loom/src/plan_server/pressure/install.rs
      pattern: agy_spawn
      description: the planner's production tools carry the agy spawn function
      literal: true
    - source: web/src/plan/ui/activity-glyphs.tsx
      pattern: Agy reviewing
      description: the activity pill labels a running agy review
      literal: true
    - source: web/src/plan/chat/pressure/pressure-dialog.tsx
      pattern: agy_efforts
      description: the pressure dialog draws the Agy row with the efforts its model offers
      literal: true
    - source: loom/src/commands/pressure/mod.rs
      pattern: agy_env::agy_lane
      description: loom pressure reads the agy lane through the one seam
      literal: true
    - source: loom/src/commands/pressure/mod.rs
      pattern: agy_plan_visible
      description: loom pressure enables agy only for a plan inside the repository
      literal: true
    - source: loom/src/plan_server/pressure/driver.rs
      pattern: agy_plan_visible
      description: the planner start enables agy only for a plan inside the repository
      literal: true
    - source: loom/src/pressure/mod.rs
      pattern: delete_reports
      description: the Stop and Err arms delete both reports, attempting the second after a failure
      literal: true
    - source: loom/src/commands/pressure/terminal.rs
      pattern: stop_agy
      description: the Ctrl-C handler stops the agy run through its PrintStop
      literal: true
    - source: loom/src/plan_server/pressure/agy.rs
      pattern: stop_and_wait
      description: the planner's agy half ends its run through its PrintStop
      literal: true
    - source: loom/src/plan_server/pressure/recover.rs
      pattern: stop_and_wait
      description: Stop and shutdown teardown stop the registered agy run
      literal: true
    - source: loom/src/plan_server/pressure/install.rs
      pattern: agy_sweep
      description: the planner's production tools carry the run-home sweep recovery calls
      literal: true
    - source: loom/src/commands/ask/agy.rs
      pattern: agy_env::agy_spawn
      description: loom ask starts its agy run through the one spawn seam
      literal: true
    - source: loom/src/commands/ask/agy.rs
      pattern: stop_and_wait
      description: Ctrl-C ends the loom ask agy run through its PrintStop
      literal: true
    reachable:
    - symbol: spawn_print
      from: execute
      description: loom pressure starts the agy review through the confined runner
    - symbol: spawn_print
      from: install_with
      description: the planner's production tools start the agy review through the confined runner
    - symbol: spawn_print
      from: ask_documents
      description: loom ask --backend agy starts its run through the confined runner
    - symbol: stop_agy
      from: retire_on_signal
      description: the signal handler stops the agy run through its PrintStop
    - symbol: agy_plan_visible
      from: execute
      description: loom pressure checks the plan is inside the repository before enabling agy
    - symbol: agy_plan_visible
      from: accept
      description: the planner start checks the plan is inside the repository before enabling agy
    before_stage:
    - command: rg -qF 'IF THAT REVIEW FILE DOES NOT EXIST' commands/address.md
      exit_code: 0
      description: /address still stops when the Codex review alone is missing
    after_stage:
    - command: rg -qF 'IF THAT REVIEW FILE DOES NOT EXIST' commands/address.md
      exit_code: 1
      description: /address no longer stops when the Codex review alone is missing
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    - loom-typescript
    - loom-react
    - loom-frontend-design
    contracts:
    - id: agy-review-request-is-read-only
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        agy_review_request(root, "doc/plans/PLAN-x.md", "gemini-4-carbon", "high", 600 s);
        checks writable is false, extra_env is empty, cwd is root, model and
        effort are passed through, and the prompt contains "doc/plans/PLAN-x.md" and not
        "{{PLAN}}"
      rejects: >-
        a request that lets agy write the worktree or any extra directory, or a prompt that
        never names the plan
    - id: agy-review-settles-only-success
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        settle_agy_review into a temp report path with AgyRunEnd::Exited(Ok(Success, "## Review\nfinding")),
        Exited(Ok(Success, "  \n")), Exited(Ok(Error with error "quota")), Exited(Err("spawn
        failed")), TimedOut { after: 30 s } and Stopped; checks Written with the file holding
        exactly the response, then Empty, Failed("quota"), Failed containing "spawn failed",
        Failed("agy did not finish within 30 s") and Stopped, with no file in the last five
        cases
      rejects: >-
        writing a blank or failed response as a review that /address would fold in, or turning
        a failed review into an error that stops the run, or a stop or timeout reported as the same
        failure
    - id: steps-clear-both-reports
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        plan_steps(2, "doc/plans/PLAN-x.md", codex_report, agy_report, false, true); checks each
        round is DeleteReport(codex_report), DeleteReport(agy_report), Pressure { codex: None,
        agy: Some(invocation) }, Address, and the list ends Record, DeleteReport(codex_report),
        DeleteReport(agy_report); with codex true and agy false the agy report is still deleted
      rejects: >-
        a step list that leaves a stale agy report for /address, or that skips /address when
        agy is the only reviewer
    - id: address-runs-on-either-review
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        run_pipeline with a fake driver over one round with codex and agy true, the driver
        writing only the agy report in run_pressure (agy_model_used Some("gemini-4-carbon-high"),
        codex_model_used Some("gpt-6.2-sol")); checks run_address is called and the recorded
        line is "- 2026-10-26: Claude opus, Codex gpt-6.2-sol, Agy gemini-4-carbon-high; 1 round,
        Codex review missing in round 1"; a second run where neither report is written calls
        address_skipped and records "... Codex review missing in round 1 and Agy review missing
        in round 1"
      rejects: >-
        gating /address on the Codex report alone, or dropping the agy model and missing rounds
        from the record
    - id: record-keeps-codex-lines
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        RecordLine render with codex true and agy false, and with both false; checks the lines
        equal "- 2026-10-26: Claude opus, Codex gpt-6.2-sol; 1 round, review addressed" and
        "- 2026-10-26: Claude opus; 1 round, Claude review only (Codex not installed)"
      rejects: >-
        a render change that alters records of runs without agy, which the planner reads back
        as dated list items of the Pressure tests section
    - id: agy-report-sits-beside-plan
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        agy_report_path(Path::new("/r/doc/plans/PLAN-x.md")); checks it equals
        PathBuf::from("/r/doc/plans/agy-PLAN-x.md")
      rejects: >-
        any other file name or directory for the agy report, which /address would never find
    - id: agy-label-refuses-unoffered-effort
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        agy_model_label("gemini-4-carbon", "xhigh") and agy_model_label("gemini-4-carbon",
        "high"); checks the first is Err whose text contains "agy effort xhigh is not offered
        by gemini-4-carbon" and the second is Ok("gemini-4-carbon-high")
      rejects: >-
        a label that passes an effort the model does not offer through to agy, or a refusal
        that does not name the effort and the model
    - id: final-cleanup-attempts-both-deletes
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        run_pipeline over one round with a driver that records the path of each delete and fails
        the delete of the codex report every time; checks that after Record the calls are
        Delete(codex report) then Delete(agy report) and the returned error is the codex delete
        error; the same driver with a Stop verdict attempts both deletes; with a plan the record
        step refuses, the returned error is the record error and both deletes were attempted
      rejects: >-
        a cleanup that returns after the first delete and leaves a stale agy review for /address
    - id: agy-plan-outside-repo-is-skipped
      file: loom/src/pressure/agy_contract_tests.rs
      scenario: >-
        agy_plan_visible(root, plan) for a plan inside root, an absolute plan in a different
        temporary directory, and a symlink inside root that points at that outside plan; checks
        Ok, then Err containing "is outside the repository" for both outside cases
      rejects: >-
        an agy review enabled for a plan the read-only repository launch cannot open, whose
        "cannot open the file" answer would be saved as a review
    - id: agy-effort-must-suit-model
      file: loom/src/plan_server/pressure/options/agy_contract_tests.rs
      scenario: >-
        validate_slots on default-valid slots with agy_model gemini-4-carbon and agy_effort
        xhigh, then gemini-4-neon with xhigh, then an unknown agy model; checks
        Err("invalid_model"), Ok(()), Err("invalid_model")
      rejects: >-
        accepting an effort the chosen agy model does not offer, which would fail only after
        the run has started Claude
    - id: run-view-ends-agy
      file: loom/src/plan_server/pressure/view/agy_contract_tests.rs
      scenario: >-
        RunView::new("doc/plans/PLAN-x.md", 1, false, true), begin_agy(1, "gemini-4-carbon",
        "high"), then end with a stopped PressureEnd; checks the view has agy true, one step of
        kind Agy in state Stopped whose agy status is NoReview
      rejects: >-
        a stopped run that keeps showing agy as running in every tab
    - id: ask-agy-reply-counts-tokens-once
      file: loom/src/commands/ask/agy_contract_tests.rs
      scenario: >-
        reply on a PrintOutcome with status Success, response "answer", usage input 1000,
        cache_read 400, output 50, thinking 20, duration 1.5 s; checks answer "answer", input
        600, cache read 400, cache write 0, output 50, latency 1500; reply on status Error with
        error "quota" is Err containing "quota"
      rejects: >-
        counting cached input twice, adding thinking to output a second time, or printing a
        failed run as an answer
    - id: ask-agy-model-is-checked
      file: loom/src/commands/ask/agy_contract_tests.rs
      scenario: >-
        an AskRequest with backend Agy and model gemini-pro, and one with no model; checks the
        first model() is Err containing "unknown agy model" and the second is Ok("gemini-helium")
      rejects: >-
        sending an unknown id to agy, or defaulting the agy backend to another provider's model
    - id: agy-only-run-rail
      file: web/src/plan/chat/pressure/contracts/agy-review.contract.test.tsx
      scenario: >-
        the pressure-run fixture changed to a live round-1 run with codex false, agy true and one
        running claude_pressure step parses with pressureRunSchema; railRounds gives one open
        round whose second stop is null and whose agy and address stops are queued;
        pressureProgress total is 3, and 4 with codex true
      rejects: >-
        a rail or counter that draws the address step only for Codex runs, or a schema that
        refuses the agy fields
  - id: agy-quota
    name: agy subscription quota in the poller, Model Budget, TUI and web meters
    description: |
      Add agy as a third quota provider: polled through the agy boundary, cached as quota/agy.json,
      kept in the quota history, named in the Model Budget section with routing text, drawn in the
      TUI quota line and the web meters when a reading exists, and fed to the time-left estimate and
      the statistics quota series. Read doc/plans/briefs/agy-support/common.md and this stage's
      section of the plan (doc/plans/, by line range) before starting.
      Use parallel subagents and skills to maximize performance.

      UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
      The design brief is already written: it is the "Design brief" section of the w2 and w3 briefs,
      identical in both. It keeps the existing design language (Theme::header, Theme::dimmed, the
      bar glyphs and layout tiers of loom/src/commands/status/ui/tui/ledger/quota.rs; the
      ProviderGroup markup, eyebrow label, health tones and container breakpoints of
      web/src/components/quota-meters.tsx and quota-meters.css) and adds no colour, component,
      breakpoint or dependency. Reference screens: the TUI quota line at 120, 90 and 64 columns and
      the web footer at 1280, 768 and 360 px.

      PUBLIC SURFACE (the contract session writes against these; crate-internal unless said
      otherwise). The contract session also adds each Rust contract module's declaration line
      (#[cfg(test)] mod <name>;) to its parent file; workers keep those lines.
      - loom/src/quota/model.rs: pub struct QuotaSnapshot { pub claude: Option<ProviderQuota>,
        pub codex: Option<ProviderQuota>, #[serde(default, skip_serializing_if =
        "Option::is_none")] pub agy: Option<ProviderQuota> }. ProviderQuota { observed_at: i64,
        windows: Vec<QuotaWindow>, plan: Option<String>, error: Option<String> } and QuotaWindow {
        kind: WindowKind, used_percent: f64, resets_at: Option<i64> } are unchanged. JSON without
        an agy key reads as agy None; agy None serializes with no agy key.
      - loom/src/quota/mod.rs: pub mod agy; pub fn read_snapshot(work_root: &Path) -> QuotaSnapshot
        reads quota/agy.json through cache::read_provider(work_root, "agy"). Writer for a test:
        pub fn crate::quota::cache::write_provider(work_root: &Path, provider: &str, quota:
        &ProviderQuota) -> anyhow::Result<()>.
      - loom/src/quota/agy.rs: pub fn parse_usage(json: &str, now: i64) ->
        anyhow::Result<ProviderQuota>; pub fn poll_once(now: i64) -> anyhow::Result<ProviderQuota>
        (never called by a test). parse_usage reads command.data.groups[].buckets[] and matches by
        bucket id only: gemini-5h gives WindowKind::FiveHour, gemini-weekly gives
        WindowKind::SevenDay, every other id (3p-5h, 3p-weekly) is ignored. used_percent =
        (1 - remaining_fraction) * 100 through clamp_percent, an integer fraction accepted;
        reset_time RFC 3339 to epoch seconds, absent or malformed gives None. windows ordered
        five-hour then seven-day; observed_at now; plan None; error None. Invalid JSON, a top-level
        status present and not "SUCCESS", or missing command.data.groups is Err. Real sample to use
        in the contract, with the "Claude and GPT models" group moved first (the line breaks below
        are not part of it): {"conversation_id":"c1",
        "status":"SUCCESS","response":"","duration_seconds":2.7,"num_turns":0,"usage":{},
        "command":{"name":"usage","data":{"description":"Quota","groups":[{"name":"Claude and GPT
        models","buckets":[{"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly",
        "remaining_fraction":0.5,"reset_time":"2026-12-19T07:10:03Z"},{"id":"3p-5h","name":"Five
        Hour Limit Remaining","window":"5h","remaining_fraction":1}]},{"name":"Gemini Models",
        "buckets":[{"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly",
        "remaining_fraction":0.9880104660987854,"reset_time":"2026-12-25T18:24:14Z"},{"id":
        "gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":
        0.956829845905304,"reset_time":"2026-12-18T23:24:14Z"}]}]}}}. Expected: five-hour used
        4.3170154094696 (within 1e-9) resets_at 1_797_636_254; seven-day used 1.19895339012146
        (within 1e-9) resets_at 1_798_223_054. File shape to copy:
        loom/src/quota/freshness_contract_tests.rs:1-8.
      - loom/src/quota/poller.rs: use super::agy; beside use super::codex; run_quota_poller takes
        shutdown: &Arc<AtomicBool>. pub(super) type LaneFn = fn() -> crate::agy::AgyLane; pub(super)
        type ReadFn = fn(i64, &Arc<AtomicBool>) -> anyhow::Result<Option<ProviderQuota>>; fn
        poll_agy(work_root, state, shutdown) calls pub(super) fn poll_agy_with(work_root: &Path,
        state: &mut ProviderState, shutdown: &Arc<AtomicBool>, lane: LaneFn, read: ReadFn) with
        crate::agy::agy_lane and agy::poll_once. poll_agy_with: lane() Unavailable gives
        apply_agy_poll(.., None); a flag already set returns at once without reading; read(now,
        shutdown) Ok(None) returns with nothing published, recorded or rescheduled; Ok(Some(q))
        gives apply_agy_poll(.., Some(Ok(q))); Err(e) with the flag set returns silently, otherwise
        apply_agy_poll(.., Some(Err(e))). pub(super) fn apply_agy_poll(work_root: &Path, state: &mut
        ProviderState, outcome: Option<anyhow::Result<ProviderQuota>>): None clears quota/agy.json
        and reschedules without an error; Some(Ok(q)) writes quota/agy.json and one row of
        quota/history/agy.jsonl through finish_poll; Some(Err(e)) records a poll failure.
        ProviderState::new() is pub(super) today. The planning server runs the same poller thread
        (loom/src/plan_server/summaries/mod.rs calls spawn_quota_poller), so loom plan polls agy as
        well; the module doc names both hosts.
      - quota history: crate::quota::history::record_successful_observation(work_root: &Path,
        provider: &str, quota: &ProviderQuota) -> anyhow::Result<()> (pub(crate), reachable from a
        child of crate::quota) and pub fn crate::quota::read_history(work_root: &Path, provider:
        &str, since: i64, until: Option<i64>) -> QuotaHistoryRead (field points: Vec<..>), which
        serves the provider name "agy" once history_store::PROVIDERS lists it (agy-accounting's
        attach_quota_history in commands/usage relies on it). It records
        with the real clock: use observed_at values a few seconds before chrono::Utc::now(). Fixture
        pattern: loom/src/quota/history_tests.rs:7-23 and :69-88 with tempfile::tempdir.
      - loom/src/tokens/model.rs: #[serde(rename_all = "kebab-case")] pub enum QuotaProvider {
        Claude, Codex, Agy } (wire "agy"); QuotaLeft { provider: QuotaProvider, minutes_left:
        Option<u32>, lasts_to_reset: bool }.
      - loom/src/tokens/quota_points.rs (private module): pub(super) fn quota_left(work_root: &Path,
        now: i64) -> Vec<QuotaLeft> includes agy; pub(super) fn quota_inputs(work_root: &Path) ->
        [PathBuf; 6] = the claude, codex and agy snapshots (cache::provider_path), then
        quota/history/claude.jsonl, codex.jsonl, agy.jsonl. A history row is {"schema_version": 1,
        "observed_at": <t>, "windows": [{"kind": "five-hour", "used_percent": <p>, "resets_at":
        <r>}], "plan": null}. Fixture pattern: row and write_history in
        loom/src/tokens/quota_points_tests.rs:23-42 (copy them into the contract file) and the
        crate::tokens::tests_fixture::Fixture it uses.
      - loom/src/global_stats/quota.rs: pub(super) fn series(projects: &[ProjectDir]) ->
        Vec<QuotaSeries>, ProjectDir { name: String, path: PathBuf } (private to global_stats, fields
        visible to its children), QuotaSeries { provider: String, plan: Option<String>, points:
        Vec<QuotaPoint> }. A project's history is <path>/quota/history/<provider>.jsonl, read only
        when <path>/quota and <path>/quota/history are real directories.
      - loom/src/orchestrator/signals/format/budget.rs: pub(crate) fn
        format_model_budget_section(quota: &QuotaSnapshot, now: i64) -> Option<String> (signature
        unchanged). Lines: "## Model Budget", blank, "Claude: ...", "Codex: ...", "Agy: ..." (each
        only for a fresh reading; a window with no reset prints "5h 80% used"), then at most one
        routing line; no trailing newline. CLAUDE_ROUTING, CODEX_ROUTING and BOTH_ROUTING (budget.rs
        :8-10) are unchanged. New, exact: AGY_ROUTING = "Routing: Agy quota is under pressure. Give
        straightforward, well-specified pieces to codex where this stage licenses codex and its Codex
        Implementers section says codex is available, else to the matching Claude tier: helium- and
        neon-tier work to sonnet, boilerplate and simple unit tests to haiku."; CLAUDE_ROUTING_AGY = "Routing: Claude quota is under pressure. Give each straightforward,
        well-specified piece to one lane: codex where this stage licenses codex and its Codex
        Implementers section says codex is available, or agy where this stage licenses agy and its
        Agy Implementers section says agy is available; choose by the nature of the piece and by
        quota. Give every piece whose brief settles every decision to haiku. Never move a piece
        below the tier Rule 7 names for it."; CODEX_ROUTING_AGY = "Routing: Codex quota is under
        pressure. Give straightforward, well-specified pieces to agy where this stage licenses agy
        and its Agy Implementers section says agy is available, else to the matching Claude tier:
        terra- and sol-tier work to sonnet, boilerplate and simple unit tests to haiku.";
        BOTH_ROUTING_AGY = "Routing: Claude and Codex quota are under pressure. Give straightforward,
        well-specified pieces to agy where this stage licenses agy and its Agy Implementers section
        says agy is available; otherwise allocate as Rule 7 says.". Rule: agy has no fresh reading:
        today's three lines, nothing added; agy fresh and not pressured: (claude, codex) pressured
        gives BOTH_ROUTING_AGY, claude only CLAUDE_ROUTING_AGY, codex only CODEX_ROUTING_AGY, neither
        no routing line, and the legacy line is replaced, never extended (at most one Routing: line);
        agy alone pressured: AGY_ROUTING; agy with others: "Routing: Claude and Agy quota are under
        pressure. Allocate as Rule 7 says.", "Routing: Codex and Agy ..." or "Routing: Claude, Codex
        and Agy ...". Pressure is used_percent >= 75
        with no reset within 1800 s; use resets_at None and whole percents (80 pressed, 40 and 10
        not). Fixture helpers to copy: loom/src/orchestrator/signals/budget_contract_tests.rs:10-25.
      - loom/src/commands/status/ui/tui/ledger/quota.rs: pub fn quota_line(snapshot:
        &QuotaSnapshot, left: &[QuotaLeft], now: i64, width: u16) -> Line<'static> and pub fn
        has_quota(snapshot: &QuotaSnapshot) -> bool (signatures unchanged). The agy group, named
        "agy", follows codex after " │ " only when snapshot.agy is Some. Fixture (copy from
        loom/src/commands/status/ui/tui/ledger/quota_tests.rs:16-52): NOW 1_788_523_200; claude
        observed NOW, five-hour 48% resets 1_788_531_180, seven-day 31% resets 1_788_876_000;
        codex observed 1_788_522_960, seven-day 63% resets 1_788_728_400, plan "pro"; agy observed
        1_788_523_140, five-hour 22% resets 1_788_535_800, seven-day 54% resets 1_788_998_400.
        Without agy at 120: " claude 5h ━━━━╌╌╌╌ 48% · 2h13m  7d ━━╌╌╌╌╌╌ 31% · 4d2h │ codex 5h
        —  7d ━━━━━╌╌╌ 63% · 2d9h" (single spaces except the two before each "7d"). With agy at
        120: " claude 5h 48% · 2h13m  7d 31% · 4d2h │ codex 5h —  7d 63% · 2d9h │ agy 5h 22% ·
        3h30m  7d 54% · 5d12h" (102 cells); at 90: " claude 5h 48% · 7d 31% │ codex 5h — · 7d 63%
        │ agy 5h 22% · 7d 54%" (67 cells). Derived from window_join, window_spans and
        provider_spans (quota.rs:159-232): re-derive before freezing.
      - web/src/api/schema.ts (exported): quotaSnapshotSchema = z.object({ claude:
        providerQuotaSchema.nullable(), codex: providerQuotaSchema.nullable(), agy:
        providerQuotaSchema.nullable().optional() }). web/src/api/token-schema.ts (exported):
        quotaLeftSchema with provider z.enum(["claude", "codex", "agy"]).
        web/src/components/quota-meters.tsx: QuotaMeters({ snapshot, quotaLeft?, nowSecs,
        className? }) draws a gauge per window with role img named "<provider> 5h window <N>% used,
        resets in <X>" and, for a claude or codex without a reading, a ghost group named "<Label>
        limits: no reading"; agy has no ghost. Render pattern (TooltipProvider wrapper):
        web/src/components/quota-meters.test.tsx:24-30.
      - web/src/plan/help/topics.ts: the sentence "The footer shows the Claude and Codex limits
        side by side; Settings > Summaries shows the rebuild statistics." becomes "The footer
        shows the Claude and Codex limits side by side, and the agy limits beside them once agy
        has a reading; Settings > Summaries shows the rebuild statistics."; topics.test.tsx
        keeps its "Claude and Codex limits" assertion and gains one for the agy clause.
      Contract files hold only contract tests; write any helper they need inside the file.

      WORKERS: the table in the plan's agy-quota section is authoritative. Territories are
      DISJOINT. Workers NEVER spawn subagents. Spawn all three BY AGENT TYPE in ONE message, each
      with the fixed prompt plus "Your brief: <path>. Read it in full before anything else.": w1,
      w2 and w3 as loom-software-engineer (sonnet). Briefs are in
      doc/plans/briefs/agy-support/agy-quota/: w1-quota-core.md, w2-budget-and-tui.md,
      w3-web-meters.md. Name the frozen contract files read-only in every prompt. The crate's
      test build compiles once w1 has added QuotaSnapshot.agy, QuotaProvider::Agy and quota::agy
      and w2 has added agy: None to its literals; both briefs make that their first step. This
      stage starts no codex unit and needs no opus worker; a worker that fails clear acceptance
      moves up one tier with its evidence. Route a review round's fixes to one
      loom-software-engineer, or one loom-software-developer when every finding is mechanical.

      INVARIANTS: without an agy reading every Model Budget section, TUI quota line, web footer
      and serialized status frame is byte for byte what it is today; agy never draws a "no
      reading" placeholder; the history store, the time-left inputs and the statistics series all
      use the same three providers; no lane is worded as first, default or preferred; an agy read
      never runs outside the agy boundary and never runs when crate::agy::agy_lane() is not Native.

      INTEGRITY: expected TI-edit events, each because the test builds a widened struct or pins a
      list this stage grows, and still asserts its old rule in full:
      loom/src/orchestrator/signals/budget_contract_tests.rs and
      loom/src/commands/status/ui/tui/ledger/tests_tokens_contracts.rs (frozen contracts; agy: None
      in their QuotaSnapshot literals, no assertion changed),
      loom/src/orchestrator/signals/format/budget_tests.rs,
      loom/src/commands/status/ui/tui/ledger/quota_tests.rs, the test module of
      loom/src/commands/status/ui/tui/ledger/header.rs and
      loom/src/commands/status/ui/tui/ledger/tests_tokens.rs (agy: None in literals; quota_tests.rs
      also gains agy cases), loom/src/commands/status/web/model_tests.rs (fixture_status gains the
      agy reading the fixtures carry), loom/src/tokens/quota_points_tests.rs (the quota_inputs loop
      covers agy), loom/src/quota/poller_tests.rs and loom/src/quota/history_store_tests.rs (agy
      and three-provider cases added), loom/src/orchestrator/signals/tests_model_budget.rs (an agy
      cache case added), web/src/components/quota-meters.test.tsx (the fixture now has three
      groups: six gauges), web/src/api/schema.test.ts (agy cases added) and
      web/src/plan/help/topics.test.tsx (one agy assertion added); the fixtures
      web/src/api/fixtures/snapshot.json and plan-stats-snapshot.json gain status.quota.agy. Paste
      this line into every reviewer prompt.

      GATE: after the last web/src edit and before the final review round, rebuild the bundle
      (cd web && bun run build) and leave web/dist in the tree; the gate's build criterion
      builds into a temporary directory and writes nothing into web/dist. Run loom check
      agy-quota once beside the final review round; fix failures and re-check with --criterion
      <n>. The footer and TUI line at three widths are the operator's step 22 under "After the
      Run"; no worker or reviewer runs a visual check.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too;
      NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Polls agy quota beside Claude and Codex, shows it in the TUI and web meters when
      agy is signed in, and routes work away from agy, or toward it, in the stage
      signal's Model Budget section.
    dependencies:
    - agy-lane-guidance
    - agy-reviewer-backends
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib quota::'
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib tokens::quota_points
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib tokens::model
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib global_stats
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        orchestrator::signals::format::budget
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        orchestrator::signals::budget_contract_tests
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        orchestrator::signals::tests_model_budget
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        commands::status::ui::tui::ledger
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::usage::quota
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
      timeout_secs: 1200
    - command: >-
        cd web && bun run typecheck && bun run lint && bun run format:check &&
        bun run test src/components/quota-meters.test.tsx
        src/components/quota-meters-agy.contract.test.tsx src/api/schema.test.ts
        src/lib/quota.test.ts src/routes/shell.test.tsx src/components/help-dialog.test.tsx
        src/plan/shell-footer.contracts.test.tsx src/plan/summaries/contracts.test.tsx
        src/plan/help/topics.test.tsx src/api/plan-stats-fixture.test.ts src/lib/tokens.test.ts
        src/token-flow.contracts.test.tsx
      timeout_secs: 900
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/agy-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
        node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist
      timeout_secs: 900
    - rg -qF 'Agy quota is under pressure' loom/src/orchestrator/signals/format/budget.rs
    - rg -qF 'Claude, Codex and Agy quota' README.md
    - rg -qF 'fn shutdown_during_a_blocked_agy_read_joins_within_the_budget' loom/src/quota/poller_tests.rs
    - rg -qF 'fn claude_pressure_with_fresh_agy_gives_one_routing_decision' loom/src/orchestrator/signals/format/budget_tests.rs
    - rg -qF 'fn settle_usage_treats_a_stop_as_no_reading' loom/src/quota/agy_tests.rs
    setup: []
    files:
    - loom/src/quota/agy.rs
    - loom/src/quota/agy_tests.rs
    - loom/src/quota/agy_contract_tests.rs
    - loom/src/quota/model.rs
    - loom/src/quota/model_tests.rs
    - loom/src/quota/mod.rs
    - loom/src/quota/poller.rs
    - loom/src/quota/poller_tests.rs
    - loom/src/quota/history.rs
    - loom/src/quota/history_store.rs
    - loom/src/quota/history_store_tests.rs
    - loom/src/tokens/model.rs
    - loom/src/tokens/quota_points.rs
    - loom/src/tokens/quota_points_tests.rs
    - loom/src/tokens/quota_points/**
    - loom/src/tokens/pass_memo.rs
    - loom/src/global_stats/quota.rs
    - loom/src/global_stats/quota/**
    - loom/src/orchestrator/signals/format/budget.rs
    - loom/src/orchestrator/signals/format/budget/**
    - loom/src/orchestrator/signals/format/budget_tests.rs
    - loom/src/orchestrator/signals/budget_contract_tests.rs
    - loom/src/orchestrator/signals/tests_model_budget.rs
    - loom/src/commands/status/ui/tui/ledger/quota.rs
    - loom/src/commands/status/ui/tui/ledger/quota/**
    - loom/src/commands/status/ui/tui/ledger/quota_tests.rs
    - loom/src/commands/status/ui/tui/ledger/header.rs
    - loom/src/commands/status/ui/tui/ledger/tests_tokens.rs
    - loom/src/commands/status/ui/tui/ledger/tests_tokens_contracts.rs
    - loom/src/commands/status/web/model_tests.rs
    - web/src/api/schema.ts
    - web/src/api/schema.test.ts
    - web/src/api/token-schema.ts
    - web/src/lib/quota.ts
    - web/src/lib/quota.test.ts
    - web/src/components/quota-meters.tsx
    - web/src/components/quota-meters.test.tsx
    - web/src/components/quota-meters-agy.contract.test.tsx
    - web/src/api/fixtures/snapshot.json
    - web/src/api/fixtures/plan-stats-snapshot.json
    - web/src/plan/help/topics.ts
    - web/src/plan/help/topics.test.tsx
    - web/dist/**
    - README.md
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/quota/agy.rs
    - loom/src/quota/agy_tests.rs
    - loom/src/quota/agy_contract_tests.rs
    - loom/src/orchestrator/signals/format/budget/contract_tests.rs
    - loom/src/commands/status/ui/tui/ledger/quota.rs
    - loom/src/commands/status/ui/tui/ledger/quota/contract_tests.rs
    - loom/src/tokens/quota_points/contract_tests.rs
    - loom/src/global_stats/quota/contract_tests.rs
    - web/src/components/quota-meters.tsx
    - web/src/components/quota-meters-agy.contract.test.tsx
    wiring:
    - source: loom/src/quota/poller.rs
      pattern: 'agy::poll_once'
      literal: true
      description: the daemon quota poller reads agy quota through the agy quota module
    - source: loom/src/tokens/quota_points.rs
      pattern: 'QuotaProvider::Agy'
      literal: true
      description: the time-left estimate covers the agy reading
    - source: loom/src/commands/status/ui/tui/ledger/quota.rs
      pattern: 'QuotaProvider::Agy'
      literal: true
      description: the TUI quota line draws the agy group and its time left
    - source: loom/src/global_stats/quota.rs
      pattern: '"agy"'
      literal: true
      description: the statistics quota series reads the agy history
    reachable:
    - symbol: poll_agy
      from: start_server_threads
      description: the daemon's quota poller thread polls agy
    before_stage:
    - command: rg -qF 'Agy quota' loom/src/orchestrator/signals/format/budget.rs
      exit_code: 1
      description: the Model Budget section has no agy routing before the stage
    after_stage:
    - command: rg -qF '; 2]' loom/src/quota/history_store.rs
      exit_code: 1
      description: no fixed two-provider array is left in the quota history store
    - command: rg -qF '[&str; 2] = ["claude", "codex"]' loom/src/global_stats/quota.rs
      exit_code: 1
      description: the statistics quota reader no longer lists two providers only
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    - loom-typescript
    - loom-react
    - loom-frontend-design
    contracts:
    - id: agy-buckets-matched-by-id
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        parse_usage over the real sample in PUBLIC SURFACE, whose first group holds 3p-weekly
        (0.5, reset 2026-12-19T07:10:03Z) and 3p-5h (1, no reset) and whose second holds
        gemini-weekly and gemini-5h, at NOW; checks Ok with exactly two windows, five-hour first
        with used_percent 4.3170154094696 and resets_at 1_797_636_254, seven-day with used_percent
        1.19895339012146 and resets_at 1_798_223_054 (percents within 1e-9), observed_at NOW,
        plan None, error None
      rejects: >-
        a parser that classifies buckets by their window field or takes the first 5h and weekly
        buckets it meets, which reads the 3p buckets (0% and 50%) as the agy quota
    - id: agy-full-bucket-has-no-reset
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        parse_usage over a SUCCESS object whose only group holds gemini-5h with
        remaining_fraction the integer 1 and no reset_time, and gemini-weekly with
        remaining_fraction 0.25 and reset_time "not a time"; checks Ok, five-hour used_percent 0.0
        with resets_at None, seven-day used_percent 75.0 with resets_at None
      rejects: >-
        a parser that drops an integer fraction or fails the whole poll on a missing or malformed
        reset time
    - id: agy-error-output-fails-the-poll
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        parse_usage over {"status":"ERROR","response":"quota service unavailable"}, over the text
        "not json", and over {"status":"SUCCESS","command":{"name":"usage","data":{}}}; checks each
        returns Err
      rejects: >-
        a parser that turns a failed agy call into an empty successful reading, which would record
        a success, clear the meters and reset the backoff
    - id: agy-poll-writes-cache-and-history
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        in a temporary work root, poller::apply_agy_poll(root, &mut ProviderState::new(),
        Some(Ok(reading))) with a reading of one five-hour window observed a few seconds before
        the real now; checks read_snapshot(root).agy is Some and read_history(root, "agy", 0,
        None).points has one point; then apply_agy_poll with None; checks
        read_snapshot(root).agy is None
      rejects: >-
        a poll that never writes the agy cache or its history, or that keeps showing a reading
        after the agy lane went away
    - id: agy-history-is-kept
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        in a temporary work root, record_successful_observation for claude, then codex, then agy,
        each with one five-hour window and observed_at 30, 20 and 10 seconds before the real now;
        checks read_history(work_root, p, 0, None).points.len() is 1 for each of claude, codex and
        agy, and that quota/history/agy.jsonl exists
      rejects: >-
        a history store whose provider list names agy while its loaders and bounds keep fixed
        two-element arrays (agy never loaded, or an index panic), or one that refuses agy as an
        unknown provider
    - id: agy-snapshot-key-is-optional
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        serde_json::from_str::<QuotaSnapshot>(r#"{"claude":null,"codex":null}"#) gives agy None;
        serde_json::to_value(QuotaSnapshot::default()) is an object with exactly the keys claude and
        codex; then write_provider(work_root, "agy", reading) and read_snapshot(work_root).agy is
        Some with that reading's observed_at
      rejects: >-
        a required agy field that fails every older cache and fixture, an agy null written into
        frames that carry no agy reading (it changes pinned fixtures), or a read_snapshot that never
        reads agy.json
    - id: agy-stop-publishes-nothing
      file: loom/src/quota/agy_contract_tests.rs
      scenario: >-
        in a temporary work root holding quota/agy.json (write_provider, one five-hour window
        observed a few seconds before the real now) and one history row, poller::poll_agy_with(root,
        &mut ProviderState::new(), &shutdown, lane, read) runs on a thread, where lane is a fn
        returning AgyLane::Native and read is a fn that loops with 10 ms sleeps until its shutdown
        argument is set and then returns Ok(None); after 100 ms the thread has not finished; the
        test sets the flag; checks the thread returns within 5 s, the bytes of quota/agy.json are
        unchanged and read_history(root, "agy", 0, None).points still has one point; a second call
        whose read fn stores true into its shutdown argument and returns Err("agy exited") leaves the
        agy.json bytes unchanged
      rejects: >-
        a poller that keeps blocking past the daemon's 5 s join after the stop flag is set, that
        records a provider failure or rewrites the cached reading because the agy call was stopped,
        or that never hands its shutdown flag to the agy call
    - id: agy-absent-keeps-routing
      file: loom/src/orchestrator/signals/format/budget/contract_tests.rs
      scenario: >-
        format_model_budget_section at NOW for claude five-hour and codex seven-day readings
        (resets_at None) at (80, 80), (80, 40), (40, 80) and (40, 40) percent, first with agy None
        and then with an agy reading at 90% observed NOW - 900 (stale); checks each section equals
        "## Model Budget\n\nClaude: 5h <c>% used.\nCodex: 7d <x>% used." followed, for a
        pressured case, by "\n" and the routing constant used today (BOTH_ROUTING, CLAUDE_ROUTING,
        CODEX_ROUTING) written out in the test, and nothing more
      rejects: >-
        a change that rewords the three existing routing lines, adds text when agy has no fresh
        reading, or counts a stale agy reading
    - id: agy-pressure-routes-away
      file: loom/src/orchestrator/signals/format/budget/contract_tests.rs
      scenario: >-
        claude 40 and codex 40 with a fresh agy five-hour reading at 80 (resets_at None); checks the
        section's last line equals AGY_ROUTING as written in PUBLIC SURFACE and the line before it
        is "Agy: 5h 80% used."; then claude None, codex None and agy at 10; checks the section is
        exactly "## Model Budget\n\nAgy: 5h 10% used."
      rejects: >-
        a section that ignores agy pressure, reuses the Codex routing text, or returns None when
        agy is the only fresh reading
    - id: claude-pressure-offers-agy
      file: loom/src/orchestrator/signals/format/budget/contract_tests.rs
      scenario: >-
        fresh agy at 10 (resets_at None) with (claude 80, codex 40), (claude 40, codex 80) and
        (claude 80, codex 80); checks the last line of each section is exactly CLAUDE_ROUTING_AGY,
        CODEX_ROUTING_AGY and BOTH_ROUTING_AGY (all three written out in the test, as in PUBLIC
        SURFACE), that the section holds exactly one line starting "Routing:", and that it contains
        none of "Give every straightforward", "both providers" and "Agy quota has room"
      rejects: >-
        a section that keeps the legacy Claude line telling every straightforward piece to codex and
        then appends a second instruction offering agy, or a Claude-and-Codex line that says "both
        providers" while agy is the healthy third
    - id: agy-multi-pressure-names-providers
      file: loom/src/orchestrator/signals/format/budget/contract_tests.rs
      scenario: >-
        agy at 80 with (claude 80, codex 40), (claude 40, codex 80) and (claude 80, codex 80);
        checks the last lines are "Routing: Claude and Agy quota are under pressure. Allocate as
        Rule 7 says.", "Routing: Codex and Agy quota are under pressure. Allocate as Rule 7 says."
        and "Routing: Claude, Codex and Agy quota are under pressure. Allocate as Rule 7 says."
      rejects: >-
        routing that picks one provider's line when several are pressed, or prints "both
        providers" for three
    - id: no-agy-ghost-in-tui
      file: loom/src/commands/status/ui/tui/ledger/quota/contract_tests.rs
      scenario: >-
        the PUBLIC SURFACE fixture with agy None; checks quota_line(.., &[], NOW, 120).to_string()
        equals the pinned two-provider line exactly and does not contain "agy"; then
        has_quota of a snapshot with only agy Some is true
      rejects: >-
        an agy placeholder group drawn for machines without agy, which changes every pinned quota
        line, or a footer that hides an agy-only reading
    - id: three-groups-fit-120
      file: loom/src/commands/status/ui/tui/ledger/quota/contract_tests.rs
      scenario: >-
        the same fixture with the agy reading; checks quota_line at 120 equals the pinned 102-cell
        three-provider line and its width() is at most 120, and quota_line at 90 equals the pinned
        67-cell line
      rejects: >-
        a line that keeps the bar layout and cuts the agy group off the end, or draws agy before
        codex
    - id: agy-time-left
      file: loom/src/tokens/quota_points/contract_tests.rs
      scenario: >-
        a Fixture work root with quota/history/agy.jsonl holding five-hour rows at NOW - 1530 (40%)
        and NOW - 630 (50%), both resets_at NOW + 7980, and no other provider data; checks
        quota_left(work_root, NOW) holds an entry with provider QuotaProvider::Agy, that
        quota_inputs(work_root) contains provider_path(work_root, "agy") and
        quota/history/agy.jsonl, and that serde_json::to_value(QuotaProvider::Agy) is "agy"
      rejects: >-
        a time-left pass that still lists only claude and codex, or a fingerprint that misses the
        agy files so a new agy reading never refreshes the estimate
    - id: agy-statistics-series
      file: loom/src/global_stats/quota/contract_tests.rs
      scenario: >-
        a temporary project directory with quota/history/agy.jsonl holding one five-hour row at
        1_792_000_000 (30%, resets_at 1_792_010_000) and nothing else; series(&[ProjectDir { name:
        "alpha", path }]) returns one QuotaSeries with provider "agy" and one point
      rejects: >-
        a statistics reader whose provider list leaves agy out, so the chart never shows it
    - id: web-agy-group-renders
      file: web/src/components/quota-meters-agy.contract.test.tsx
      scenario: >-
        quotaSnapshotSchema.parse of { claude: null, codex: null, agy: <the PUBLIC SURFACE agy
        reading> } rendered by QuotaMeters at nowSecs 1788523200; checks a role img named "agy 5h
        window 22% used, resets in 3h30m" and the ghost groups "Claude limits: no reading" and
        "Codex limits: no reading"; and quotaLeftSchema.parse({ provider: "agy", minutes_left: 30,
        lasts_to_reset: false }) does not throw
      rejects: >-
        a schema that strips the agy key, so the meter never appears, or a token schema that
        rejects the agy time-left entry and drops the token block
    - id: web-agy-never-ghosts
      file: web/src/components/quota-meters-agy.contract.test.tsx
      scenario: >-
        quotaSnapshotSchema.parse of { claude: <a claude reading>, codex: null } (no agy key)
        rendered by QuotaMeters; checks "Codex limits: no reading" is present and no element's
        text or accessible name contains "agy" or "Agy"
      rejects: >-
        an agy ghost group drawn for every user without agy, or a component that throws on the
        missing key
  - id: agy-accounting
    name: Count agy worker tokens in the flow, statistics, loom usage and job views
    description: |
      Count agy worker tokens wherever Codex worker tokens are counted: the live token
      flow (flow.json, dashboard, TUI), per-model and per-lane totals, the working-agents
      series, plan statistics, global statistics, loom usage and the jobs views. Read the
      plan's Overview and this stage's section (doc/plans/, by line range), then
      doc/plans/briefs/agy-support/common.md sections 3 and 4, before starting.
      Use parallel subagents and skills to maximize performance.

      UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
      The design brief is already written: it is the "Design brief" section of the w4 and w5
      briefs, identical in both. It keeps the existing design language: the lane wells and
      Identity mark of web/src/components/stage-token-lanes.tsx and .css, the vendor marks of
      web/src/components/provider-mark.tsx, the --series-* and --stat-* tokens of
      web/src/index.css, the statistics kind chips of
      web/src/components/statistics/statistics-insights.css, and Theme::dimmed with the bar
      glyphs of the TUI tokens pane. It adds one letter mark, one lane colour per surface
      and no component or dependency. The stage dialog's Tokens section and the statistics
      page at 360, 768 and 1280 px are the operator's step 25 under "After the Run"; no
      worker or reviewer runs a visual check.

      PUBLIC SURFACE (the contract session writes against these; crate-internal unless said
      otherwise; Provider below is crate::native_worker::model::Provider { Codex, Agy } from
      agy-worker-lane, wire "codex" | "agy"):
      - loom/src/tokens/model.rs: enum AgentKind { Main, Subagent, Codex, Agy } (serde
        kebab-case, Agy is "agy"). struct WorkingCounts { main: Vec<u32>, subagent: Vec<u32>,
        codex: Vec<u32>, agy: Vec<u32> } (agy is new, same length as main).
      - loom/src/tokens/accumulate.rs (ingest_agy) calls the parser as the qualified path
        agy_line::parse_line(line), with no use import of parse_line.
      - loom/src/tokens/agy_line.rs (new, pub(crate) mod agy_line in tokens/mod.rs):
        pub(crate) enum AgyLine { Usage { timestamp: i64, model: String, effort: String,
        usage: TokenUsage }, Other, Unreadable } and pub(crate) fn parse_line(line: &str) ->
        AgyLine. A line that parses as crate::native_worker::model::EventRecord holding
        NativeEvent::Usage gives Usage with timestamp = record.at as unix seconds, model and
        effort as the event names them, and usage TokenUsage { input: event.input,
        cache_write: event.cache_write, cache_read: event.cache_read, output: event.output }
        (thought is inside output and is not added). Any other parsed record is Other. A
        line that does not parse is Unreadable when it contains the text "kind":"usage",
        else Other. Fixture pattern for an event line: serde_json::to_string of an
        EventRecord { seq, at, event }, as EventLog::append writes it
        (loom/src/native_worker/store.rs:258).
      - loom/src/tokens/discover_agy.rs (new, mod discover_agy in tokens/mod.rs):
        pub(super) fn agy_source(stage_id: &str, job: &crate::native_worker::index::NativeJob,
        work_root: &Path) -> Option<Source>. Some only for job.provider == Provider::Agy with
        thread_id Some(session) where crate::agent_state::is_safe_id(session); key
        "agy-<session>", kind AgentKind::Agy, path the invocation's events.jsonl
        (store::invocation_dir(work_root, stage_id, invocation_id) joined with
        "events.jsonl"), unit Some(NativeUnit { unit_id, model, effort }) from the job.
        discover() reads each stage's native records once (index::load_stage) and takes
        Codex threads from index::threads_in and agy sources from index::jobs_in.
        Tracker fixture pattern: crate::tokens::tests_fixture::Fixture (new, scan(now),
        stage, agents_of) as used in loom/src/tokens/discover_native_tests.rs:13-53; an
        invocation is created as loom/src/native_worker/testkit/seed.rs:8-33 does, with the
        manifest field provider: Provider::Agy, and events are appended with
        EventLog::open(&dir).append(NativeEvent::ThreadStarted { thread_id }) and
        append(NativeEvent::Usage { turn_id, model, effort, input, cache_read, cache_write,
        output, thought }).
      - loom/src/tokens/plan_totals.rs: pub const AGY_LANE: &str = "agy"; lane(AgentKind::Agy)
        is AGY_LANE. loom/src/tokens/checkpoint.rs: CHECKPOINT_VERSION = 8.
      - loom/src/native_worker/index_jobs.rs: pub struct NativeUsage { pub unit_id: String,
        pub invocation_id: String, pub workspace_root: PathBuf, pub seq: u64, pub at:
        DateTime<Utc>, pub turn_id: String, pub model: String, pub effort: String, pub input:
        u64, pub cache_read: u64, pub cache_write: u64, pub output: u64, pub thought: u64 }
        and pub fn usage_in(records: &StageRecords) -> Vec<NativeUsage>: every Usage event of
        every invocation whose manifest provider is Provider::Agy, ordered by at, then
        invocation_id, then seq; re-exported from native_worker::index beside jobs_in.
        index::threads_in yields Codex units only.
      - loom/src/status/data/codex_jobs.rs: struct CodexJob gains pub provider: Provider as
        its first field, copied from NativeJob.provider; the wire key stays codex_jobs.
      - loom/src/commands/usage/provider_types.rs: enum Provider { Claude, Codex, Agy } (wire
        "agy", name() "agy"); enum SourceKind gains AgyNative (wire "agy-native").
        loom/src/commands/usage/args.rs: ProviderSelection { Claude, Codex, Agy, All }; All
        includes Agy, and includes() gains the arm (Self::Agy, Provider::Agy).
      - loom/src/commands/usage/native_threads.rs: pub(super) struct StageUsage {
        pub(super) stage_id: String, pub(super) row: crate::native_worker::index::NativeUsage
        }; NativeThreads gains pub(super) agy_usage: Vec<StageUsage>, filled in load from
        index::usage_in per stage.
      - loom/src/commands/usage/agy_provider.rs (new, mod agy_provider in usage/mod.rs):
        pub(super) fn normalize(threads: &NativeThreads, range: &TimeRange, selected_stages:
        Option<&HashSet<String>>) -> (Vec<NormalizedEvent>, ProviderDiagnostics). One row per
        NativeUsage inside range and inside selected_stages when given: provider Agy,
        source_kind AgyNative, request_id Some("<invocation_id>:<turn_id>"), source_ordinal
        seq, model (or "unknown" when empty), project
        provider_normalization::project_basename(Some(&workspace_root)), attribution { scope: "main", role:
        Some("agy"), stage_id: Some(stage), loom_session_id: None, stage_state: Known },
        tokens: input_tokens = input + cache_read + cache_write, fresh_input_tokens = input,
        cache_read_input_tokens = cache_read, cache_creation_input_tokens = cache_write,
        output_tokens = output, thinking_output_tokens = thought (None and
        invalid_thinking_rows + 1 when thought > output), resident_input_tokens =
        input_tokens, total_tokens = input_tokens + output, the 5m and 1h cache writes None;
        all sums saturating. Diagnostics: missing_roots 1 when the native root is absent.
        TimeRange: crate::commands::usage::time_range::TimeRange::parse(since, until, now).
        Fixture pattern for a native root: the invocation seeding above, under a TempDir
        work root, then NativeThreads::load(Some(root)). provider.rs ProviderEventInput
        gains pub(crate) agy_rows: Vec<NormalizedEvent> and pub(crate) agy_diagnostics:
        ProviderDiagnostics, filled in mod.rs normalize_usage.
      - loom/src/plan_stats/record.rs: SCHEMA_VERSION = 2; struct WorkingStats { start,
        bucket_secs, main, subagent, codex, agy: Vec<u32> }. publish(record, home) and
        scan_archive(home, limit) -> ArchiveScan keep their signatures; a record whose model
        lane is "agy" and whose working series carries an agy column is kept whole. Fixture
        pattern: record() in loom/src/plan_stats/contract_tests.rs:35-60 (with schema_version
        SCHEMA_VERSION) and a TempDir home.
      - loom/src/global_stats/wire.rs: struct WorkingCells gains agy: Vec<u32>; the wire
        schema_version stays 1.
      - loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs: pub(super) fn job_of<'a>(agent:
        &AgentFlow, jobs: &'a [CodexJob]) -> Option<&'a CodexJob> keeps its signature and
        joins a Codex agent ("codex-" prefix) only to a job with provider Codex and an agy
        agent ("agy-" prefix) only to a job with provider Agy, on the agent id being a
        prefix of "<prefix><thread_id>". Fixture pattern: job() and the AgentFlow literal in
        loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs:15-45.
      - web/src/api/token-schema.ts (exported): laneSchema = z.enum(["claude", "codex",
        "agy"]) and type Lane; agentFlow kind enum gains "agy"; working and working archive
        gain agy; codexJobSchema gains provider z.enum(["codex", "agy"]) and phase "queued".
        web/src/lib/tokens.ts: type Provider = "claude" | "openai" | "agy"; laneProvider maps
        kind agy to "agy". web/src/lib/codex-jobs.ts: jobStatus returns { text: "queued",
        tone: "dimmed" } for phase queued with no outcome. web/src/components/provider-mark.tsx
        names the agy mark "Agy".
      - web/src/components/stage-token-lanes.tsx: an agy lane li carries
        data-provider="agy" and data-agent-id; an agy job no lane reads is a row with
        data-testid "codex-job-row", data-provider "agy", its unit_id followed by the chip
        "agy" where a Codex row has the chip "codex", text
        "<model>/<effort> · no session" when thread_id is null and "· awaiting usage" when no
        agent matches. Render pattern: renderTokens(stageId, mutate) in
        web/src/components/unmatched-codex-job.contract.test.tsx:13-24 over the snapshot
        fixture, with an agy agent and agy jobs added to stage server by the mutate function.
      - web/src/lib/statistics/concurrency.ts: AgentSplit { main, subagent, codex, agy };
        concurrencyOf(input: ConcurrencyInput) with lane "agy" counts agy cells only.
        Fixture pattern: web/src/lib/statistics/concurrency.test.ts:20-58 with the digest
        helper of web/src/lib/statistics/test-data.ts: withWorking(digest, start, main,
        subagent?, codex?, agy?) gains agy as its last optional parameter, defaulting to
        zeros of main's length like subagent and codex.
      Contract files hold only contract tests; write any helper they need inside the file.
      The owning worker adds the #[cfg(test)] mod line for a new Rust contract file if the
      contract session did not.

      WORKERS: the table in the plan's agy-accounting section is authoritative. Territories
      are DISJOINT. Workers NEVER spawn subagents. Spawn all five BY AGENT TYPE in ONE
      message, each with the fixed prompt plus "Your brief: <path>. Read it in full before
      anything else.": w1, w3 and w5 as loom-software-engineer (sonnet), w2 and w4 as
      loom-software-developer (haiku, effort high). Briefs are in
      doc/plans/briefs/agy-support/agy-accounting/: w1-tracker-and-jobs.md,
      w2-statistics-and-fixtures.md, w3-usage-provider.md, w4-tui-ledger.md,
      w5-web-dashboard.md. Name the frozen contract files read-only in every prompt. The
      crate compiles only once w1, w2 and w4 have added their match arms and literal fields;
      a worker that meets a compile error in a file it does not own reruns later and
      reports it if it outlasts its own work. This stage starts no codex or agy unit and
      needs no opus worker; a worker that fails clear acceptance moves up one tier with its
      evidence. Route a review round's fixes to one loom-software-engineer, or one
      loom-software-developer when every finding is mechanical.

      INVARIANTS: each agy Usage event is counted once in the flow, in plan totals and in
      loom usage, also when the tracker restarts a journal that was truncated by repair;
      thought tokens are counted once (inside output); a journal line that is not a usage
      event is never counted as unreadable; an agy agent row appears only after its session
      id is recorded; a Codex agent is never joined to an agy job or the reverse; no lane
      filter, label or colour treats agy as Codex; Codex output, labels and wire stay
      byte-identical where a test pins them.

      INTEGRITY: expected TI-edit events, each because a struct, enum or version this stage
      widens is built or pinned there and the test still asserts its rule in full:
      loom/src/tokens/model_tests.rs (AgentKind wire list gains agy),
      loom/src/tokens/checkpoint_tests.rs, loom/src/tokens/working_tests.rs,
      loom/src/status/data/sanitize_token_flow_tests.rs, loom/src/status/data/codex_jobs_tests.rs,
      loom/src/plan_stats/tests_working.rs (its expected JSON gains the agy column),
      loom/src/global_stats/working_tests.rs and loom/src/global_stats/tests.rs (working
      literals gain agy, including the two near its lines 327 and 374; record() writes
      SCHEMA_VERSION and plans_are_newest_first_by_end_and_refusals_are_classified now expects
      unsupported 2, oversize 1 and unreadable 3),
      loom/src/plan_stats/tests.rs (unknown_keys_and_other_schema_versions_are_refused: rewritten over
      SCHEMA_VERSION; the previous format 1 and SCHEMA_VERSION + 1 are refused for their version,
      an unknown key at the current version for the key),
      loom/tests/token_flow_contracts.rs (its working literal gains "agy": [0]),
      loom/src/commands/usage/quota_history_tests.rs (its ProviderEventInput literal gains agy_rows
      and agy_diagnostics, and unavailable_history_is_explicit_for_each_selected_provider expects
      the three histories claude, codex, agy in order),
      loom/src/commands/usage/sections/attribution/tests.rs, loom/src/commands/usage/usage_tests.rs
      and the test module of loom/src/commands/usage/provider.rs (their ProviderEventInput
      literals gain agy_rows and agy_diagnostics), loom/src/commands/usage/comparison_rules_tests.rs
      and loom/src/commands/usage/run_evidence_provenance_tests.rs (three-provider and
      malformed-vector tests added; the vectors.len() > 2 cap is deleted from
      comparison_validation.rs), web/src/components/agents-panel.test.tsx (every working
      literal gains agy; the split, the aria summary and the rect count cover four kinds, and two
      tests exercise a nonzero Agy count),
      loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs (CodexJob gains provider),
      loom/src/commands/status/web/model_tests_tokens.rs, model_tests_codex.rs,
      model_tests_plan_stats.rs (fixture builders gain provider, the agy column and schema
      version 2), the frozen contracts loom/src/plan_stats/contract_tests.rs,
      loom/src/global_stats/contract_tests.rs, loom/src/commands/status/web/statistics_contract_tests.rs,
      loom/src/commands/status/web/tests/statistics.rs and
      web/src/components/plan-overview/plan-overview.contract.test.tsx (each writes a
      plan-stats record with schema_version 1; only that literal changes, to 2),
      web/src/components/plan-overview/plan-stats-schema.test.ts (pins version 2 and
      rejects 1), web/src/components/plan-overview/sample-record.ts, the three JSON fixtures
      under web/src/api/fixtures/ (provider on jobs, agy columns, plan-stats version 2), and
      web/src/lib/statistics/test-data.ts. Paste this line into every reviewer prompt.

      GATE: after the last web/src edit and before the final review round, w5 or the main
      agent rebuilds the bundle (cd web && bun run build) and leaves web/dist in the tree;
      the gate's build criterion builds into a temporary directory and writes nothing into
      web/dist. Run loom check agy-accounting once beside the final review round; fix
      failures and re-check with --criterion <n>.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Counts agy worker tokens in the live token flow, the TUI and web dashboards, plan
      and global statistics and loom usage --provider agy, and labels agy jobs and lanes
      by their own provider.
    dependencies:
    - agy-quota
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: 'cargo test --manifest-path loom/Cargo.toml --lib tokens::'
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib native_worker::index
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib status::data
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib plan_stats
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib global_stats
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::usage
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        commands::status::web::feed_split
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        commands::status::web::statistics
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        commands::status::web::tests::statistics
      timeout_secs: 1200
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        commands::status::ui::tui::ledger
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test token_flow_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test usage_accounting_contracts
      timeout_secs: 1800
    - command: >-
        rg -qF 'fn agy_worker_journal_reaches_loom_usage_json' loom/tests/usage_accounting_contracts.rs &&
        rg -qF 'fn write_agy_worker' loom/tests/usage_accounting_contracts/support.rs
    - command: >-
        rg -qF 'fn three_provider_run_has_no_invalid_token_vector' loom/src/commands/usage/comparison_rules_tests.rs &&
        rg -qF 'fn malformed_agy_vector_is_still_invalid' loom/src/commands/usage/comparison_rules_tests.rs &&
        rg -qF 'fn vector_for_an_unassigned_provider_is_a_mismatch' loom/src/commands/usage/comparison_rules_tests.rs &&
        rg -qF 'fn three_provider_rows_sum_and_compare' loom/src/commands/usage/run_evidence_provenance_tests.rs &&
        ! rg -qF 'vectors.len() > 2' loom/src/commands/usage/comparison_validation.rs
    - command: >-
        rg -qF 'fn agy_selection_has_only_the_agy_history' loom/src/commands/usage/quota_history_tests.rs &&
        rg -qF 'fn agy_history_is_read_from_the_agy_quota_file' loom/src/commands/usage/quota_history_tests.rs &&
        ! rg -qF 'providers.len(), 2' loom/src/commands/usage/quota_history_tests.rs
    - command: >-
        rg -qF 'fn unresolved_plan_marks_agy_selection_unavailable' loom/src/commands/usage/usage_tests.rs &&
        rg -qF 'fn empty_intersection_does_not_mark_agy_unavailable' loom/src/commands/usage/usage_tests.rs &&
        rg -qF 'fn empty_stage_selection_reads_no_rows' loom/src/commands/usage/agy_provider_tests.rs
    - command: >-
        rg -qF 'SCHEMA_VERSION + 1' loom/src/plan_stats/tests.rs &&
        rg -qF 'SCHEMA_VERSION' loom/src/global_stats/tests.rs &&
        rg -qF 'In the order `claude`, `codex`, `agy`' loom/src/global_stats/wire.rs
    - rg -qF 'counts agy workers beside the other kinds' web/src/components/agents-panel.test.tsx
    - command: cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: >-
        cd web && bun run typecheck && bun run lint && bun run format:check &&
        bun run test src/api src/lib/tokens.test.ts src/lib/codex-jobs.test.ts
        src/lib/agents-working.test.ts src/lib/statistics src/components/stage-token
        src/components/agy-token-lane src/components/statistics src/components/plan-overview
        src/components/agents-panel.test.tsx src/components/unmatched-codex-job
      timeout_secs: 900
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/agy-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
        node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist
      timeout_secs: 900
    - rg -qF 'claude|codex|agy|all' README.md
    - rg -qF 'agy-native' loom/src/commands/usage/provider_types.rs
    setup: []
    files:
    - loom/src/tokens/mod.rs
    - loom/src/tokens/model.rs
    - loom/src/tokens/model_tests.rs
    - loom/src/tokens/agy_line.rs
    - loom/src/tokens/agy_line_tests.rs
    - loom/src/tokens/agy_line/**
    - loom/src/tokens/discover.rs
    - loom/src/tokens/discover_agy.rs
    - loom/src/tokens/discover_agy_tests.rs
    - loom/src/tokens/discover_agy/**
    - loom/src/tokens/accumulate.rs
    - loom/src/tokens/accumulate_tests_models.rs
    - loom/src/tokens/flow_build.rs
    - loom/src/tokens/flow_build_tests.rs
    - loom/src/tokens/plan_totals.rs
    - loom/src/tokens/plan_totals_tests.rs
    - loom/src/tokens/working.rs
    - loom/src/tokens/working_tests.rs
    - loom/src/tokens/checkpoint.rs
    - loom/src/tokens/checkpoint_tests.rs
    - loom/src/tokens/tests_fixture.rs
    - loom/src/native_worker/index.rs
    - loom/src/native_worker/index_jobs.rs
    - loom/src/native_worker/index_tests_jobs.rs
    - loom/src/status/data/codex_jobs.rs
    - loom/src/status/data/codex_jobs_tests.rs
    - loom/src/status/data/sanitize_token_flow.rs
    - loom/src/status/data/sanitize_token_flow_tests.rs
    - loom/src/plan_stats/mod.rs
    - loom/src/plan_stats/record.rs
    - loom/src/plan_stats/build.rs
    - loom/src/plan_stats/sanitize.rs
    - loom/src/plan_stats/tests_working.rs
    - loom/src/plan_stats/tests.rs
    - loom/src/plan_stats/contract_tests.rs
    - loom/src/plan_stats/agy_contract_tests.rs
    - loom/src/global_stats/wire.rs
    - loom/src/global_stats/working.rs
    - loom/src/global_stats/working_tests.rs
    - loom/src/global_stats/tests.rs
    - loom/src/global_stats/contract_tests.rs
    - loom/src/commands/status/web/model_tests_tokens.rs
    - loom/src/commands/status/web/model_tests_codex.rs
    - loom/src/commands/status/web/model_tests_plan_stats.rs
    - loom/src/commands/status/web/statistics_contract_tests.rs
    - loom/src/commands/status/web/tests/statistics.rs
    - loom/src/commands/usage/mod.rs
    - loom/src/commands/usage/args.rs
    - loom/src/commands/usage/provider_types.rs
    - loom/src/commands/usage/provider.rs
    - loom/src/commands/usage/provider_report.rs
    - loom/src/commands/usage/native_threads.rs
    - loom/src/commands/usage/native_threads_tests.rs
    - loom/src/commands/usage/agy_provider.rs
    - loom/src/commands/usage/agy_provider_tests.rs
    - loom/src/commands/usage/agy_contract_tests.rs
    - loom/src/commands/usage/comparison_token.rs
    - loom/src/commands/usage/comparison_validation.rs
    - loom/src/commands/usage/run_evidence.rs
    - loom/src/commands/usage/usage_tests.rs
    - loom/src/commands/usage/quota_history_tests.rs
    - loom/src/commands/usage/sections/attribution/tests.rs
    - loom/src/commands/usage/comparison_rules_tests.rs
    - loom/src/commands/usage/run_evidence_provenance_tests.rs
    - loom/tests/usage_accounting_contracts.rs
    - loom/tests/usage_accounting_contracts/support.rs
    - loom/tests/token_flow_contracts.rs
    - loom/src/commands/status/ui/tui/ledger/mod.rs
    - loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs
    - loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs
    - loom/src/commands/status/ui/tui/ledger/tokens_pane.rs
    - loom/src/commands/status/ui/tui/ledger/tokens_pane_tests.rs
    - loom/src/commands/status/ui/tui/ledger/tokens_agy_contract_tests.rs
    - web/src/api/token-schema.ts
    - web/src/api/schema.ts
    - web/src/api/statistics.ts
    - web/src/api/schema.test.ts
    - web/src/api/plan-stats-fixture.test.ts
    - web/src/api/statistics.test.ts
    - web/src/api/working-schema.test.ts
    - web/src/api/fixtures/snapshot.json
    - web/src/api/fixtures/plan-stats-snapshot.json
    - web/src/api/fixtures/statistics.json
    - web/src/lib/tokens.ts
    - web/src/lib/tokens.test.ts
    - web/src/lib/codex-jobs.ts
    - web/src/lib/codex-jobs.test.ts
    - web/src/lib/agents-working.ts
    - web/src/lib/agents-working.test.ts
    - web/src/lib/statistics/params.ts
    - web/src/lib/statistics/params.test.ts
    - web/src/lib/statistics/view.ts
    - web/src/lib/statistics/tokens.ts
    - web/src/lib/statistics/effort.ts
    - web/src/lib/statistics/concurrency.ts
    - web/src/lib/statistics/concurrency.test.ts
    - web/src/lib/statistics/test-data.ts
    - web/src/lib/statistics/agy-lane.contract.test.ts
    - web/src/components/provider-mark.tsx
    - web/src/components/stage-token-lanes.tsx
    - web/src/components/stage-token-lanes.css
    - web/src/components/stage-token-lanes.test.tsx
    - web/src/components/stage-tokens.tsx
    - web/src/components/stage-tokens.test.tsx
    - web/src/components/stage-token-jobs.test.tsx
    - web/src/components/agy-token-lane.contract.test.tsx
    - web/src/components/agents-panel.test.tsx
    - web/src/components/statistics/selection-line.tsx
    - web/src/components/statistics/selection-line.test.tsx
    - web/src/components/statistics/controls.tsx
    - web/src/components/statistics/controls.test.tsx
    - web/src/components/statistics/model-effort.tsx
    - web/src/components/statistics/model-effort.test.tsx
    - web/src/components/statistics/agents-math.ts
    - web/src/components/statistics/agents-math.test.ts
    - web/src/components/statistics/agents-working.tsx
    - web/src/components/statistics/agents-working.test.tsx
    - web/src/components/statistics/statistics-insights.css
    - web/src/components/plan-overview/models-table.tsx
    - web/src/components/plan-overview/sample-record.ts
    - web/src/components/plan-overview/plan-stats-schema.test.ts
    - web/src/components/plan-overview/plan-overview.contract.test.tsx
    - web/src/index.css
    - web/dist/**
    - README.md
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/tokens/agy_line.rs
    - loom/src/tokens/agy_line_tests.rs
    - loom/src/tokens/discover_agy.rs
    - loom/src/tokens/discover_agy_tests.rs
    - loom/src/native_worker/index_jobs.rs
    - loom/src/commands/usage/agy_provider.rs
    - loom/src/commands/usage/agy_provider_tests.rs
    - loom/src/plan_stats/sanitize.rs
    - web/src/api/token-schema.ts
    - web/src/components/provider-mark.tsx
    wiring:
    - source: loom/src/tokens/discover.rs
      pattern: agy_source
      description: discovery turns each agy job of a stage into a tracker source
    - source: loom/src/tokens/accumulate.rs
      pattern: 'agy_line::parse_line('
      literal: true
      description: an agy agent's journal lines are read by the agy line parser
    - source: loom/src/commands/usage/mod.rs
      pattern: agy_provider::normalize
      description: loom usage adds the agy rows when the selection includes agy
    - source: loom/src/commands/usage/mod.rs
      pattern: provider_types::Provider::Agy
      literal: true
      description: loom usage reads the agy quota history beside Claude and Codex
    - source: loom/src/commands/usage/native_threads.rs
      pattern: usage_in
      description: the native root loader collects agy usage events per stage
    - source: web/src/components/provider-mark.tsx
      pattern: 'name: "Agy"'
      description: the dashboard has an agy vendor mark
      literal: true
    before_stage:
    - command: rg -qF 'claude|codex|agy|all' README.md
      exit_code: 1
      description: the README does not list agy as a loom usage provider before the stage
    - command: "rg -qF 'pub const SCHEMA_VERSION: u32 = 1;' loom/src/plan_stats/record.rs"
      exit_code: 0
      description: plan statistics records are at schema version 1 before the stage
    - command: "rg -qF 'pub(super) const CHECKPOINT_VERSION: u32 = 7;' loom/src/tokens/checkpoint.rs"
      exit_code: 0
      description: the token checkpoint is at version 7 before the stage
    after_stage:
    - command: rg -qF 'claude|codex|agy|all' README.md
      exit_code: 0
      description: the README lists agy as a loom usage provider
    - command: "rg -qF 'pub const SCHEMA_VERSION: u32 = 2;' loom/src/plan_stats/record.rs"
      exit_code: 0
      description: plan statistics records move to schema version 2 for the agy column
    - command: "rg -qF 'pub(super) const CHECKPOINT_VERSION: u32 = 8;' loom/src/tokens/checkpoint.rs"
      exit_code: 0
      description: the token checkpoint moves to version 8 so old checkpoints rebuild
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    - loom-typescript
    - loom-react
    - loom-frontend-design
    contracts:
    - id: agy-usage-line-maps-fields
      file: loom/src/tokens/agy_line/contract_tests.rs
      scenario: >-
        parse_line over the JSON of an EventRecord holding NativeEvent::Usage { input: 100,
        cache_read: 400, cache_write: 30, output: 50, thought: 20, model gemini-helium,
        effort high }, over the JSON of an EventRecord holding ThreadStarted, and over a
        truncated copy of the usage line; checks the first is Usage with usage { input:
        100, cache_write: 30, cache_read: 400, output: 50 }, model gemini-helium and effort
        high, the second is Other and the third is Unreadable
      rejects: >-
        a parser that adds thought to output, folds cache reads into input, or counts every
        journal line that is not usage as unreadable
    - id: agy-worker-tokens-reach-the-flow
      file: loom/src/tokens/discover_agy/contract_tests.rs
      scenario: >-
        a Fixture with a stage session and one agy invocation (manifest provider Agy, model
        gemini-helium, effort high) whose journal holds ThreadStarted with a UUID session id
        and two Usage events of { input 100, cache_read 0, cache_write 0, output 10,
        thought 0 } each; scan at NOW, then scan again at NOW + 5 with no new events;
        checks the stage has exactly one AgentKind::Agy agent whose id starts with
        agy-<first 8 characters of the session id>, whose unit_id is the invocation's unit
        and whose total is { input: 200, output: 20 } after both scans; then
        crate::tokens::plan_tokens(&fx.work_root, {the stage id}) (the call shape of
        loom/src/tokens/working_pass_tests.rs:140); checks its models hold a row with lane
        "agy", model gemini-helium and tokens { input: 200, output: 20 }, and its working
        series has an agy column with at least one bucket above 0
      rejects: >-
        a tracker that never discovers agy invocations, treats each usage event as a
        cumulative total, reads the journal from the start again on every pass, or counts
        agy tokens in the flow but leaves them out of the plan totals or the working series
    - id: agy-session-required-for-a-lane
      file: loom/src/tokens/discover_agy/contract_tests.rs
      scenario: >-
        the same fixture with an agy invocation that has no ThreadStarted event; scan at
        NOW; checks the stage has no AgentKind::Agy agent
      rejects: >-
        a discovery that opens a source before the session starts and shows an empty agy
        row keyed by the invocation id
    - id: agy-usage-provider-rows
      file: loom/src/commands/usage/agy_contract_tests.rs
      scenario: >-
        a TempDir work root holding one agy invocation of stage s1 with ThreadStarted and
        one Usage event { turn_id p1, input 100, cache_read 400, cache_write 30, output 50,
        thought 20 }; NativeThreads::load(Some(root)) then agy_provider::normalize with the
        range TimeRange::parse("2000-01-01T00:00:00Z", None, now), now taken after the
        events are written, and no stage selection; checks one row with provider
        Agy, source_kind AgyNative, request_id <invocation id>:p1, attribution stage_id s1
        and stage_state Known, and tokens input_tokens 530, fresh_input_tokens 100,
        cache_read_input_tokens 400, cache_creation_input_tokens 30, output_tokens 50,
        thinking_output_tokens 20, total_tokens 580
      rejects: >-
        a provider that adds thought to output, leaves cache tokens out of input, or emits
        agy rows without their stage
    - id: agy-selection-includes-agy
      file: loom/src/commands/usage/agy_contract_tests.rs
      scenario: >-
        ProviderSelection::Agy.includes(Provider::Agy),
        ProviderSelection::All.includes(Provider::Agy),
        ProviderSelection::Agy.includes(Provider::Codex) and
        ProviderSelection::Codex.includes(Provider::Agy) (Provider from
        commands::usage::provider_types); checks true, true, false, false
      rejects: >-
        a selection whose includes arm never matches agy, which drops every agy row from
        loom usage --provider agy and --provider all
    - id: plan-stats-keep-the-agy-lane
      file: loom/src/plan_stats/agy_contract_tests.rs
      scenario: >-
        a record with SCHEMA_VERSION, one model row of lane agy and a working series whose
        main, subagent, codex and agy columns have three counts each (agy [0, 1, 1]) is
        published to a TempDir home and read back with scan_archive; checks the record comes
        back with the agy model row and the agy column [0, 1, 1], and unreadable is 0
      rejects: >-
        a sanitizer that drops a record or a model row whose lane is not claude or codex, or
        a series check that drops the working series because of the agy column
    - id: tui-job-joins-by-provider
      file: loom/src/commands/status/ui/tui/ledger/tokens_agy_contract_tests.rs
      scenario: >-
        jobs [a Codex job with thread 37c1f8fb-0000-4000-8000-000000000001, an agy job with
        the same thread]; job_of for an AgentKind::Agy agent with id agy-37c1f8fb and for an
        AgentKind::Codex agent with id codex-37c1f8fb; checks the agy agent gets the agy job
        and the Codex agent gets the Codex job
      rejects: >-
        a join on the thread prefix alone that gives an agy agent a Codex job's outcome or
        the reverse
    - id: agy-lane-is-its-own-provider
      file: web/src/components/agy-token-lane.contract.test.tsx
      scenario: >-
        StageTokens rendered over the snapshot fixture whose stage server gains an active
        agy agent (id agy-37c1f8fb, unit_id docs-pass, model gemini-helium, effort high), a
        running agy job of unit docs-pass with thread 37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47 and
        a queued agy job of unit docs-index with thread null; checks the lane with
        data-agent-id agy-37c1f8fb has data-provider agy and an img named Agy, and the
        codex-job-row of docs-index has data-provider agy and text containing queued and no
        session
      rejects: >-
        an agy lane drawn as an OpenAI or Claude lane, a queued job read as running, or an
        agy row worded as a Codex one
    - id: agy-lane-counts-only-agy-workers
      file: web/src/lib/statistics/agy-lane.contract.test.ts
      scenario: >-
        concurrencyOf over one plan whose working cells hold main 2, subagent 1, codex 1
        and agy 1 in every cell, with lane agy; checks peak is { main: 0, subagent: 0,
        codex: 0, agy: 1, total: 1 }
      rejects: >-
        a lane filter that treats every lane other than codex as Claude and counts the
        Claude agents under agy
  - id: integration-verify
    name: Integration Verification
    description: |
      Final verification after all stages. Verify FUNCTIONAL INTEGRATION as well as passing
      tests. NEVER Claude Code auto-memory. Keep the stage inside one session: reviewers read
      by file list (never the whole tree), and loom check integration-verify runs once.
      No stage session and no criterion can run a real agy: criteria run in a confined runner
      with no network, this session is itself sandboxed (an agy boundary cannot start inside
      it) and holds no agy login. Never run agy, loom agy login, loom agy status --live, an agy
      worker, an agy pressure review or loom ask --backend agy against the real provider here;
      those are the OPERATOR CHECKS below.
      CONTEXT: read the plan's Overview, Decisions, the stage sections and "After the run" by
      line range (doc/plans/), doc/plans/briefs/agy-support/common.md, loom memory show --all,
      doc/loom/knowledge/INDEX.md and only the relevant sections.
      UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
      The design briefs are the "Design brief" sections of
      doc/plans/briefs/agy-support/agy-reviewer-backends/w3-pressure-web.md (planner),
      doc/plans/briefs/agy-support/agy-quota/w2-budget-and-tui.md (TUI and web quota meters)
      and doc/plans/briefs/agy-support/agy-accounting/w5-web-dashboard.md (token lanes, jobs
      and statistics); quote the one for the surface a UI fix touches.
      LOGIC PROBE: before the reviewers, one logic prober over loom/src/agy/**,
      loom/src/native_worker/boundary/**, loom/src/native_worker/acp/**,
      loom/src/native_worker/supervisor/**, loom/src/tokens/agy_line.rs and
      loom/src/tokens/discover_agy.rs with this INVARIANTS line: the login home
      and every lease are never readable or writable inside a boundary on either platform, and
      the agy tree is denied to every session; an agy run home is removed
      only after its boundary is proven released, and nothing is copied back from it; a
      pre-empted prompt's answer never finishes a run; each agy usage event is counted once,
      also after the tracker restarts a truncated journal; the Codex launch, frames and texts
      are unchanged byte for byte; no surface makes any lane first, preferred or default. Its
      Probe Report goes into reviewer (2)'s brief.
      CODE REVIEW: spawn at most five parallel loom-code-reviewer subagents, each given its
      file list:
      (1) boundary and credential handling on both platforms (loom/src/agy/**,
      loom/src/native_worker/boundary/**, loom/src/native_worker/proxy/mod.rs,
      loom/src/native_worker/supervisor/teardown.rs, loom/src/commands/agy/**,
      loom/src/cli/types_agy.rs): every mount, bind and Seatbelt rule an agy launch makes and
      what a worker can read or write through it; the login home and other run directories
      unreachable, including through a read root; Codex argv order, environment keys and
      Seatbelt rule order unchanged; every RunHome open no-follow at every component, the lease written before the run
      directory and removed after it, failure after mkdir removes the run directory and the
      lease, the sweep reading nothing inside a run directory; private_root
      reclaim removes an agy root without reading it; the one-shot runner's owner thread
      enforces the deadline and the stop handle with no caller polling, reaps nothing before the
      Linux group kill and keeps its teardown order; stage and planning sessions deny both agy
      roots (sandbox/settings/policy.rs, plan_session/sandbox/reads.rs); loom agy status starts no agy outside the boundary;
      the macOS files (macos.rs, macos_spec.rs, the macOS part of environment.rs) read line by
      line against their Linux twins, since the gate only compiles them for macOS (the
      aarch64-apple-darwin clippy criterion) and no gate host runs them.
      (2) ACP machine, supervisor, admission, selectors and guards
      (loom/src/native_worker/acp/**, machine/**, protocol/**, supervisor/**,
      loom/src/native_worker/*.rs, loom/src/commands/subagents/**,
      loom/src/hooks/guard/relay/control_subagents/**, loom/src/hooks/guard/discipline/progress/**,
      loom/src/orchestrator/core/inbox_drain/worker_control.rs,
      loom/src/orchestrator/scheduling_report_agy.rs, loom-hooks/_progress-classification.sh):
      supersession by the newest prompt id only; the hand-off prompt sent only after the
      cancelled answer and matched by id; every finish settles the message book; no allow
      option ever selected; run home removed only on Quiescence::Released and on every exit
      before the spawn; admission check order, the one-provider rule over ended records,
      idempotency with the provider, capacity counting both providers; selector binding never
      falls back to the bare unit id; no row added to loom/maintainability-baseline.txt.
      (3) pressure, planner and loom ask (loom/src/pressure/**, loom/src/commands/pressure/**,
      loom/src/plan_server/pressure/**, loom/src/plan_server/wire/pressure.rs,
      loom/src/commands/ask/**, loom/src/cli/types_pressure.rs, loom/src/user_config/**,
      loom/src/fs/work_dir/config_sections/**, loom/src/commands/config/**,
      loom/src/completions/dynamic/**): every path out of a round (marker, Stop, stall,
      teardown, Ctrl-C, spawn error) ends the agy run through its PrintStop (no consumer signals a pid or group for agy, and
      the deadline needs no caller to poll); Codex children are still signalled only through verified
      identities; both reports deleted every round, at the end, on Stop and on error, the second
      delete attempted after a failed first; no agy review for a plan outside the repository; the agy
      report written only from a Success with text, by temp file and rename; every agy
      PrintRequest has writable false and no extra grants; Codex-only and Claude-only record
      and terminal lines byte-identical; loom ask token mapping (cache read inside input,
      thinking inside output).
      (4) quota and accounting (loom/src/quota/**, loom/src/tokens/**, loom/src/status/data/**,
      loom/src/plan_stats/**, loom/src/global_stats/**, loom/src/commands/usage/**,
      loom/src/native_worker/index_jobs.rs, loom/src/orchestrator/signals/format/budget.rs):
      the three old routing strings produced in exactly today's cases when agy is absent,
      stale, failed or not pressured; no fixed-size provider array left in history_store.rs;
      no agy read starts after shutdown; quota bucket matching by id only and error text only
      through inline_safe; an agy source only once ThreadStarted is recorded, each usage event
      added once; provider compared before the id prefix in every job join; every two-way lane
      site made exhaustive, each with a test that fails without the agy lane or column; loom
      usage agy vectors shaped as the Codex ones in comparison_token.rs,
      comparison_validation.rs and run_evidence.rs.
      (5) signal, doctrine, README and all web UI (loom/src/orchestrator/signals/** apart from
      format/budget.rs, CLAUDE.md.template, skills/loom-orchestration/SKILL.md,
      skills/loom-plan-writer/**, agents/loom-lead-engineer.md, README.md,
      loom/src/commands/status/ui/tui/ledger/**, web/src/**): the Codex Implementers section
      byte-identical after the native_doctrine.rs split (golden fixtures blessed before the
      refactor); the three agy section forms and their gate; no Codex-only fact in agy text;
      BLOCK_B, BLOCK_C and the template wait line in lockstep; no guidance cut to fit a
      ceiling; README names every agy flag, key and default as built and never an agy summary
      backend; no agy placeholder in any meter; the design brief's tokens unchanged; web/dist
      rebuilt after the last web/src edit. The views at three widths are the operator's steps
      22 and 25; no reviewer runs a visual check.
      Fix every finding with loom-software-engineer, or loom-software-developer when every
      finding is mechanical; every finding is fixed or disputed, never deferred.
      BUILD & TEST (zero tolerance, fix ALL warnings and errors): run loom check
      integration-verify once, only after a review round has returned with no open finding and
      every worker has returned; until then prove a fix with --criterion <n> and --static.
      SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one
      implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
      FUNCTIONAL (all of it runs in this session or reads the merged tree; no agy runs):
      - In the full-suite output, confirm these targets ran and passed: agy_cli_contracts
        (status with a marker-writing agy first on PATH never runs it, status --live without a
        login skips and never runs it, login refuses inside a stage and creates nothing),
        agy_acp_contracts, ask_contracts, pressure_pipeline_contracts, routing_guidance_contracts,
        token_flow_contracts, usage_accounting_contracts (including
        agy_worker_journal_reaches_loom_usage_json), the integration test
        subagents_dispatch_e2e (start with provider agy, the Codex ticket unchanged, message and
        cancel tickets that carry the selector's provider, a wrong prefix refused), the lib
        tests commands::pressure::dispatch_tests (4 tests) and commands::ask::dispatch_tests
        (3 tests), which run loom pressure and loom ask through crate::cli::dispatch with a fake
        launch (names: pressure_dispatch_runs_agy_and_cleans_reports,
        pressure_dispatch_flags_override_configured_agy_pair,
        pressure_dispatch_external_plan_skips_agy,
        pressure_dispatch_dry_run_lists_agy_and_both_deletes,
        ask_dispatch_agy_default_model_reaches_launch,
        ask_dispatch_agy_model_override_reaches_launch,
        ask_dispatch_agy_unknown_model_never_spawns), and the lib tests
        native_worker::boundary::codex_home_tests,
        native_worker::boundary::tests and the contract codex-launch-unchanged in
        native_worker::boundary::agy_contract_tests (the Codex launch is unchanged after every
        stage; on Linux the Codex argv rests on boundary::tests, which needs bwrap on PATH).
      - loom map --impact host_boundary_qualified lists agy_lane and spawn_print (directly or
        through one hop); loom map --impact native_backend_qualified still lists only
        codex_lane and the supervisor preflight.
      - cargo build --manifest-path loom/Cargo.toml, then
        LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/loom-control-subagents.sh: the
        relay guard pins loom subagents start --provider agy and agy: selectors to the trusted
        binary and refuses them from a subagent.
      - With LOOM_HOME set to a fresh temporary directory (d=$(mktemp -d) and LOOM_HOME="$d"
        on each command), cargo run --quiet --manifest-path loom/Cargo.toml -- pressure <this
        plan's file> --dry-run prints an "agy review skipped:" line (any reason) and no agy
        step; the same with --agy-model gemini-4-carbon --agy-effort xhigh exits non-zero
        with an error naming the effort xhigh and the model gemini-4-carbon (a dry run that
        prints steps instead is a finding).
      - With the same LOOM_HOME, cargo run ... -- config set pressure.agy_effort max is
        refused; cargo run ... -- config lists pressure.agy_model with default
        gemini-4-carbon. The operator's own config is never written.
      - rg -n -i 'preferred|default lane|first = ' over CLAUDE.md.template,
        skills/loom-orchestration/SKILL.md, skills/loom-plan-writer, README.md, agents and
        loom/src/orchestrator/signals/format finds no line that calls a lane first, preferred
        or default.
      - git diff <plan base>..HEAD -- loom/src/orchestrator/signals/format/codex.rs
        loom/src/orchestrator/signals/format/codex_native.rs shows moved code only, and
        codex_golden_tests ran in the suite output.
      - README's pressure, ask and config text matches the built CLI: --agy-model,
        --agy-effort, pressure.agy_model (default gemini-4-carbon), pressure.agy_effort
        (default high), loom ask --backend agy (default gemini-helium, --model overridable, effort fixed
        at low, no configuration key), the report
        agy-<plan file name>, the conditions under which the agy review runs or is skipped;
        README names no plan.summary_backend = agy, plan.summary_agy_model or
        plan.summary_agy_effort (that backend is not built).
      - skills/loom-plan-writer/references/agy-implementers.md exists and the embedded skills
        directory installs it (assets::tests::skill_references ran).
      OPERATOR CHECKS: write the numbered checklist of the plan's "After the run" section, in
      its order, into one loom memory note "operator-check: ..." so knowledge-distill records
      it as unmeasured; attempt none of its steps.
      Record discoveries to loom memory for knowledge-distill, including any knowledge file the
      tree contradicts: loom memory note "stale-knowledge: ...".
    summary: >-
      Runs the full Rust and web suites on the merged tree, reviews the agy boundary, worker
      lane, reviewers, quota, accounting and doctrine, checks that every agy command and flag
      parses on the built binary, and runs the dispatch-level tests that drive agy status,
      subagents start, message and cancel, ask, pressure and usage through the real command
      path. Checks that need a signed-in agy are listed for the operator.
    dependencies:
    - agy-accounting
    parallel_group: null
    acceptance:
    - command: cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast
      timeout_secs: 3600
      stdout_contains:
      - 'status_live_skips_without_login ... ok'
      - 'start_with_provider_agy_emits_the_agy_pair ... ok'
      - 'start_codex_ticket_is_unchanged ... ok'
      - 'start_refuses_a_codex_model_under_agy ... ok'
      - 'message_and_cancel_tickets_carry_the_selector_provider ... ok'
      - 'operator_cancel_and_status_refuse_the_wrong_prefix ... ok'
      - 'pressure_dispatch_runs_agy_and_cleans_reports ... ok'
      - 'pressure_dispatch_flags_override_configured_agy_pair ... ok'
      - 'pressure_dispatch_external_plan_skips_agy ... ok'
      - 'pressure_dispatch_dry_run_lists_agy_and_both_deletes ... ok'
      - 'ask_dispatch_agy_default_model_reaches_launch ... ok'
      - 'ask_dispatch_agy_model_override_reaches_launch ... ok'
      - 'ask_dispatch_agy_unknown_model_never_spawns ... ok'
      - 'agy_worker_journal_reaches_loom_usage_json ... ok'
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - command: >-
        d="${TMPDIR:-/tmp}/loom-mac-stubs" && mkdir -p "$d" &&
        printf '#!/bin/sh\nwhile [ $# -gt 0 ]; do [ "$1" = -o ] && : > "$2"; shift; done\n' > "$d/cc" &&
        printf '#!/bin/sh\nfor a; do case $a in *.a) : > "$a";; esac; done\n' > "$d/ar" &&
        chmod +x "$d/cc" "$d/ar" &&
        CC_aarch64_apple_darwin="$d/cc" AR_aarch64_apple_darwin="$d/ar"
        CARGO_TARGET_DIR="$d/target" cargo clippy --manifest-path loom/Cargo.toml
        --target aarch64-apple-darwin --all-targets -- -D warnings
      timeout_secs: 1800
    - command: cd web && bun run check
      timeout_secs: 1200
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/agy-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
        node scripts/bundle-check.mjs && diff -r -x .source-hash "$d" dist
      timeout_secs: 1200
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- agy --help
        | rg -qF 'login'
      timeout_secs: 1800
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- agy status --help
        | rg -qF -- '--live'
      timeout_secs: 1800
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- subagents start --help
        | rg -qF 'possible values: codex, agy'
      timeout_secs: 1800
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- pressure --help
        | rg -qF -- '--agy-model'
      timeout_secs: 1800
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- ask --backend agy
        --model gemini-pro --question hello --paths README.md 2>&1
        | rg -qF 'unknown agy model'
      timeout_secs: 1800
    - command: >-
        cargo run --quiet --manifest-path loom/Cargo.toml -- usage --help
        | rg -qF 'claude, codex, agy, all'
      timeout_secs: 1800
    setup: []
    files: []
    auto_merge: null
    working_dir: '.'
    stage_type: integration-verify
    artifacts: []
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    - loom-react
    - loom-typescript
    - loom-frontend-design
  - id: knowledge-distill
    name: Knowledge Distillation
    description: |
      Curate all stage memories into permanent knowledge. NEVER Claude Code auto-memory.
      SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
      narrow.
      START with loom memory pending --group; read the plan's Overview, Decisions, "After the
      run" and the stage sections by line range, doc/plans/briefs/agy-support/common.md, and the
      knowledge sections they touch.
      CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
      replace-section <file> "<heading>" "<body>", never with loom knowledge update. A stale
      claim named below that the tree no longer holds is skipped. Leave the mistakes files as
      they are, apart from the one Prevention line named below.
      KNOWN STALE SECTIONS to rewrite to current truth (find each by its heading, state only how
      the tree works now):
      - architecture/codex-concurrency.md "Boundary and Proxy": names
        verify::criteria::bubblewrap; the bubblewrap base command is
        crate::os_confine::bwrap::base. Rewrite the section for the provider launch description
        (BoundarySpec no longer carries codex_home and codex_program; the boundary runs Codex or
        agy).
      - architecture/codex-concurrency.md "macOS Boundary (Seatbelt)": names
        verify::criteria::ancestors and seatbelt_files; the helpers are
        crate::os_confine::seatbelt::ancestors and ::files. Add the agy Seatbelt home (HOME set to
        the run directory, reads of the real ~/.gemini, ~/.config/antigravity and the loom agy
        directory denied apart from the run's own).
      - architecture/codex-concurrency.md "Admission and Ingress": claims admission does not
        require the stage to be Executing. Correction: a Start is refused unless the stage is
        Executing (loom/src/orchestrator/core/inbox_drain/worker_control.rs); Message and Cancel
        apply in every status.
      - architecture/codex-concurrency.md, every section that describes one provider
        (CODEX_MODELS, "includes codex", codex: selectors, the ledger note texts): rewrite to
        provider-neutral current truth (the provider field, per-provider lane and model checks,
        the one-provider unit rule, the Usage event, agy: selectors, mixed-provider --after),
        with the agy specifics in the new agy topics below.
      - concerns/native-codex-qualification.md "Qualification Items" item 1: "codex --version
        matches 0.169.0"; the code checks no version and the last measured version is 0.177.3
        (recorded in the same file's macOS section). "macOS Support": the line naming
        verify/criteria/confine_host.rs ancestors and seatbelt_files; those helpers live in
        os_confine::seatbelt.
      - patterns/doctrine-cross-surface.md "Doctrine Block Cross-Surface Pinning" and
        patterns/subagent-hierarchy.md "Subagent Hierarchy + Ultracode Guidance" (its item 1):
        both quote byte values of CLAUDE_MD_TEMPLATE_MAX_BYTES and
        ORCHESTRATION_SKILL_MAX_BYTES (and the first also STABLE_PREFIX_MAX_BYTES,
        STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES and the two file sizes), which
        agy-lane-guidance changes. Correction: name the constants and point at
        loom/src/orchestrator/signals/tests_size.rs; quote no numbers. The same subagent-hierarchy
        section's "Ultracode fan-out is Claude-only" bullet names native Codex workers only;
        it gains agy workers started with loom subagents start --provider agy. Leave
        mistakes/review-remediation-stage-practice.md as it is.
      - architecture/signal-generation.md "Signal Sections: Semi-Stable, Dynamic, Recitation and
        EmbeddedContext": add the "## Agy Implementers" section gated on includes_agy() after the
        Codex one (three forms: unavailable, short when the Codex section is native, full),
        EmbeddedContext.agy_lane, the Ultracode sentence naming both native lanes, and the
        routing-line bullet speaking of native lanes.
      - architecture/remote-control.md "`loom pressure` Command (Plan Pressure-Testing Driver)":
        claims Codex output goes to $TMPDIR/loom-pressure-codex-<pid>.log; the tree writes
        <repo>/.loom/work/pressure/codex-<pid>.log (loom/src/commands/pressure/paths.rs,
        codex_log_path). Also rewrite it to the two-reviewer pipeline: agy-<plan file name>
        beside the plan, /address gated on either review holding text, both reports deleted
        every round, --agy-model and --agy-effort.
      - mistakes/subagent-orchestration.md, the entry on loom pressure codex "never starts": its
        Prevention line says to read /tmp/loom-pressure-codex-*.log; that path no longer exists.
        Correct the Prevention line to <repo>/.loom/work/pressure/codex-<pid>.log.
      - architecture/planning-document-model.md "One Pipeline, Two Drivers" (and "The Codex Half"
        where it names Codex as the only second reviewer): Step::Pressure covers Claude, Codex
        and agy; the agy report and its deletion rules.
      - architecture/web-dashboard.md "Fixture contract": says model_tests.rs pins
        statuses.json. The tree: fixture_matches_serde_output pins snapshot.json,
        statuses_fixture_matches_stage_status pins statuses.json, and plan-stats-snapshot.json
        is pinned through with_report() in model_tests_plan_stats.rs.
      - architecture/usage-evidence.md "Cache files", "Cadence and backoff", "Renderers" and
        "Sources": three providers; agy.json exists only when agy is signed in for loom; one
        poller thread reads all three; agy draws no placeholder; the agy source is agy usage
        --json read inside the boundary.
      - concerns/token-accounting-and-proof-defects.md, the "### Structure" subsection of "Token
        Flow Gaps": drop the remark that tokens/accumulate_tests.rs sits at 399 of 400 lines
        (test files have no size cap); the "### Measurement Limits" subsection: its first
        bullet gains that agy workers likewise need a recorded session id before they are
        counted. loom knowledge replace-section matches a heading at any level from ## to ######,
        so name each subsection by its own heading.
      - architecture/signal-generation.md "Model Budget Section": three providers (Claude, Codex,
        Agy); the agy routing rules (AGY_ROUTING when agy alone is pressed, the joint lines
        when agy is pressed with others, CLAUDE_ROUTING_AGY, CODEX_ROUTING_AGY and
        BOTH_ROUTING_AGY replacing the legacy line when agy is fresh and not pressed);
        its Tests bullet claims no test pins that knowledge and contract signals omit the
        section, and knowledge_and_contract_signals_never_carry_the_budget in
        orchestrator/signals/tests_model_budget.rs pins it. Its "## Ultracode Mode" bullet in
        "Signal Sections: Semi-Stable, Dynamic, Recitation and EmbeddedContext" quotes the
        Codex-only sentence; rewrite it to the sentence naming both native lanes.
      - architecture/usage-evidence.md "Model Budget consumers": the section reads three
        providers from the snapshot, agy included.
      - architecture/token-accounting-and-receipts.md "Provider Ledger (`loom usage`)":
        "Provider is Claude or Codex". Correction: Claude, Codex or agy; agy rows come from the
        project's native-worker journals (source kind agy-native) with direct stage attribution;
        receipts stay Claude and Codex.
      - architecture/global-statistics.md "Agents Working Series": main, subagent, codex and agy
        counts per bucket. "Wire Contract and Frozen Fixture": PlanStatsRecord is schema 2; the
        global wire stays 1.
      NEW TOPICS (loom knowledge update <category>/<slug>, then loom knowledge annotate with the
      blurb, and a 2-4 line summary plus link in architecture.md or concerns.md):
      - architecture/agy-worker-lane, blurb "agy native workers: ACP machine, supervisor, run
        home lifecycle, selectors".
      - architecture/agy-boundary, blurb "agy login and run homes, boundary launch, exposure on Linux
        and macOS".
      - architecture/agy-quota-and-accounting, blurb "agy quota reads, Model Budget routing, usage
        events, token flow and statistics".
      - concerns/native-agy-qualification, blurb "Unmeasured agy behaviour, exposure facts and the
        operator checklist", for the concerns below and the operator-check memory.
      CONCERNS to record (each as current truth with its revisit condition):
      - No agy summary backend: summary seal locks a file inside the planning runtime directory
        and writes the repository summaries directory, and the boundary grants whole writable
        directories only. Revisit when the boundary can grant a single file or the lock moves
        outside the runtime directory. Record it as a decision too.
      - One-shot agy runs (pressure reviews, loom ask, quota reads, loom agy status --live) are
        not counted in the token flow, plan statistics or loom usage, as Codex one-shot runs are
        not.
      - macOS agy support is unmeasured until an operator runs the checks: the Seatbelt home,
        HOME remapping, file-token login inside the profile and agy workers; the macOS boundary
        files are never compiled on a Linux gate host.
      - Whether a copied file token authenticates a fresh state directory, and whether Google
        rotates refresh tokens on use, is unmeasured until the operator checks run. A refresh
        inside a run lands in the run's copy only and is discarded; with rotation, the login
        home's token may stop working and the operator signs in again.
      - agy sizing figures in the doctrine (4 to 6 file-sized changes on neon, 12 on helium) are
        borrowed from Codex. Revisit when agy jobs have been measured.
      - Plan records archived before the plan-statistics schema change are rejected by the
        statistics view (no migration, by project rule); the token checkpoint bump makes the
        first tracker pass after the upgrade a full rescan.
      - Exposure facts: the token copy and its refreshes are readable by every process in an
        agy boundary and can leave over the three allowlisted hosts; the proxy inspects no TLS;
        with agy's own sandbox off, any command an agy worker runs can reach those hosts. The
        run's GEMINI.md and agy config under the run home are writable by the run, private to
        it and discarded.
      - A run's lease (agy/leases/<id>) records its owner, a spawn marker and the boundary
        identity outside every writable tree. A crashed run's token copy waits for the next
        sweep (RunHome::create or loom agy status); a run that began spawning but recorded no
        identity, or whose boundary verify_quiescent cannot prove released, keeps its token copy
        until a reboot or a later proof.
      - On Linux a session started before the agy root existed is not covered by the OS deny;
        loom creates both agy roots before it writes any session's settings, and a creation
        failure is logged, leaving only the native-tool guard for that session.
      - Each agy one-shot run is owned by one thread that spawns, times out, stops and tears
        down the boundary (bubblewrap's --die-with-parent follows that thread). Other threads
        end a run only through its PrintStop. If the process that owns a run dies, Linux kills
        the boundary through --die-with-parent; on macOS the bridge's own exit rules apply and
        the lease keeps the run directory until a sweep proves release.
      - Host-qualification failures all report "agy needs loom's own sandbox and cannot start
        inside another one" with the measured reason: nothing tells "inside another sandbox"
        from "this host lacks bubblewrap or sandbox-exec".
      - ACP limits: a pre-empted prompt's end_turn is told apart only by its request id; an
        oversized tool_call_update frame is skipped, so its tool boundary is lost and the
        report may include earlier text; the steer-error path (agy refusing a second prompt)
        is reasoned, never observed. The refusal text for unknown server requests is shared by
        both providers.
      - Provider-neutral wording: a text both native lanes share says "native worker" (the
        relay kind docs, the knowledge-scope refusal, the capacity, queue and gate refusals, the
        wait and guard texts). Only texts about the Codex binary, the Codex boundary
        (native_worker/boundary/*) or Codex-only doctrine keep "Codex". Record no limit for
        relay/matrix.rs, relay/kind.rs or verify/completion/knowledge_scope.rs: agy-worker-lane
        corrected them.
      - The short agy signal section relies on the Codex section for the shared rules; a stage
        listing both lanes with codex unavailable gets the full agy section.
      - A pressure run with neither second reviewer still records "Claude review only (Codex not
        installed)", kept so records of runs without agy stay byte for byte what they are today. agy reads the whole
        repository read-only during a review, as Codex does.
      - Quota: with three readings the TUI quota line at 120 columns drops its bars and the
        time-left label, and at 64 columns is cut at the end (revisit: QUOTA_FULL_WIDTH 150 or
        shorter groups); an agy read can hold the poller thread up to 30 s, delaying that
        cycle's Claude and Codex polls and outliving the daemon's 5 s shutdown join; a planner
        and a daemon each poll agy every 180 s; the help illustration shows the fixture's agy
        meter to every reader; agy usage --json may cost model tokens per call (the operator check measures it).
      - Accounting: an agy session id that fails is_safe_id gives no live tracker source while
        loom usage still counts that invocation; the job wire keeps the names codex_jobs and
        CodexJob while carrying agy jobs; the shared web fixtures carry no agy agent, job or
        model row, so wire parity of the new strings rests on the Rust serde tests and the web
        schema tests; the global statistics wire keeps schema_version 1 although WorkingCells
        changed shape (never stored, served by the same binary).
      - agy is a worker lane and a pressure and ask reviewer only: it writes no summaries and
        runs no other loom surface (non-goal 1 of the plan).
      - A token that a model-driven process could write never replaces the operator's login:
        nothing is copied back from a run home into the login home.
      - A login that stops working leaves the lane verdict Native, because the lane check is
        static (it reads files and runs no agy); units then fail after start, and the operator
        runs loom agy status --live and signs in again with loom agy login.
      - agy 1.6.1's shared-server mode (one agy server across invocations) is unmeasured; the
        print run's arguments assume it does not outlive the boundary (operator step 3).
      - On Linux the Codex argv is proven only by boundary::tests, which skip without bwrap on
        PATH; linux::command resolves bwrap with which::which and takes its read roots and
        Cargo scratch from the host, so no host-independent snapshot of the Linux Codex argv
        exists (codex-launch-unchanged pins the Seatbelt render only). Revisit when the Linux
        argv render takes the bwrap path and host roots as inputs.
      - The operator checklist from integration-verify's operator-check: memory, with each
        step's expected result, as the list of what is unmeasured until an operator runs it.
      Then curate mistakes, patterns, decisions and conventions via loom knowledge update.
      TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger
      ones go to loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary and link.
      INDEX.md regenerates on every knowledge write.
      README: the agy stages wrote the user-facing text; change nothing else unless a memory
      names a user-facing gap. README never documents an agy summary backend.
      SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then
      resolve it promoted, merged or discarded.
      RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
      promoted|merged|discarded|deferred right after the write that used it; finish with
      loom memory pending --strict and resolve whatever it lists.
      LAST, if this stage removed structural issues, ratchet the baseline:
      loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
    summary: >-
      Rewrites the knowledge that described a Codex-only boundary, worker lane, pressure run,
      quota and token accounting, adds topics for the agy lane, and records what the plan left
      unmeasured or out.
    dependencies:
    - integration-verify
    parallel_group: null
    acceptance:
    - loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt
    - loom memory pending --strict
    - test -f doc/loom/knowledge/architecture/agy-worker-lane.md
    - test -f doc/loom/knowledge/architecture/agy-boundary.md
    - test -f doc/loom/knowledge/architecture/agy-quota-and-accounting.md
    - test -f doc/loom/knowledge/concerns/native-agy-qualification.md
    - rg -qF 'loom agy status --live' doc/loom/knowledge/concerns/native-agy-qualification.md
    - command: >-
        rg -qF 'verify::criteria::bubblewrap'
        doc/loom/knowledge/architecture/codex-concurrency.md
      exit_code: 1
    - command: rg -qF 'loom-pressure-codex-' doc/loom/knowledge/architecture/remote-control.md
      exit_code: 1
    setup: []
    files:
    - doc/loom/knowledge/**
    - README.md
    auto_merge: null
    working_dir: '.'
    stage_type: knowledge-distill
    artifacts:
    - doc/loom/knowledge/architecture/agy-worker-lane.md
    - doc/loom/knowledge/architecture/agy-boundary.md
    - doc/loom/knowledge/architecture/agy-quota-and-accounting.md
    - doc/loom/knowledge/concerns/native-agy-qualification.md
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
```

<!-- END loom METADATA -->

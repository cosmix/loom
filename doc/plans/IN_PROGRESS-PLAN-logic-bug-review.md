# Plan: Invariant Proofs and Logic Probes in Loom Review

Implements: none

## Overview

Loom's review loop is a read-only `loom-code-reviewer` that judges a diff by reading it. Published work on LLM logic-bug hunting found that agentic review which runs concrete inputs, and informal correctness proofs whose unprovable steps become those inputs, find logic bugs that reading and fixed-oracle pipelines miss, and that a supplied invariant matters most. This plan adds a `loom-logic-prober` agent that proves the invariants of changed logic and runs scratch-only probes against the gaps, feeds its report into the first review round, teaches the reviewer and the review and debugging skills the invariant/proof method, and has plans state an `INVARIANTS:` line for risky stages.

## Goals

- A new `loom-logic-prober` agent (opus, effort high, tools exactly Read, Glob, Grep, Bash; writes only under `$LOOM_SCRATCH_DIR/probe/`, plus the gitignored output of the project's normal build and test commands) whose `## Probe Report` reaches the first reviewer brief of every version 2 standard stage that changes a logic-risk area or carries an `INVARIANTS:` line, and of every version 2 integration-verify stage. Version 1 plans and knowledge stages get no prober: `append_v2_section` returns early for v1 and `append_review_gate` renders only for standard and integration-verify stages (`loom/src/orchestrator/signals/v2_section.rs`, `v2_section_review.rs`).
- `loom-code-reviewer` stays read-only; it gains the invariant/proof step and turns each confirmed probe into a finding unless the code refutes it.
- Fix workers confirm a concrete-input finding with a regression test that fails before the fix.
- Plans carry an `INVARIANTS:` line for logic-risk stages; the v2 risk checklist gains a check-then-use and rule-scope area.
- Non-goals: no change to the `loom-review` JSON schema, the review-round harvest or the review gate; prober findings travel inside the reviewer's existing `scenario` text. No prober on re-review rounds. No row in `CLAUDE.md.template` (see Decisions).

## Decisions

- **Separate prober agent, reviewer stays read-only** (operator choice). Execution costs tokens and time, so it runs once per stage and only for logic-risk changes; review rounds keep their price.
- **Schema unchanged** (operator choice). The prober never emits a `loom-review` block and is never harvested; only `loom-code-reviewer` records rounds (`REVIEWER_AGENT_TYPE` in `loom-hooks/subagent-stop.sh`).
- **Trigger rule.** The orchestrator spawns the prober when the stage description carries an `INVARIANTS:` line, or when the diff touches a logic-risk area (the list in `doc/plans/briefs/logic-bug-review/logic-review/common.md`). Once per stage, after the implementation workers return, before the first review round and before the stage's one `loom check`. A standard stage's `loom check` is refused while any non-reviewer subagent is out (`outstanding_workers` in `loom/src/commands/verify_timing.rs`), and in integration-verify both would contend for the same build directory, so the prober always returns first.
- **The prober's file list.** `git diff --stat <base>` omits new untracked files and, in an integration-verify worktree where the plan's stages are already merged, can be empty. A standard stage lists `git diff --name-only "$(git merge-base HEAD <target>)"` (committed and uncommitted tracked changes; `<target>` is the signal's `**Target Branch**`) plus `git ls-files -o --exclude-standard` (new files). Integration-verify lists the files its description names; a description that names none falls back to the standard stages' `files:` entries expanded with `git ls-files -- <entries>`, and the brief says the list is the declared scope. The prober brief always states which source the list came from.
- **One reviewer files the probe findings.** Loom numbers findings by round and position (`loom/src/commands/hook/review_harvest.rs`), so two first-round reviewers each filing the same confirmed probe produce two open findings for one bug. The whole `## Probe Report` goes into exactly one first-round reviewer brief (the reviewer covering the probed files); other reviewers in that round get none.
- **Recovery.** The run is bracketed by memory notes: `loom memory note "logic-probe: started"` before the spawn and `loom memory note "logic-probe: done"` (or `"logic-probe: failed: <reason>"`) after the restore. A session that resumes the stage before its first review round and finds `started` without `done` or `failed` does not respawn the prober (its scratch snapshot belonged to the dead session): it runs `git status --porcelain`, names any path it cannot attribute to the workers in the first reviewer brief, and that brief carries `## Probe Report` with `none: prober interrupted at a session handoff`. A resumed session with `done` but no recorded review round likewise carries `none: report lost at a session handoff`. The incomplete review stays visible as a `none:` report; it is never rerun to fill the gap.
- **Worktree safety by snapshot and restore, without a new hook.** When the prober runs, the stage's work is still uncommitted, so comparing `git status --porcelain` lines misses a further edit to an already-modified file, hides files inside a new untracked directory (`?? dir/`), and `git checkout -- <file>` would wipe the workers' edits. The orchestrator instead hashes every tracked and untracked non-ignored file and archives every file that differs from `HEAD` (staged or not) plus every untracked one before the spawn, recomputes the hashes after, and restores each changed path from the archive (the workers' exact pre-probe bytes), from `HEAD` (a path that matched `HEAD`), or by removal (a path that did not exist) (exact commands in "Pinned text" below). Ignored build output is outside the snapshot by design. A hook-enforced guard or a read-only tree view is left out until a prober is seen writing the tree; integration-verify drills the restore on a throwaway repository first.
- **Prober failure never blocks the review.** A prober that fails, stalls (`loom subagents watch` exit 2, 3, 5 or 6) or returns no `## Probe Report` is recorded with `loom memory note`, never respawned, and the first reviewer brief carries `## Probe Report` with the line `none: <reason>`.
- **Probe environment.** Probes run under `$LOOM_SCRATCH_DIR/probe/`: the scratch root itself holds relay tickets (`*.req`, `loom/src/relay/ticket.rs`). Subagents inherit the session's `LOOM_*` variables, and a `loom` binary built from the worktree with `LOOM_SESSION_ID` and `LOOM_SCRATCH_DIR` set runs in relay mode (`RelayMode::Relay`, `loom/src/relay/emit.rs`) and writes the live plan's state, so a CLI probe runs from a scratch directory with every session variable unset. Scratch packages build offline against a copy of the project's lockfile; the doctrine forbids network.
- **No `CLAUDE.md.template` row and no Rule 7 entry; the orchestration skill carries a pointer.** `loom/src/orchestrator/signals/tests_size.rs` pins `CLAUDE_MD_TEMPLATE_MAX_BYTES = 20_500` (file: 20,499 bytes) and `ORCHESTRATION_SKILL_MAX_BYTES = 22_600` (file: 22,599 bytes), and both doc comments say any addition fails and is trimmed or moved to its home. Rule 7 points 1-5 of the orchestration skill are pinned byte for byte as `BLOCK_B` (`tests_doctrine_blocks.rs`, asserted in `block_b_agrees_across_every_surface`). Nobody picks the prober by tier, so the template stays byte-identical and Rule 7 is untouched; the prober's tier lives in its frontmatter. The review loop gets a step 0 pointer and a step 2 sentence (at most 800 bytes together), the full procedure moves to a new `skills/loom-orchestration/references/logic-probe.md` (skill `references/` directories ship with the skill: `loom_skill_files` in `loom/build/assets.rs`), and this plan authorizes raising `ORCHESTRATION_SKILL_MAX_BYTES` to the skill's new actual size. `PLAN-autonomous-recovery.md` (gate-waivers W4, check-routes W5) also grows `CLAUDE.md.template` and this skill; the ceiling this plan leaves still equals the actual size, so that plan makes its own trim-or-raise decision.
- **The prober runs only from a reinstalled loom.** Agents are embedded in the binary at build time (`CLAUDE_AGENTS`, `loom/build/assets.rs`) and written to `~/.claude/agents/` by `loom install-assets` (`install.sh`, `dev-install.sh`); `.claude/` is gitignored, and every stage sandbox denies writes to `~/.claude/agents/**` and `~/.claude/skills/**` (`HOME_SURFACES`, `loom/src/sandbox/control_surfaces.rs`). The stage signal is generated by the installed binary. So logic-review spawns no prober (the type does not exist yet), and integration-verify runs only after the operator reinstalls (Operator steps below). Integration-verify checks this itself and blocks if the agent is missing.
- **Contract file name.** The contracts live in `loom/src/orchestrator/signals/logic_review_contract_tests.rs`: the maintainability scanner treats a module as test code only when its name is `tests` or starts with `tests_`/`test_` or ends with `_tests` (`names_test_code`, `loom/tests/maintainability/scanner.rs`), and the sibling contract modules follow the same `*_contract_tests` form (`allocation_contract_tests`, `budget_contract_tests`).
- **Gates.** Logic-review edits `loom-hooks/spawn-guard.sh`, so its acceptance builds the binary and runs the four `spawn-guard-*.sh` hook tests plus the install-assets integration test. Integration-verify uses CONTRIBUTING's canonical Rust gate (`cargo test --all-targets --no-fail-fast`, rustdoc with `--workspace --all-features`) and the hook corpus with `LOOM_HOOK_TEST_REQUIRE_BINARY=1` after `cargo build --bin loom`, as CI does (`.github/workflows/ci.yml`); without that variable `loom-hooks/tests/_loom_hook.sh` skips every binary-backed test with exit 0. `cargo audit` (fetches the advisory database; stage confinement denies the network) and `scripts/flake-check.sh` (reruns the suite) are left to CI. The full-suite baseline at HEAD was not run while writing this plan; integration-verify records the observed counts in loom memory.
- **Sibling overlap.** `PLAN-autonomous-recovery.md` (check-routes, gate-waivers), `PLAN-live-test-lane.md` (live-checks), `PLAN-ignored-plan-inputs.md` (copy-ignored-plan-inputs) and `PLAN-vm-test-devices.md` also edit the orchestration skill, the plan-writer skill and references, or `v2_section_review.rs`; `PLAN-web-host-graft-followthrough.md` and `PLAN-model-router-hooks.md` declare `loom/src/**`-wide or signal-test scopes. Logic-review's `files:` lists exact paths only. None of those plans consumes a symbol this plan adds. **Blocking note for the operator:** do not run this plan concurrently with any of them; run it before or after, and the later plan's workers re-read the two byte-capped files (`skills/loom-orchestration/SKILL.md`, whose ceiling this plan sets to its new size, and `CLAUDE.md.template`) before adding to them.
- **No knowledge-bootstrap stage.** The tier-1 knowledge files already describe this codebase and the review gate (`architecture/verification-v2-gates.md`, `patterns/subagent-hierarchy.md`).

## Operator steps

```bash
# 0. `loom run` refuses uncommitted plan inputs: commit the plan and its three briefs first.
git add doc/plans/PLAN-logic-bug-review.md doc/plans/briefs/logic-bug-review/
git commit -m "docs(plans): add logic-bug-review plan and briefs"
# 1. After `loom init doc/plans/PLAN-logic-bug-review.md`, before `loom run`:
loom stage hold integration-verify
# 2. Once logic-review has merged into the base branch:
./dev-install.sh                      # rebuilds and reinstalls binary, agents, skills, hooks; stops every loom process
loom stage release integration-verify
loom run
```

If step 1 was skipped, integration-verify blocks itself with the same instruction; after `./dev-install.sh` and `loom run`, resume it with `loom stage retry integration-verify`.

## Execution Diagram

```mermaid
graph LR
    logic-review --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. logic-review

One stage: every file is a doctrine or registry surface of the same feature, no stage needs another's code merged first (Q1 no), and two workers own disjoint files (Q2 no). The work is small enough for one session (Q4 no). It exists as the only implementation stage.

Workers (both `loom-software-engineer`, sonnet: prose doctrine with judgment about where text fits, plus small Rust edits; the briefs and the pinned text below settle content and names):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| doctrine | Prober agent, reviewer agent, review and debugging skills | sonnet | agents/loom-logic-prober.md, agents/loom-code-reviewer.md, skills/loom-code-review/SKILL.md, skills/loom-debugging/SKILL.md | common.md | doc/plans/briefs/logic-bug-review/logic-review/doctrine.md |
| wiring | Orchestration and plan-writer doctrine, probe procedure, signal bullet, size ceiling, spawn guard, usage registries, embed test | sonnet | skills/loom-orchestration/SKILL.md, skills/loom-orchestration/references/logic-probe.md, skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/v2-contracts.md, loom-hooks/spawn-guard.sh, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/tests_size.rs, loom/src/commands/usage/sections/agents.rs, loom/src/commands/usage/sections/agents_tests.rs, loom/src/commands/usage/sections/lifecycle_orientation.rs, loom/src/commands/usage/sections/lifecycle_tests.rs, loom/src/assets/mod.rs, loom/tests/integration/install_assets.rs | common.md | doc/plans/briefs/logic-bug-review/logic-review/wiring.md |

Shared context: `doc/plans/briefs/logic-bug-review/logic-review/common.md` pins the agent name, the report heading, the `INVARIANTS:` line, the logic-risk area list and the flow every surface describes. The two workers start together; neither imports the other's output. Neither worker touches `CLAUDE.md.template` or Rule 7 points 1-5 of `skills/loom-orchestration/SKILL.md`.

#### Pinned text

Copy these byte for byte; contracts and acceptance checks match them.

Signal bullet: `const LOGIC_PROBE_BULLET: &str` beside `REVIEW_ORDER` in `loom/src/orchestrator/signals/v2_section_review.rs`, interpolated into the existing `format!` of `append_review_gate` as a named argument (`{probe}`) right after the first bullet (`- Spawn a \`loom-code-reviewer\` BY AGENT TYPE ...`), so the function grows by at most two lines (it is 41 lines; the function limit is 50, `loom/tests/maintainability/scanner.rs`). Rendered, it is one line ending in `\n`:

```text
- Logic probe: when the change touches a logic-risk area (parsing or formats, state machines, trust or permission decisions, check-then-use of one resource, numeric width or boundary rules, concurrency or retries, a rule applied to a sibling case) or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT TYPE, without `name`, after the workers return and before the first review round and the one `loom check`; never on a re-review. Brief it with the changed files, the `INVARIANTS:` line, the acceptance criteria and the build command. Snapshot the worktree before it and restore any change it made per the orchestration skill's `references/logic-probe.md`, then paste its `## Probe Report` into the first reviewer brief. Integration-verify runs one over the plan's changed files in those areas before its `loom check`.
```

Orchestration skill, `**The review loop**`: a new item before item 1 (markdownlint accepts a list starting at 0), and one sentence appended to item 2:

```text
0. Logic probe (first round only): when the change touches a logic-risk area or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT TYPE after the workers return, before the first review and the one `loom check`. Snapshot, brief, restore and failure: `references/logic-probe.md`. Paste its `## Probe Report` into the first reviewer brief.
```

```text
A finding whose scenario names a concrete input gets its regression test first: the fix worker confirms it fails on the current tree, then fixes; one it cannot reproduce returns as a dispute candidate.
```

`skills/loom-orchestration/references/logic-probe.md` (new, under 120 lines) holds, in order: when to spawn (the trigger rule and the logic-risk area list from common.md, verbatim; integration-verify's one prober before `loom check integration-verify`); the brief (the changed-file list and its source per Decisions "The prober's file list", with the standard-stage commands `git diff --name-only "$(git merge-base HEAD <target>)"` and `git ls-files -o --exclude-standard` written out; the `INVARIANTS:` line, acceptance criteria, build command; spawn by agent type without `name`; wait with `loom subagents watch`); the snapshot and restore below; the failure rule from Decisions; the recovery rule from Decisions (the `logic-probe: started` / `logic-probe: done` notes and both `none:` lines); the paste rule (the whole `## Probe Report` section under the same heading in exactly one first-round reviewer brief, the reviewer covering the probed files, without naming the prober's agent type there, so `loom usage` does not see two agent types in one reviewer prompt; other first-round reviewers get no report, so one confirmed probe becomes one finding). The snapshot, run from the worktree root after the workers return:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"; mkdir -p "$snap"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
git ls-files -z -c -o --exclude-standard | xargs -0 sh -c "$sum" sh > "$snap/before.sha" 2>/dev/null
{ git diff -z --name-only HEAD; git ls-files -z -o --exclude-standard; } > "$snap/dirty"
tar --null -T "$snap/dirty" -cf "$snap/dirty.tar" 2>/dev/null
```

After the prober returns:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
git ls-files -z -c -o --exclude-standard | xargs -0 sh -c "$sum" sh > "$snap/after.sha" 2>/dev/null
diff "$snap/before.sha" "$snap/after.sha"
```

For every path the diff names: listed by `tar -tf "$snap/dirty.tar"`, restore it with `tar -xf "$snap/dirty.tar" -- <path>`; else present in `before.sha` (a tracked file that matched `HEAD`), `git checkout HEAD -- <path>`; else (it did not exist before the probe), `rm -- <path>`. A path the workers deleted is in `dirty` but absent from the tar (tar skips it with a warning) and from `before.sha`, so a prober that recreates it gets it removed.

`logic-probe.md` contains these strings verbatim (acceptance greps them): `git diff -z --name-only HEAD`, `git ls-files -o --exclude-standard`, `logic-probe: started`, `none: prober interrupted at a session handoff`, `exactly one first-round reviewer brief`. Then `loom memory note "mistake: loom-logic-prober changed <paths> in the worktree; restored from the pre-probe snapshot"` and name the paths in the first reviewer brief. Gitignored files (build output) are outside the snapshot by design.

Reviewer agent, `## Probe Report` section body: it contains the sentence fragment ``Each `### Confirmed` entry becomes a finding`` and the text `file:line`.

Risk checklist walk:

- Reachability from the entry point: the prober is reached only if the stage signal tells orchestrators to spawn it. Contract `review-gate-spawns-prober` drives `append_v2_section` for v2 standard and integration-verify stages.
- Configuration propagation: the prober's tool grant is its whole safety boundary. Contract `prober-has-no-edit-tools` parses the frontmatter and requires the exact tool set.
- The reviewer is where a probe becomes a blocking finding. Contract `reviewer-turns-confirmed-probes-into-findings` reads the agent file.
- Lifecycle: the snapshot/restore, failure and recovery rules are doctrine the orchestrator executes; integration-verify drills the restore on a throwaway repository, then exercises the whole procedure on the first real prober run.
- Untrusted input, filesystem paths, process I/O volume and external data: not changed by this stage.

INVARIANTS: The prober changes no tracked or untracked source file in the worktree; gitignored build output is its only worktree write. A confirmed probe reaches the gate only as a reviewer finding. Only `loom-code-reviewer` rounds are recorded. `REVIEW_ORDER` stays byte-identical to its skill copy.

### 2. integration-verify

Checks that the reinstalled loom provides the prober, drills the snapshot/restore commands on a throwaway repository (a dirty tracked file, a new file inside a new untracked directory, an ignored file; a simulated prober edit to each; the worker bytes come back and the ignored file is untouched), then runs one `loom-logic-prober` over `v2_section_review.rs` and the usage registries as the first real user of the new doctrine, before `loom check integration-verify` and its reviewers. Its report goes into one reviewer's brief. Then the canonical gate (all-target no-fail-fast tests, clippy, fmt, workspace rustdoc, hook corpus against a freshly built binary with `LOOM_HOOK_TEST_REQUIRE_BINARY=1`, markdown lint of the changed doctrine); reviewers; a functional check that its own signal's `## Review Gate` names the prober (the signal comes from the reinstalled binary) and that the binary embeds and installs the agent.

### 3. knowledge-distill

Curates memories; records the prober and the `INVARIANTS:` convention in `patterns/subagent-hierarchy.md` and `architecture/verification-v2-gates.md`; adds the prober row to the README agent table beside `loom-advisor`.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        - "~/.ssh/**"
        - "~/.aws/**"
        - "~/.config/gcloud/**"
        - "~/.gnupg/**"
    network:
      allowed_domains:
        - "crates.io"
        - "static.crates.io"
        - "index.crates.io"
        - "registry.npmjs.org"
      allow_local_binding: true
  provision:
    - working_dir: web
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  stages:
    - id: logic-review
      name: "Logic prober and invariant review doctrine"
      summary: "Adds the loom-logic-prober agent and teaches the reviewer, the review and debugging skills, orchestration and plan-writing to use invariant proofs and concrete probes."
      stage_type: standard
      skills: ["loom-rust"]
      description: |
        Add the loom-logic-prober agent and wire it into loom's review loop as described in
        the plan section "1. logic-review", including its "Pinned text" subsection (read it by
        line range). Use parallel subagents and skills to maximize performance.

        Spawn both workers in ONE message, by agent type loom-software-engineer, each with the
        prompt "Your brief: <path>. Read it in full before anything else.":
          doctrine -> doc/plans/briefs/logic-bug-review/logic-review/doctrine.md
          wiring   -> doc/plans/briefs/logic-bug-review/logic-review/wiring.md
        Both read doc/plans/briefs/logic-bug-review/logic-review/common.md, which pins the
        shared names. Territories are disjoint (see the worker table in the plan). Neither
        worker edits CLAUDE.md.template or Rule 7 points 1-5 of the orchestration skill.

        Public surface the contracts call (contract file
        loom/src/orchestrator/signals/logic_review_contract_tests.rs, a #[cfg(test)] child module of
        orchestrator::signals; module declaration derived as scaffold):
          - agents/loom-logic-prober.md, read at run time with
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../agents/loom-logic-prober.md")).
            Never include_str!: the file does not exist when the contracts freeze, and a missing
            include_str! target stops the whole lib test target from compiling. YAML frontmatter
            key `tools` is a comma-separated list.
          - super::v2_section::append_v2_section(&mut String, &Stage, &Path), pub(super) in
            loom/src/orchestrator/signals/v2_section.rs; it renders append_review_gate, which
            lives in the private module v2_section::review and is not reachable from signals.
            Build the stage inline: Stage { id: "s".into(), plan_version: 2, stage_type,
            ..Stage::default() } with crate::models::stage::{Stage, StageType} (as
            tests_doctrine_gate.rs does), and pass a tempfile::TempDir path as the work dir.
            Take the text from "## Review Gate" up to the next "\n## " heading.
          - agents/loom-code-reviewer.md, available as super::test_prose::CODE_REVIEWER_AGENT
            (or include_str!; the file exists).

        INVARIANTS: the prober changes no tracked or untracked source file in the worktree
        (gitignored build output is its only worktree write); a confirmed probe reaches the
        gate only as a reviewer finding; only loom-code-reviewer rounds are recorded;
        REVIEW_ORDER stays byte-identical to its copy in skills/loom-orchestration/SKILL.md.

        After both workers return: cargo fmt --manifest-path loom/Cargo.toml, then one loom
        check beside the first review.
        This stage spawns no prober: the agent type exists only once this stage merges and
        the operator reinstalls loom (plan "Operator steps"); integration-verify runs the first.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately,
        subagents' reports included; record the new ORCHESTRATION_SKILL_MAX_BYTES value with
        loom memory decision; NEVER loom knowledge (implementation stage); NEVER Claude Code
        auto-memory.
      before_stage:
        - command: "test ! -e agents/loom-logic-prober.md"
          description: "the prober agent does not exist yet"
      after_stage:
        - command: "test -s agents/loom-logic-prober.md"
          description: "the prober agent definition exists and is non-empty"
      dependencies: []
      working_dir: "."
      files:
        - "agents/loom-logic-prober.md"
        - "agents/loom-code-reviewer.md"
        - "skills/loom-code-review/SKILL.md"
        - "skills/loom-debugging/SKILL.md"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-orchestration/references/logic-probe.md"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/bookend-stages.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "loom-hooks/spawn-guard.sh"
        - "loom/src/orchestrator/signals/v2_section_review.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/logic_review_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_*.rs"
        - "loom/src/commands/usage/sections/agents.rs"
        - "loom/src/commands/usage/sections/agents_tests.rs"
        - "loom/src/commands/usage/sections/lifecycle_orientation.rs"
        - "loom/src/commands/usage/sections/lifecycle_tests.rs"
        - "loom/src/assets/mod.rs"
        - "loom/tests/integration/install_assets.rs"
        - "loom/maintainability-baseline.txt"
      contracts:
        - id: prober-has-no-edit-tools
          file: loom/src/orchestrator/signals/logic_review_contract_tests.rs
          scenario: "reads agents/loom-logic-prober.md at run time from CARGO_MANIFEST_DIR/../agents (never include_str!), parses the YAML frontmatter, and asserts the comma-split, trimmed tools value is exactly the set {Read, Glob, Grep, Bash}, model is opus and effort is high"
          rejects: "a prober definition that omits tools (which grants every tool), grants any writing, spawning or network tool (Write, Edit, MultiEdit, NotebookEdit, Agent, Task, WebFetch, WebSearch), omits Bash so it cannot run probes, or runs on a cheaper model or lower effort than pinned"
        - id: review-gate-spawns-prober
          file: loom/src/orchestrator/signals/logic_review_contract_tests.rs
          scenario: "for a version 2 stage of each of StageType::Standard and StageType::IntegrationVerify, renders super::v2_section::append_v2_section with an empty TempDir work dir, takes the ## Review Gate section, finds the one line naming loom-logic-prober, and asserts that line contains each of: spawn ONE `loom-logic-prober` BY AGENT TYPE; `INVARIANTS:`; `## Probe Report`; first review round; never on a re-review"
          rejects: "a review-gate signal that never tells the orchestrator to spawn the prober, tells it not to, renders the bullet for standard stages only, or drops the INVARIANTS: line from the prober's brief"
        - id: reviewer-turns-confirmed-probes-into-findings
          file: loom/src/orchestrator/signals/logic_review_contract_tests.rs
          scenario: "reads agents/loom-code-reviewer.md, takes the body of its ## Probe Report section up to the next ## heading, collapses whitespace runs to single spaces, and asserts the body contains Each `### Confirmed` entry becomes a finding and file:line"
          rejects: "a reviewer doctrine that has no Probe Report section or files confirmed probes only as suggestions, which never block completion"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
        - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::"
        - "cargo test --manifest-path loom/Cargo.toml --lib assets::"
        - command: "cargo test --manifest-path loom/Cargo.toml --test token_optimization_contracts --test planning_guidance_contracts --test spawn_guard_model_contracts --test reviewer_brief_guard_contracts --test spawn_compaction_contracts"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 900
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --no-deps'
          timeout_secs: 900
        - "bash -n loom-hooks/spawn-guard.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration install_assets"
          timeout_secs: 900
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && for t in loom-hooks/tests/spawn-guard-*.sh; do LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash \"$t\" || exit 1; done"
          timeout_secs: 900
        - "web/node_modules/.bin/markdownlint-cli2 agents/loom-logic-prober.md agents/loom-code-reviewer.md skills/loom-code-review/SKILL.md skills/loom-debugging/SKILL.md skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/bookend-stages.md skills/loom-plan-writer/references/plan-template.md skills/loom-plan-writer/references/v2-contracts.md"
        - 'test "$(wc -c < skills/loom-orchestration/SKILL.md)" -le 23400'
        - 'rg -qF "loom-code-reviewer / loom-logic-prober" loom-hooks/spawn-guard.sh'
        - 'rg -qF "## Probe Report" skills/loom-orchestration/SKILL.md'
        - 'rg -qF "references/logic-probe.md" skills/loom-orchestration/SKILL.md'
        - 'rg -qF "git ls-files -o --exclude-standard" skills/loom-orchestration/references/logic-probe.md'
        - 'rg -qF "git diff -z --name-only HEAD" skills/loom-orchestration/references/logic-probe.md'
        - 'rg -qF "logic-probe: started" skills/loom-orchestration/references/logic-probe.md'
        - 'rg -qF "none: prober interrupted at a session handoff" skills/loom-orchestration/references/logic-probe.md'
        - 'rg -qF "exactly one first-round reviewer brief" skills/loom-orchestration/references/logic-probe.md'
        - 'rg -qF "loom-logic-prober" loom/src/commands/usage/sections/agents_tests.rs'
        - 'rg -qF "loom-logic-prober" loom/src/commands/usage/sections/lifecycle_tests.rs'
        - 'rg -qF "agents/loom-logic-prober.md" loom/tests/integration/install_assets.rs'
        - 'rg -qF "fails on the current tree" skills/loom-orchestration/SKILL.md'
        - 'rg -qF "INVARIANTS:" skills/loom-plan-writer/SKILL.md'
        - 'rg -qF "LOGIC PROBE:" skills/loom-plan-writer/references/plan-template.md'
        - 'rg -qF "**Logic probe**" skills/loom-plan-writer/references/bookend-stages.md'
        - 'rg -qF "Check-then-use and rule scope" skills/loom-plan-writer/references/v2-contracts.md'
        - 'rg -qF "## Invariant Proofs" skills/loom-debugging/SKILL.md'
        - 'rg -qF "## Probing" skills/loom-code-review/SKILL.md'
      artifacts:
        - "agents/loom-logic-prober.md"
        - "skills/loom-orchestration/references/logic-probe.md"
      wiring:
        - source: "loom/src/orchestrator/signals/v2_section_review.rs"
          pattern: "loom-logic-prober"
          literal: true
          description: "the review-gate signal tells stage orchestrators to spawn the prober"
        - source: "loom/src/commands/usage/sections/agents.rs"
          pattern: "\"loom-logic-prober\""
          literal: true
          description: "loom usage attributes prober transcripts to their agent type"
        - source: "loom/src/commands/usage/sections/lifecycle_orientation.rs"
          pattern: "\"loom-logic-prober\""
          literal: true
          description: "loom usage skips prober transcripts when measuring orientation"
        - source: "loom/src/assets/mod.rs"
          pattern: "loom-logic-prober.md"
          literal: true
          description: "a test asserts the binary embeds the prober agent that loom install-assets writes"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Checks the reinstalled loom provides the prober, runs the first prober, then the full suite and hook tests, and reviews the change."
      stage_type: integration-verify
      skills: ["loom-rust"]
      description: |
        Final verification after logic-review. Verify FUNCTIONAL INTEGRATION, not just tests
        passing. Use parallel subagents and skills to maximize performance.
        PREREQUISITE (first act): the agent type loom-logic-prober must be available to your
        Agent tool (installed as ~/.claude/agents/loom-logic-prober.md by ./dev-install.sh,
        which runs loom install-assets from the merged tree). If it is not, the installed loom
        predates this plan: run loom stage block integration-verify "loom-logic-prober is not
        installed: run ./dev-install.sh, then loom run, then loom stage retry integration-verify"
        and stop. Never try to install it yourself: the sandbox denies writes to ~/.claude/agents.
        CONTEXT: read the plan's Overview, Decisions, Operator steps and stage sections
        (including "Pinned text") by line range (doc/plans/), loom memory show --all,
        doc/loom/knowledge/INDEX.md and only the relevant sections
        (architecture/verification-v2-gates.md, patterns/subagent-hierarchy.md).
        RESTORE DRILL (before the prober): in a throwaway git repository under
        $LOOM_SCRATCH_DIR/restore-drill/ (one commit; a .gitignore naming build/), make a
        tracked file dirty, add new/dir/file.txt untracked and build/out.txt ignored, run the
        plan's pinned snapshot commands there, then edit all three as a stray prober would,
        run the after commands and restore rules, and confirm the dirty and untracked files
        hold their pre-snapshot bytes and build/out.txt keeps its edit (ignored, out of
        scope). A failed drill is a finding against logic-probe.md: fix it before the probe.
        LOGIC PROBE (before loom check and the reviewers): follow review-loop step 0 and
        skills/loom-orchestration/references/logic-probe.md from the worktree. Snapshot the
        tree, spawn ONE loom-logic-prober by agent type over
        loom/src/orchestrator/signals/v2_section_review.rs and
        loom/src/commands/usage/sections/{agents.rs,lifecycle_orientation.rs} (the file list
        comes from this description), briefed with the logic-review INVARIANTS: line, wait for
        it, restore any change it made, and paste its ## Probe Report into the Rust reviewer's
        brief only. Record in loom memory whether the procedure as written was followable, what
        it cost (turns, wall time, probes run), the drill result and whether the snapshot found
        any worktree change.
        BUILD & TEST (zero tolerance, fix ALL warnings/errors): after the prober returns, run
        loom check integration-verify once. Record the observed test counts in loom memory.
        cargo audit (needs the network) and scripts/flake-check.sh stay with CI.
        CODE REVIEW: spawn two parallel loom-code-reviewer subagents: doctrine consistency
        across the agent files, skills, the logic-probe reference and signal text (the pinned
        names in doc/plans/briefs/logic-bug-review/logic-review/common.md and the plan's
        "Pinned text" must agree everywhere; no Probe Report in this brief), and Rust changes
        and tests (carries the Probe Report). Fix ALL findings with one engineer agent.
        Every finding is fixed or disputed, never deferred.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each
        one implemented with loom memory resolve <id> --outcome implemented --reason <what
        changed>; leave the rest pending.
        FUNCTIONAL: the logic_review_contract_tests prove the signal text; additionally
        confirm your own stage signal's ## Review Gate section names loom-logic-prober (the
        reinstalled binary generated it), that loom/src/assets/mod.rs asserts CLAUDE_AGENTS
        embeds loom-logic-prober.md, and that loom/tests/integration/install_assets.rs asserts
        loom install-assets writes agents/loom-logic-prober.md.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file
        contradicted by the tree: loom memory note "stale-knowledge: ...".
        NEVER Claude Code auto-memory.
      dependencies: ["logic-review"]
      working_dir: "."
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 900
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: 'RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps'
          timeout_secs: 900
        - command: "cargo build --manifest-path loom/Cargo.toml --bin loom && LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 900
        - "web/node_modules/.bin/markdownlint-cli2 agents/loom-logic-prober.md agents/loom-code-reviewer.md skills/loom-code-review/SKILL.md skills/loom-debugging/SKILL.md skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/bookend-stages.md skills/loom-plan-writer/references/plan-template.md skills/loom-plan-writer/references/v2-contracts.md"
      wiring:
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "references/logic-probe.md"
          literal: true
          description: "the review loop points orchestrators at the logic-probe procedure"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records the prober, the INVARIANTS convention and what the first probe run cost in the knowledge base and README."
      stage_type: knowledge-distill
      description: |
        Curate all stage memories into permanent knowledge; update user docs.
        NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries;
        lean on them and keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes,
        decisions, other); read the plan's Overview, Decisions and the stage
        sections it concerns, by line range, and the knowledge sections it touches.
        CORRECTIONS FIRST: apply every stale-knowledge: memory in place with
        loom knowledge replace-section <file> "<heading>" "<body>", never with
        loom knowledge update, which appends the fix below the stale text.
        Then curate: the loom-logic-prober agent and when it runs, its trigger rule and
        that it exists only after a reinstall (patterns/subagent-hierarchy.md, the agent
        list), the prober step, snapshot/restore and failure rule in the review gate
        (architecture/verification-v2-gates.md), the INVARIANTS: stage-description
        convention (conventions or the plan-authoring topic), the ORCHESTRATION_SKILL_MAX_BYTES
        raise and why CLAUDE.md.template got no row, and integration-verify's account of the
        first prober run. TIER ROUTING: findings ~40 lines or fewer go
        inline in the tier-1 file; larger findings go via loom knowledge update
        <category>/<slug> with a 2-4 line tier-1 summary + link.
        README.md: add a loom-logic-prober row to the agent table beside loom-advisor
        (around the "Diagnosis after an Opus implementer failed" row), one sentence.
        SUGGESTIONS: record every unimplemented reviewer suggestion (listed under
        suggestions by loom memory pending --group) in concerns or the topic it
        belongs to, then resolve it promoted, merged or discarded.
        RECEIPTS: every Note/Decision/Question taken into knowledge gets
        loom memory resolve <id> --outcome promoted|merged|discarded|deferred
        right after the write that used it; finish with loom memory pending --strict
        and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      dependencies: ["integration-verify"]
      working_dir: "."
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - 'rg -qF "loom-logic-prober" README.md'
        - 'rg -qF "loom-logic-prober" doc/loom/knowledge/patterns/subagent-hierarchy.md'
        - 'rg -qF "loom-logic-prober" doc/loom/knowledge/architecture/verification-v2-gates.md'
        - 'rg -qF "INVARIANTS:" doc/loom/knowledge'
        - 'rg -qF "logic-probe.md" doc/loom/knowledge/architecture/verification-v2-gates.md'
        - "web/node_modules/.bin/markdownlint-cli2 README.md doc/loom/knowledge/patterns/subagent-hierarchy.md doc/loom/knowledge/architecture/verification-v2-gates.md"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-03: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed

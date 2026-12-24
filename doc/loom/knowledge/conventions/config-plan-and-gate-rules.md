# Config Plan And Gate Rules

>

## Configuration Is the Only Authority for Configurable Behavior

If the configuration chain (project `.loom/work/config.toml`, then `~/.loom/config.toml`, then the built-in default) can express a behavior, nothing else may change it: no marker file, cache, or state file under the work dir. When the configured behavior cannot run, fail with the cause instead of switching mode. Background: [Live State Pollution](../mistakes/live-state-pollution.md).

## Work That Needs a Loom Plan Goes Entirely Into the Plan

When a set of related changes needs a loom plan for any part of it, the whole set goes into the plan. No part is done directly beforehand: work split across a direct session and a plan loses the plan's review gate, integrity checks and knowledge distillation for the direct part. Owner direction.

## Language-Agnostic Gates

A completion, verification or cleanup rule never hardcodes one ecosystem's directory names or tools (`node_modules`, `__pycache__`, `.venv`, `target/`). Loom runs Java, Elixir, C++, Go and any other project the same way. Derive the rule from a project-owned, reviewable source (committed `.gitignore` files, the plan's declarations, the source graph, a base-commit comparison) or from loom's own state. A failure loom cannot attribute to the stage gets a deterministic self-check, then a dispute; a person is reached only through the dispute cap or a need only a person can meet.

## README Covers Current Behavior Only

The README documents what loom does now. A fixed bug gets no warning box, mechanism write-up, or workaround recipe there; that history belongs in `mistakes/` and the commit log. A cost or limit that was expected but never materialized is deleted, not hedged: the owner confirmed `-p` usage is not charged separately, so the README carries no `claude -p` billing warning.

## A Completed, Merged Stage Is Final

A stage that is Completed with `merged: true`, or completed by the operator with `--force-unsafe --assume-merged` (`merge_assumed: true`), is final. Loom never re-verifies its merge, never reverts `merged`, and never moves it to MergeBlocked, MergeConflict or any other status, whatever happens to the target branch afterwards (a move outside loom, a target hold, a changed HEAD). `--assume-merged` is the operator's statement that the work landed, and loom takes it as given. Owner direction.

## Prove Reach With `reachable`; `wiring` Is for Seams the Graph Cannot See

A stage proves its new unit is used with `reachable` (a symbol and an entry point, checked on the source graph). `wiring` exists for seams the graph cannot follow: registration by string, configuration, templates, macros and trait objects. A `wiring` pattern never points at a definition (`fn run`, `mod x`, `class Y`): it matches only where the name is declared, so it passes while nothing calls the unit, and `loom plan verify` rejects the shape (`v2_lints/wiring_definition.rs`). A stage whose consumer comes in a later stage or outside the plan declares `consumer_deferred: "<reason>"` and writes no invented wiring check; the reason reaches the stage signal and integration-verify's reviewer brief, and it waives nothing else. Details: [plan-lifecycle-and-fields](../architecture/plan-lifecycle-and-fields.md#wiring-patterns-shaped-like-a-definition-consumer_deferred-and-the-leaf-rule). Take a `reachable` origin from what `loom map --impact <symbol>` lists for a sibling already wired the same way. Run `loom plan verify --strict --dry-run` before handing a plan over.

## Plans and Fixtures Stay Out of Version Control Without Ignore Rules

`doc/plans/` (plans, briefs, mockups, archive) is kept on disk but not tracked on feat-planner-ui and later branches. It is deliberately absent from `.gitignore`, because loom commits plan files during a run and an ignore rule would block that. Recorded fixtures, tests and docs never carry a real home directory, username or private project name: use `/home/username/...` and `myproject` (same length as the originals, so recorded byte offsets and column alignment hold), and tests take paths from temp dirs or synthetic literals, never the host layout.

## A Fix Must Hold for Every Language and Project Loom Runs

Loom drives dozens of projects in several languages and frameworks. A fix found while loom develops loom is designed and tested for any project: no Rust-only, cargo-only or repository-specific path, name or layout outside an adapter for that ecosystem. A plan or fix that covers ecosystems names them (the warm stage builds plan: Rust, bun, npm, uv, Go).

## Leave No Process or Scratch Copy Behind

An agent ends its work with nothing of its own still running and nothing of its own left on disk. Before reporting done, and before starting a long build or test run, it lists processes by command line (`ps -Ao pid,ppid,pgid,etime,pcpu,command`) and kills what it or its subagents started: stand-ins, load generators, containers, a hung test binary (the parent, not its children one at a time). A load average far above the core count is a reason to look at once. Scratch clones, copied build directories, experiment directories, container volumes and throwaway fixtures are deleted as soon as the result they produced is saved, and every one of them is gone when the session ends. A subagent's brief says the same about what that subagent creates.

## Stage Size, Critical Path and Frozen Files

- A stage is planned to finish in under 90 minutes of wall-clock critical path: the slowest worker chain, plus the logic probe when it applies, plus one review round and its fixes. Past that it is split at a seam or its description says why not (`skills/loom-plan-writer/references/stage-sizing.md`).
- `loom plan verify` warns on a `standard` stage with more than 16 contracts (`plan/schema/validation/v2_lints/oversized_stage.rs`), and the warning fails `--strict`.
- No plan prescribes a pass that edits and restores the tree across a stage (a mutation run over the contracts): nothing can run beside it.
- The contract writer's rules tell it to read the repository's commit hook and keep frozen files inside its formatter, size limits and lints that need no build (`orchestrator/signals/contract/rules.rs`), because a frozen file cannot change afterwards. The freeze does not run the hook.

## Check Every Sign-In Mode When Changing How Loom Starts Claude

A change to how loom starts `claude` is checked against every sign-in mode: a claude.ai login, an API key or token in the environment, and a cloud provider ([the mistake](../mistakes/plan-scope-and-owner-decisions.md)).

## Parsing a TOML Document

Parse a TOML document with `toml::from_str` or as `toml::Table`, never `str::parse::<toml::Value>`, which reads a single value.

# knowledge-distill: remove what is fixed, record what changed

You work alone, with no subagents. Knowledge files are written only through `loom knowledge` (`replace-section`, `delete-section`, `update`). A topic file left with no open entry is removed with `git rm`, its line in `concerns.md` goes with it, and `loom knowledge sync` rebuilds `INDEX.md`.

A concern that is fixed is deleted: no strike-through, no "fixed in", no entry saying what it used to be. What the fix changed about how loom works is written as current behaviour in an architecture, patterns or conventions page. If a fix did not merge, keep its concern and say so in memory. Work from `loom memory pending --group` first, corrections before anything else.

## A. Concerns this plan fixes: delete

1. `concerns/hosted-foundation-followups.md`, "Behaviour Gaps": the `read_plan_overview` bullet.
2. `concerns/unpassable-reachable-entries.md`: the whole topic. First move what stays true (how to dispute a `reachable` entry, how an operator amends one) into `architecture/verification-v2-gates.md`.
3. `concerns/source-graph-known-gaps.md`, "Reachable Checks From main Cannot Pass Through the Loom Library Crate": replace with the gaps that remain (candidate limit, a module and a function of one name, tuple-struct constructors, handlers held as function pointers, `super::` chains if they still do not bind) under a heading that names them. Its claim that `reachable` has no dispute is false.
4. `concerns/merge-and-recovery-edge-cases.md`, "Uncommitted Edits in the Main Checkout Hold a Merge Until an Operator Acts": delete. The hold itself is intended behaviour and belongs in `architecture/merge-flow.md`.
5. `concerns/claude-quota-poller.md`: the whole topic.
6. `concerns/verification-gate-bugs.md`: the whole topic (its second entry was fixed before this plan, see B).
7. `concerns/tail-and-shape-followups.md`, "Review and Gate Tooling": the bullet on a scoped round recorded as malformed. `concerns/compiled-plans-followups.md`, "Orchestration and Gate Limits Seen in the Delivery": the bullet on the same defect.
8. `concerns/agent-rule-bending-hardening.md`, "Route-Closure Open Items": the bullet on `loom knowledge bootstrap`. Replace it with one on what is still open: the Claude step of `loom pressure` starts without a capsule.
9. `concerns/review-remediation-followups.md`, "Planner Input Return": the `on_open` bullet. The bullet about a tab closing between `connections_of` and `send_to_browser` stays.
10. `concerns/verification-v2-followups.md`: the **swift-test** bullet. Keep one line: the single-test filter is unproven for Swift Testing identifiers.
11. `concerns.md`: the matching sentences and links in "Source Graph Limits and Review Backlog", "Merge Path and Recovery Gaps", "Verification Gate Bugs" (keep its pointers to the other topics, under a heading that fits them) and "Claude Quota Poller Gaps".

## B. Entries found stale while planning: confirm with one lookup each, then delete

Checked twice while planning. The line numbers will have moved; find the code by symbol. If the tree disagrees, keep the entry. An entry under "delete in part" keeps everything the line does not name.

**Delete whole**

- `verification-gate-bugs.md`, leftover-file scan: `handoff/completion/content.rs::reject_untracked` lists untracked files with the committed ignore rules.
- `merge-and-recovery-edge-cases.md`: "`list_loom_branches` May Return Linked-Worktree Branches" (`git/branch/info.rs`); "Status Dashboard: `started_at` not refreshed on retry" and "Retry session identity and startup recovery" (neither states a defect).
- `platform-and-commit-gaps.md`: the signal's acceptance list drops `exit_code` (`signals/format/sections/acceptance.rs`); `loom subagents watch` exits 6 after a handback (`commands/subagents/wait/stall.rs`).
- `runtime-and-session-safety.md`: `holds_markdown` (`plan_server/run/state/orphaned.rs`); a workspace with stage files but no plan source (`plan_server/run/state.rs`); "`evaluate_new_session` Fails a Working Spawn" (describes correct behaviour).
- `review-remediation-followups.md`: "Recovery treats returned input as saved" (`plan_server/chat/mod.rs`, `plan_session/bridge/flush.rs`).
- `agent-rule-bending-hardening.md`: nothing checks `git commit --no-verify` (`hooks/guard/git/commit_filter/mod.rs`); "Manual mode prints unquoted paths" (`orchestrator/core/manual_start.rs`).
- `verification-v2-followups.md`: the maven, minitest, dart and csharp entries (`testrun/adapters/`).
- `compiled-plans-followups.md`: the contract file with a glob character (`session_denies_contracts.rs`).
- `sandbox-and-confinement-gaps.md`, "Confined Commands Still Reach a Live Credential Bus", and the same claim in `agent-rule-bending-hardening.md` "G5" (`os_confine/bwrap.rs`: `/run` stays hidden on Linux). Keep one line: the bus variables are still forwarded (`process/environment.rs`).
- `web-dashboard-latent-issues.md`: "Merge-Conflict Stages Never Reach the Conflicts Counter" (`git/merge/status.rs`).
- `code-quality-and-hook-debt.md`: `filter_stages` matching by suffix (`commands/usage/discovery.rs`).
- `source-graph-review-backlog.md`: "Startup Scan Covers Current Records Only", "Completion Gates Run Before The Sessions Lock", "`kill_led_groups` On Restart-Interrupted Records", "Spawn Observer Warns Only On Group Store Failure" (all under `host_verify/`).
- `hosted-foundation-followups.md`: "A hosted restart keeps returned queued input" (it saves nothing, by design); the `Target::Standalone` bullet (an open planner makes everyone an owner).

**Delete in part**

- `concerns.md`: the clause that `human-review --approve` keeps the spent dispute budget (`human_review_budgets.rs`); "`get_work_dir()`'s substring trust" (no such function); the clause that a plan-time check and a dispute route for `reachable` are unbuilt (this plan adds the check, the route exists).
- `merge-and-recovery-edge-cases.md`: in "A Defect in a Loom Gate Parks the Stage", the statements that a `reachable` entry has no dispute and no index. In "An Archive Failure at Plan Completion", the first paragraph (`daemon/server/orchestrator.rs` returns the failure); the one on a second archive directory stays.
- `review-remediation-followups.md`: "`return_input` bypasses the flushing claim", the claim half; `UNSAVED` cleared before the drain stays. "Draft clearing", the sentence on the `adopted` lifetime. "Reconnect loops", the `ws.ts onopen` half.
- `agent-rule-bending-hardening.md`: "Subagents are told by text only", except the sentence on the agent file and coordinator preamble. The bullet that `credential-guard.sh` reads only `settings.local.json`, and the matching sentence in `sandbox-and-confinement-gaps.md`: the guard reads the capsule in a loom session; manual knowledge sessions still fall back to `settings.local.json`, which stays.
- `verification-v2-followups.md`: the `bunx vitest` entry, the name-separator half.
- `compiled-plans-followups.md`: the clause that amend does not check `regenerated`.
- `state-confinement-gaps.md`, "Open Gap": name only cargo and rustup, and drop the go and uv examples; the other managers write a per-stage cache (`sandbox/package_caches.rs`). The accepted risk stays.
- `code-quality-and-hook-debt.md`: `loom_hook_deny_or_warn` from the list of functions without a caller.
- `consolidation-followups.md`: `append_locked` blocking on a FIFO; `validate_target` and the skipped single-link check stay.
- `source-graph-review-backlog.md`: the `package_named` bullet, once `package-paths` has merged; if `rules.rs::placed` still rejects a package name, say that instead.
- `loom-ask-and-read-gate.md`: the unquoted `rg` sentence; the denied `cat` of a plan file. The untested `$LOOM_WORK_DIR` branch stays.
- `planner-ui-repair-followups.md`, "Planning sessions can outlive their server": the main claim (`plan_session/owner_watch.rs`); the residuals stay.
- `token-accounting-and-proof-defects.md`: "Spool id validation" now covers ids and receipts; the unchecked session field stays. In "Child token edge cases", say that live discovery counts a thread once and `loom usage` can still count a fallback-only rollout twice.

## C. What changed: write as current behaviour, never as a concern

- `architecture/signal-generation.md`: which signals carry the plan overview, its source and its 4096-byte cap.
- `architecture/merge-flow.md` and `architecture/status-data-model.md`: blocks that need the operator are manual guidance; one terminal line and one desktop notification after ten minutes; why a rebase the operator did not start is dropped with `--quit`.
- `architecture/usage-evidence.md`: expiry, the expired-login state, the 30-second token recheck, lock pruning and the inode check. Its mentions of `access_token` are out of date.
- `architecture/source-graph-resolution.md`, path conventions: own-package and local-dependency paths, calls through an imported module, manifests as graph entries.
- `architecture/plan-lifecycle-and-fields.md` and `architecture/verification-v2-gates.md`: the origin check and when it stays silent; the dropped scope and what an empty scope means.
- `architecture/adjudication-lifecycle.md`: disputes over several owner stages, the verdict's `stages` form, one budget unit per filing.
- `architecture/knowledge-hierarchy.md` and `architecture/security-and-isolation.md`: bootstrap's capsule, its environment and marker; `architecture/execution-containment.md`, the host environment section: the sign-in variables are taken out of every loom process at start and given to `claude` alone, how they cross tmux, the renamed key with its helper and why (an interactive session stops to ask about a new key), the deny that hides them from the agent's commands, and that rotating a key needs a daemon restart. `entry-points/filesystem-and-integration-modules.md`, "Sandbox Settings — ANTHROPIC_API_KEY", says the opposite and is rewritten; `conventions/dispute-and-adjudication.md` names a `SENSITIVE_ENV_KEYS` that does not exist; the `modules` deny and why the directory is created first. `concerns/sandbox-and-confinement-gaps.md` gets the two residuals as open entries: a worktree's own submodule configuration and git directories nested in a checkout stay writable.
- `architecture/planning-session-bridge.md`: claimed entries and the opened hook.
- `architecture/test-runner-adapters.md`: how the two Swift totals combine.
- `conventions/config-plan-and-gate-rules.md`: take a `reachable` origin from `loom map --impact` of a wired sibling; parse a TOML document as `toml::Table` or with `toml::from_str`, never `str::parse::<toml::Value>`.
- `conventions/config-plan-and-gate-rules.md`: a change to how loom starts Claude is checked against every sign-in mode. The mistake behind it is recorded in `mistakes/plan-scope-and-owner-decisions.md`.
- `mistakes/`: one entry, in the topic that fits, on the overview lost behind `.ok()?` after a dependency upgrade, with its prevention.

## D. README

- The `MergeBlocked` row: the operator is told after ten minutes.
- The `reachable` example: `from: "dispatch"`.
- The dispute section: `--criterion <stage>:<n>`. The same in `skills/loom-usage/SKILL.md`.
- The `loom knowledge bootstrap` section: it runs in a capsule, and refuses a host that cannot supply one.
- Signing in: every supported mode, an API key in the environment included, works for `loom run`, the planner and bootstrap; the key reaches `claude` and not the commands an agent runs in the sandbox.

## E. Finish

Resolve every memory entry with a receipt. Record reviewer suggestions nobody implemented as concerns. Run `loom knowledge sync`, then the stage's acceptance commands.

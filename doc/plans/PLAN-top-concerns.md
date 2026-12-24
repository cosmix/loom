# Plan: Fix the Top Ten Recorded Concerns

Implements: none

## Overview

The knowledge base lists several hundred open concerns in 47 topics. Ten explorers sorted them, set reviewer nits and accepted limits aside unchecked, and checked the consequential ones against the tree at 7cea5b034. This plan fixes ten that were confirmed there, then removes them from the knowledge base, together with the entries that turned out to be fixed or wrong already.

It also makes signing in with an API key work everywhere, which the operator requires: see "API key sign-in".

Five stages run side by side and depend on nothing. `confined-launch` follows `api-key-sign-in`, then integration-verify and knowledge-distill. Depth 2, width 5: `loom run -p 5`. No skeleton stage is needed: no two stages that run side by side share a file, a type or a registration line.

## The ten concerns

Ranked by how often an ordinary user of loom meets them and what each one costs.

1. **No stage signal carries the plan overview.** `read_plan_overview` parses `config.toml` as a single TOML value, which fails on any table. Confirmed by running that parse against toml 1.2.3. Unit `plan-overview`.
2. **A `reachable` check from `main` cannot pass** in a crate with a binary and a library, nothing warns, and loom's own examples teach it. Units `package-paths`, `module-binding`, `origin-check`, `origin-examples`.
3. **A merge held by uncommitted edits tells nobody.** One hold lasted 8h45m under the label "retries automatically". Units `merge-guidance`, `merge-notice`, `web-merge-flag`.
4. **The quota poller sends expired tokens**, backs off up to 15 minutes, ignores a refreshed token meanwhile, and leaves lock files behind. Units `quota-login`, `quota-locks`.
5. **One rename costs one dispute per earlier stage**, against a limit of three. Units `owners-model`, `owners-admission`, `owners-verdict`, `owners-report`.
6. **A review round is discarded with its findings** when its scope names an unchanged file. Unit `scoped-review`.
7. **`loom knowledge bootstrap` runs outside loom's capsule** with the operator's whole environment. Units `operator-capsule`, `bootstrap-confine`, `bootstrap-fixtures`.
8. **A stage can write the git configuration of submodules**, which the operator's next `git status` may execute. Found while checking the recorded concern about broad git write grants; read from the code, not reproduced. Unit `submodule-deny`.
9. **Returned planner text is lost** when the tab drops while it reopens. Unit `returned-input`.
10. **Swift Testing suites read as zero tests**, so their stages fail. Unit `swift-totals`.

## API key sign-in

An API key in the environment is a supported way to sign in, and nothing in loom may break under it. Today `loom run` refuses to start and the planner is read-only for someone who has only a key, because loom filters the key out of every session and of its own login check. Stage `api-key-sign-in` fixes that, and bootstrap keeps working with every sign-in mode it works with now.

Measured on Claude Code 2.1.357 and tmux 3.6 with invented keys:

- `claude auth status` reports a login for `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN` and `CLAUDE_CODE_OAUTH_TOKEN`.
- An interactive session that finds a new `ANTHROPIC_API_KEY` stops and asks whether to use it, with No selected. The same key supplied through `apiKeyHelper` raises no question and is sent.
- With a `sandbox.credentials.envVars` deny, an agent's command sees an empty variable; without it, the value.
- A tmux pane keeps a variable after the server forgets it.

## Real, and left out

- **Session-writable Cargo cache.** The knowledge base records it as an accepted risk with measured reasons. It is the most serious item left, and reopening it is the operator's decision.
- **Repository-wide guard tests that fail only at integration-verify.** Needs a design decision on plan-level guard commands. This plan lists `maintainability` and `file_shape_contracts` in every stage, which covers its own case.
- **Gradle reads a run of skipped tests as passed.** Needs captured Gradle output first.
- **Natural-language knowledge queries miss the right section.** A tuning task with its own evaluation set.
- **Live planner writes without the plan lock, bulk settle against the server's hash, a missing worktree admin-directory deny, a non-UTF-8 name failing a locked-set scan.** Rarer; they stay recorded.

## Decisions to review

- Bootstrap refuses a host that cannot supply a capsule, except with `--structural-only`, and it no longer loads the operator's MCP servers.
- Someone with both a working login and a key keeps running stages and the planner on the login, as today. The key is used only when there is no login, so nobody is moved to API billing unasked. `loom pressure` and `loom ask` pass both on, as today.
- With the sandbox switched off, an agent's commands can read the key, as in any Claude Code session started with one.
- Bedrock, Vertex and Foundry sign-in through environment variables does not reach stage sessions today and still does not; bootstrap keeps it.
- The daemon keeps the key it started with: a new key needs a daemon restart.
- The merge notice comes after a fixed ten minutes, with no setting.
- loom still never touches uncommitted work: merging around non-overlapping edits is not part of this plan.
- While the login is expired, Claude counts as having unknown quota for unit placement, as it does today.
- `loom pressure` stays without a capsule and is recorded as the remaining gap.

## Before `loom run`

- Commit this file and `doc/plans/briefs/top-concerns/`: `loom run` refuses uncommitted plan inputs.
- `PLAN-loom-ui-mods`, `PLAN-autonomous-recovery` and `PLAN-ignored-plan-inputs` touch some of the same modules. Run none of them beside this plan, and re-read them against the merged tree afterwards.
- After installing the merged build, restart every running daemon: one on the old binary does not make the new lock check.
- The passing form of Swift Testing's output is written from documentation. A captured run would settle it.

## Execution diagram

```mermaid
graph LR
    api-key-sign-in --> confined-launch
    api-key-sign-in --> integration-verify
    operator-visibility --> integration-verify
    reachable-origins --> integration-verify
    owner-disputes --> integration-verify
    review-and-input --> integration-verify
    confined-launch --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

No knowledge-bootstrap stage: the knowledge base already describes this tree and its check passes with no issue.

### 1. api-key-sign-in

Makes every part of loom that starts Claude work for someone who signs in with an API key, and keeps the key away from builds, tests and the commands agents run.

- `sign-in-core` on opus: the key must reach every claude process and nothing else; a missed path signs a user out or hands the key to a build script, and no ordinary test shows the second.
- `sign-in-spawns` on codex terra, after `sign-in-core`.
- `sign-in-sessions` on opus, after `sign-in-core`: the key crosses a tmux server and a shell; a copy left in an argument, a file or a sibling process still starts a working session, so only careful design prevents it.
- `sign-in-settings` on sonnet, after `sign-in-core`: it is the only thing between an agent's shell and the operator's key, in two settings builders that must agree.

Risk areas and contracts: configuration propagation (stage-probe-sees-an-api-key), untrusted input and process boundaries (held-key-is-never-printed, wrapper-passes-the-key-without-a-copy).

### 2. operator-visibility

Puts the plan overview back into stage signals, tells the operator when a merge waits on them, and stops polling quota with an expired login.

- `plan-overview` on agy helium.
- `merge-guidance` on codex terra.
- `merge-notice` on codex terra, after `merge-guidance`.
- `web-merge-flag` on haiku.
- `quota-login` on codex terra.
- `quota-locks` on sonnet, after `quota-login`: several daemons share the lock directory; removing a lock another process is opening gives two holders, and no ordinary test shows it.

Risk areas and contracts: configuration propagation (overview-survives-a-config-table), lifecycle and concurrency (operator-blocks-need-the-operator; the lock races are covered by unit tests of quota-locks), external data (expired-token-is-not-sent).

### 3. reachable-origins

Lets a check from the program entry point pass through the project library, and warns at planning time about an origin that leads nowhere.

- `package-paths` on sonnet: manifest facts cross the extraction, cache identity and resolution layers, and a missed version bump silently reuses old entries.
- `module-binding` on codex terra.
- `origin-check` on sonnet: a warning is sound only when five conditions over the plan and the graph hold together; a false one blocks every author under --strict.
- `origin-examples` on codex luna.

Risk areas and contracts: untrusted input (own-package-path-resolves), reachability and rule scope (dead-end-origin-is-reported, origin-the-stage-may-edit-is-silent).

### 4. owner-disputes

Lets one dispute and one verdict correct every wiring check a single rename broke, instead of one dispute per earlier stage.

- `owners-model` on codex terra.
- `owners-admission` on codex terra, after `owners-model`.
- `owners-verdict` on sonnet, after `owners-model`: the verdict crosses recording, replay after a crash and the amendment log, and every existing guard must hold for each part.
- `owners-report` on agy helium.

Risk areas and contracts: untrusted input and check-then-use (bad-second-owner-writes-nothing), lifecycle (two-owners-spend-one-dispute, one-accept-amends-both-owners).

### 5. review-and-input

Keeps review findings when a scope names an unchanged file, keeps a planner user's text until the browser has it, and counts Swift Testing tests.

- `scoped-review` on codex terra.
- `returned-input` on sonnet: two tabs, a dropped socket and a concurrent return race over one list, and a duplicate is as visible to the user as a loss.
- `swift-totals` on agy helium.

Risk areas and contracts: rule scope (unchanged-scope-path-keeps-findings), lifecycle and concurrency (failed-open-keeps-the-text), external data (swift-testing-run-is-counted; the passing form is written from documentation).

### 6. confined-launch

Runs loom knowledge bootstrap under the same restrictions as a stage session, and stops a stage from writing the git configuration of submodules.

Waits for `api-key-sign-in`: its session must be signed in by what that stage builds.

- `operator-capsule` on opus: it decides what a session may write and which secrets it sees; a wrong grant passes every ordinary test.
- `bootstrap-confine` on sonnet, after `operator-capsule`: the completion marker moves out of a directory the capsule denies, and a failed preparation must never fall back to an unconfined session.
- `submodule-deny` on sonnet: a sandbox boundary where the obvious fix, denying the directory only when it exists, leaves the hole open.
- `bootstrap-fixtures` on sonnet, after `bootstrap-confine`: a fake Claude must satisfy the capsule probe, a cleared environment and a moved marker at once, which takes iteration on failing tests.

Risk areas and contracts: filesystem paths and symlinks (absent-modules-directory-is-denied), lifecycle (bootstrap-refuses-an-unconfinable-claude); sign-in modes are covered by unit tests of operator-capsule and bootstrap-fixtures.

### 7. integration-verify

The full suite, lint, docs and web build on the merged tree, six functional proofs, three opus reviewers and one logic prober. Brief: `doc/plans/briefs/top-concerns/integration-verify.md`.

### 8. knowledge-distill

Deletes the ten concerns once integration-verify has recorded that each fix works, confirms and deletes the entries found stale while planning, and writes what changed into the architecture, conventions and mistakes pages. Nothing about a fix is recorded as a concern. Brief: `doc/plans/briefs/top-concerns/knowledge-distill.md`.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: api-key-sign-in
      name: 'API key sign-in'
      summary: 'Makes every part of loom that starts Claude work for someone who signs in with an API key, and keeps the key away from builds, tests and the commands agents run.'
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Stage api-key-sign-in of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: sign-in-core, sign-in-spawns (after sign-in-core), sign-in-sessions (after sign-in-core), sign-in-settings (after sign-in-core). Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: process::sign_in with SignInEnv::from_source(source) over (name, value) pairs, SignInEnv::pairs, SignInEnv::session_pairs(&self) -> Vec<(&'static str, OsString)>, which renames ANTHROPIC_API_KEY to LOOM_CLAUDE_API_KEY, and a Debug that prints names only. claude::auth::stage_auth_status_from(claude_path: &Path, source) -> AuthProbe exists today and is pub(crate). The wrapper is generated and run as loom/src/orchestrator/terminal/launch/wrapper/tests.rs and tests_exec_env.rs do it. Tests use invented values and never change the process environment.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/src/claude/key_contract_tests.rs, loom/src/process/sign_in_contract_tests.rs, loom/src/orchestrator/terminal/launch/wrapper/sign_in_contract_tests.rs.
        INVARIANTS: the sign-in variables are given to claude and to no other process loom starts (claude's own hooks and unsandboxed commands inherit them, and a process keeps its first environment under /proc for the same user); no value is ever in an argument, a file, a log or a Debug output; an unattended session never stops at a question about the key; a login that works without the key keeps being used; a user without any of the variables sees no change, and a configured apiKeyHelper is not replaced; the recorded PID stays that of claude.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/process/sign_in.rs"
        - "loom/src/process/sign_in_tests.rs"
        - "loom/src/process/mod.rs"
        - "loom/src/main.rs"
        - "loom/src/claude/auth.rs"
        - "loom/src/claude/auth_tests.rs"
        - "loom/src/claude/session.rs"
        - "loom/src/commands/run/auth_preflight.rs"
        - "loom/src/daemon/server/launch.rs"
        - "loom/src/plan_server/run/start.rs"
        - "loom/src/fs/plan_review/summary.rs"
        - "loom/src/commands/ask/run.rs"
        - "loom/src/commands/ask/mod.rs"
        - "loom/src/commands/ask/run_tests.rs"
        - "loom/src/daemon/server/launch/tests.rs"
        - "loom/src/plan_server/run/start/tests.rs"
        - "loom/src/orchestrator/terminal/tmux/mod.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper/script_text.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper/tests.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper/tests_exec_env.rs"
        - "loom/src/plan_session/launch/script.rs"
        - "loom/src/plan_session/launch_tests.rs"
        - "loom/src/plan_session/commands/side.rs"
        - "loom/tests/plan_session_bridge_runtime_contracts/launch.rs"
        - "loom/src/sandbox/settings/policy.rs"
        - "loom/src/sandbox/settings/policy/tests.rs"
        - "loom/src/orchestrator/terminal/launch/session_settings/contents.rs"
        - "loom/src/plan_session/sandbox/mod.rs"
        - "loom/src/plan_session/sandbox/assert.rs"
        - "loom/src/plan_session/sandbox/tests.rs"
        - "loom/src/plan_session/sandbox/tests_kinds_fixture.rs"
        - "loom/src/claude/key_contract_tests.rs"
        - "loom/src/process/sign_in_contract_tests.rs"
        - "loom/src/orchestrator/terminal/launch/wrapper/sign_in_contract_tests.rs"
        - "loom/src/claude.rs"
      units:
        - id: sign-in-core
          owns:
            - "loom/src/process/sign_in.rs"
            - "loom/src/process/sign_in_tests.rs"
            - "loom/src/process/mod.rs"
            - "loom/src/main.rs"
            - "loom/src/claude/auth.rs"
            - "loom/src/claude/auth_tests.rs"
          brief: "doc/plans/briefs/top-concerns/sign-in-core.md"
          lane: "opus"
          why: 'the key must reach every claude process and nothing else; a missed path signs a user out or hands the key to a build script, and no ordinary test shows the second'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib process::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib claude::'
              timeout_secs: 1800
        - id: sign-in-spawns
          owns:
            - "loom/src/claude/session.rs"
            - "loom/src/commands/run/auth_preflight.rs"
            - "loom/src/daemon/server/launch.rs"
            - "loom/src/plan_server/run/start.rs"
            - "loom/src/fs/plan_review/summary.rs"
            - "loom/src/commands/ask/run.rs"
            - "loom/src/commands/ask/mod.rs"
            - "loom/src/commands/ask/run_tests.rs"
            - "loom/src/daemon/server/launch/tests.rs"
            - "loom/src/plan_server/run/start/tests.rs"
          brief: "doc/plans/briefs/top-concerns/sign-in-spawns.md"
          after: [sign-in-core]
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::run::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::ask::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::server::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::run::'
              timeout_secs: 1800
        - id: sign-in-sessions
          owns:
            - "loom/src/orchestrator/terminal/tmux/mod.rs"
            - "loom/src/orchestrator/terminal/launch/wrapper.rs"
            - "loom/src/orchestrator/terminal/launch/wrapper/script_text.rs"
            - "loom/src/orchestrator/terminal/launch/wrapper/tests.rs"
            - "loom/src/orchestrator/terminal/launch/wrapper/tests_exec_env.rs"
            - "loom/src/plan_session/launch/script.rs"
            - "loom/src/plan_session/launch_tests.rs"
            - "loom/src/plan_session/commands/side.rs"
            - "loom/tests/plan_session_bridge_runtime_contracts/launch.rs"
          brief: "doc/plans/briefs/top-concerns/sign-in-sessions.md"
          after: [sign-in-core]
          lane: "opus"
          why: 'the key crosses a tmux server and a shell; a copy left in an argument, a file or a sibling process still starts a working session, so only careful design prevents it'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_session::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_runtime_contracts'
              timeout_secs: 1800
        - id: sign-in-settings
          owns:
            - "loom/src/sandbox/settings/policy.rs"
            - "loom/src/sandbox/settings/policy/tests.rs"
            - "loom/src/orchestrator/terminal/launch/session_settings/contents.rs"
            - "loom/src/plan_session/sandbox/mod.rs"
            - "loom/src/plan_session/sandbox/assert.rs"
            - "loom/src/plan_session/sandbox/tests.rs"
            - "loom/src/plan_session/sandbox/tests_kinds_fixture.rs"
          brief: "doc/plans/briefs/top-concerns/sign-in-settings.md"
          after: [sign-in-core]
          lane: "sonnet"
          why: 'it is the only thing between an agent''s shell and the operator''s key, in two settings builders that must agree'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib sandbox::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib process::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib claude::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::run::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::ask::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::server::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::run::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_session::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_runtime_contracts'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib sandbox::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/main.rs"
          pattern: 'sign_in::take_from_process('
          literal: true
          description: 'loom takes the variables out of its own environment at start'
        - source: "loom/src/claude/session.rs"
          pattern: 'sign_in::apply('
          literal: true
          description: 'a foreground claude gets them back'
        - source: "loom/src/orchestrator/terminal/tmux/mod.rs"
          pattern: 'session_pairs('
          literal: true
          description: 'a tmux session gets them back'
      contracts:
        - id: stage-probe-sees-an-api-key
          file: "loom/src/claude/key_contract_tests.rs"
          test: "claude::key_contract_tests::stage_probe_sees_an_api_key"
          runner: cargo-test
          scenario: 'runs auth::stage_auth_status_from with a source holding HOME, PATH and an invented ANTHROPIC_API_KEY, over a fake claude that reports logged in only when it sees that variable'
          rejects: 'a probe environment that filters the key, so loom run refuses a user who signs in with one'
        - id: held-key-is-never-printed
          file: "loom/src/process/sign_in_contract_tests.rs"
          test: "process::sign_in_contract_tests::held_key_is_never_printed"
          runner: cargo-test
          scenario: 'formats a SignInEnv built from an invented key with Debug, and renames it with session_pairs'
          rejects: 'a derived Debug that prints the value, or session_pairs that keep the name ANTHROPIC_API_KEY, which makes an unattended session stop at a question'
        - id: wrapper-passes-the-key-without-a-copy
          file: "loom/src/orchestrator/terminal/launch/wrapper/sign_in_contract_tests.rs"
          test: "orchestrator::terminal::launch::wrapper::sign_in_contract_tests::wrapper_passes_the_key_without_a_copy"
          runner: cargo-test
          scenario: 'runs a generated wrapper under bash with an invented LOOM_CLAUDE_API_KEY and GITHUB_TOKEN in its environment and a claude command that writes its own environment and the arguments of its parent processes to a file'
          rejects: 'a wrapper that drops the key, forwards GITHUB_TOKEN with it, or passes the value as an env -i argument'

    - id: operator-visibility
      name: 'Signals, held merges and quota'
      summary: 'Puts the plan overview back into stage signals, tells the operator when a merge waits on them, and stops polling quota with an expired login.'
      stage_type: standard
      skills: ["loom-rust", "loom-typescript"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Stage operator-visibility of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: plan-overview, merge-guidance, merge-notice (after merge-guidance), web-merge-flag, quota-login, quota-locks (after quota-login). Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: orchestrator::signals::generate::build_embedded_context_with_stage(work_dir: &Path, handoff_file: Option<&str>, stage_id: Option<&str>) returns an EmbeddedContext with plan_overview: Option<String>. git::MergeBlock gains pub fn needs_operator(&self) -> bool. quota::credentials::Account { token: String, plan: Option<String>, expires_at: Option<i64> } without Debug; quota::claude::LoginExpired, an error type; quota::claude::fetch_account(client: &reqwest::blocking::Client, account: &Account, now: i64) -> Result<ProviderQuota>.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/src/orchestrator/signals/generate/overview_contract_tests.rs, loom/src/models/stage/held_block_contract_tests.rs, loom/src/quota/expired_login_contract_tests.rs.
        INVARIANTS: a merge block that clears itself stays automatic; one hold gives one notification however its paths change; the token appears in no error, log or debug output; two processes never both hold the lock at one path; a healthy daemon starts no extra Keychain lookup.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/orchestrator/signals/generate/context.rs"
        - "loom/src/git/merge/tree.rs"
        - "loom/src/models/stage/merge_block.rs"
        - "loom/src/status/data/mod.rs"
        - "loom/src/status/data/collector.rs"
        - "loom/src/status/data/merge_note.rs"
        - "loom/src/status/attention_model.rs"
        - "loom/src/status/attention_model/merge.rs"
        - "loom/src/status/attention_model_tests.rs"
        - "loom/src/commands/status/web/model_tests_stages.rs"
        - "loom/src/orchestrator/core/merge_handler/held_notice.rs"
        - "loom/src/orchestrator/core/merge_handler.rs"
        - "loom/src/orchestrator/core/merge_handler/blocked_retry.rs"
        - "loom/src/orchestrator/core/orchestrator.rs"
        - "web/src/api/schema.ts"
        - "web/src/api/schema.test.ts"
        - "web/dist/**"
        - "loom/src/quota/credentials.rs"
        - "loom/src/quota/credentials_tests.rs"
        - "loom/src/quota/claude.rs"
        - "loom/src/quota/claude_tests.rs"
        - "loom/src/quota/poller.rs"
        - "loom/src/quota/poller_tests.rs"
        - "loom/src/quota/shared.rs"
        - "loom/src/quota/shared_tests.rs"
        - "loom/src/fs/locking.rs"
        - "loom/src/orchestrator/terminal/tmux/viewer/start_lock.rs"
        - "loom/src/orchestrator/signals/generate/overview_contract_tests.rs"
        - "loom/src/models/stage/held_block_contract_tests.rs"
        - "loom/src/quota/expired_login_contract_tests.rs"
        - "loom/src/orchestrator/signals/generate.rs"
        - "loom/src/models/stage/mod.rs"
        - "loom/src/quota/mod.rs"
      units:
        - id: plan-overview
          owns:
            - "loom/src/orchestrator/signals/generate/context.rs"
          brief: "doc/plans/briefs/top-concerns/plan-overview.md"
          lane: "agy helium"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::'
              timeout_secs: 1800
        - id: merge-guidance
          owns:
            - "loom/src/git/merge/tree.rs"
            - "loom/src/models/stage/merge_block.rs"
            - "loom/src/status/data/mod.rs"
            - "loom/src/status/data/collector.rs"
            - "loom/src/status/data/merge_note.rs"
            - "loom/src/status/attention_model.rs"
            - "loom/src/status/attention_model/merge.rs"
            - "loom/src/status/attention_model_tests.rs"
            - "loom/src/commands/status/web/model_tests_stages.rs"
          brief: "doc/plans/briefs/top-concerns/merge-guidance.md"
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib status::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib git::merge::'
              timeout_secs: 1800
        - id: merge-notice
          owns:
            - "loom/src/orchestrator/core/merge_handler/held_notice.rs"
            - "loom/src/orchestrator/core/merge_handler.rs"
            - "loom/src/orchestrator/core/merge_handler/blocked_retry.rs"
            - "loom/src/orchestrator/core/orchestrator.rs"
          brief: "doc/plans/briefs/top-concerns/merge-notice.md"
          after: [merge-guidance]
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::'
              timeout_secs: 1800
        - id: web-merge-flag
          owns:
            - "web/src/api/schema.ts"
            - "web/src/api/schema.test.ts"
            - "web/dist/**"
          brief: "doc/plans/briefs/top-concerns/web-merge-flag.md"
          lane: "haiku"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - command: 'cd web && node_modules/.bin/vitest run src/api/schema.test.ts'
              timeout_secs: 1800
        - id: quota-login
          owns:
            - "loom/src/quota/credentials.rs"
            - "loom/src/quota/credentials_tests.rs"
            - "loom/src/quota/claude.rs"
            - "loom/src/quota/claude_tests.rs"
            - "loom/src/quota/poller.rs"
            - "loom/src/quota/poller_tests.rs"
          brief: "doc/plans/briefs/top-concerns/quota-login.md"
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib quota::'
              timeout_secs: 1800
        - id: quota-locks
          owns:
            - "loom/src/quota/shared.rs"
            - "loom/src/quota/shared_tests.rs"
            - "loom/src/fs/locking.rs"
            - "loom/src/orchestrator/terminal/tmux/viewer/start_lock.rs"
          brief: "doc/plans/briefs/top-concerns/quota-locks.md"
          after: [quota-login]
          lane: "sonnet"
          why: 'several daemons share the lock directory; removing a lock another process is opening gives two holders, and no ordinary test shows it'
          facts: { settled: true, mechanical: false, risk: concurrency }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib quota::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::tmux::viewer::'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib status::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib git::merge::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::merge_handler::'
          timeout_secs: 1800
        - command: 'cd web && node_modules/.bin/vitest run src/api/schema.test.ts'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib quota::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::tmux::viewer::'
          timeout_secs: 1800
        - command: 'cd web && node_modules/.bin/tsc -b --noEmit'
          timeout_secs: 1800
        - command: 'cd web && node_modules/.bin/oxfmt --check src/api/schema.ts src/api/schema.test.ts'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/orchestrator/core/merge_handler.rs"
          pattern: 'self.notice_held_merge('
          literal: true
          description: 'the daemon tick announces a held merge'
        - source: "loom/src/quota/poller.rs"
          pattern: 'claude::fetch_account('
          literal: true
          description: 'the poller fetches through the expiry check'
      contracts:
        - id: overview-survives-a-config-table
          file: "loom/src/orchestrator/signals/generate/overview_contract_tests.rs"
          test: "orchestrator::signals::generate::overview_contract_tests::overview_survives_a_config_table"
          runner: cargo-test
          scenario: 'writes a work directory whose config.toml holds a [plan] table with a source_path, and a plan with an Overview section, then calls build_embedded_context_with_stage'
          rejects: 'a reader that parses the document as a single TOML value, swallows the error and returns no overview'
        - id: operator-blocks-need-the-operator
          file: "loom/src/models/stage/held_block_contract_tests.rs"
          test: "models::stage::held_block_contract_tests::operator_blocks_need_the_operator"
          runner: cargo-test
          scenario: 'calls needs_operator on MergeBlock::UncommittedOverlap, FastForwardRefused and TargetMoved'
          rejects: 'a needs_operator that answers false for FastForwardRefused, or true for TargetMoved, which clears itself'
        - id: expired-token-is-not-sent
          file: "loom/src/quota/expired_login_contract_tests.rs"
          test: "quota::expired_login_contract_tests::expired_token_is_not_sent"
          runner: cargo-test
          scenario: 'calls quota::claude::fetch_account with an Account whose expires_at is one second before now'
          rejects: 'a fetch that sends the expired token and reports the transport or HTTP error instead of LoginExpired'

    - id: reachable-origins
      name: 'Reachable origins'
      summary: 'Lets a check from the program entry point pass through the project library, and warns at planning time about an origin that leads nowhere.'
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Stage reachable-origins of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: package-paths, module-binding, origin-check, origin-examples. Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: context::resolve and the graph types its existing tests use (loom/src/context/resolve/tests_paths_packages.rs shows how to build a graph from file entries; a Cargo.toml entry comes from context::extract::lexical). The two contracts in loom/tests/reachable_origin_contracts.rs run loom plan verify --strict <plan>, and start the binary only through loom_command of loom/tests/test_support, which drops the LOOM_ variables: a direct spawn fails binary_spawn_guard. The warning names the stage, the symbol and the origin, and --strict turns it into a non-zero exit.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/src/context/resolve/own_package_contract_tests.rs, loom/tests/reachable_origin_contracts.rs.
        INVARIANTS: an external crate never resolves to a local file; a local module wins over a package of the same name; other languages resolve as before; the check never warns only because a symbol does not exist yet; a repository without a commit verifies as before.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/context/extract/mod.rs"
        - "loom/src/context/extract/lexical.rs"
        - "loom/src/context/extract/cargo_manifest.rs"
        - "loom/src/context/resolve/paths/mod.rs"
        - "loom/src/context/resolve/paths/rust.rs"
        - "loom/src/context/resolve/paths/packages.rs"
        - "loom/src/context/resolve/record.rs"
        - "loom/src/context/view/identity.rs"
        - "loom/src/context/worktree_graph.rs"
        - "loom/src/context/worktree_graph_tests.rs"
        - "loom/src/context/resolve/tests_paths_packages.rs"
        - "loom/src/context/resolve/bindings.rs"
        - "loom/src/context/resolve/tests_submodule_calls.rs"
        - "loom/src/context/resolve.rs"
        - "loom/src/verify/goal_backward/reachable_origins.rs"
        - "loom/src/verify/goal_backward/reachable_origins_tests.rs"
        - "loom/src/verify/goal_backward/reachable.rs"
        - "loom/src/verify/goal_backward/mod.rs"
        - "loom/src/plan_check/report.rs"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-wiring-test/SKILL.md"
        - "loom/src/context/resolve/own_package_contract_tests.rs"
        - "loom/tests/reachable_origin_contracts.rs"
      units:
        - id: package-paths
          owns:
            - "loom/src/context/extract/mod.rs"
            - "loom/src/context/extract/lexical.rs"
            - "loom/src/context/extract/cargo_manifest.rs"
            - "loom/src/context/resolve/paths/mod.rs"
            - "loom/src/context/resolve/paths/rust.rs"
            - "loom/src/context/resolve/paths/packages.rs"
            - "loom/src/context/resolve/record.rs"
            - "loom/src/context/view/identity.rs"
            - "loom/src/context/worktree_graph.rs"
            - "loom/src/context/worktree_graph_tests.rs"
            - "loom/src/context/resolve/tests_paths_packages.rs"
          brief: "doc/plans/briefs/top-concerns/package-paths.md"
          lane: "sonnet"
          why: 'manifest facts cross the extraction, cache identity and resolution layers, and a missed version bump silently reuses old entries'
          facts: { settled: true, mechanical: false, risk: cross-module }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib context::'
              timeout_secs: 1800
        - id: module-binding
          owns:
            - "loom/src/context/resolve/bindings.rs"
            - "loom/src/context/resolve/tests_submodule_calls.rs"
            - "loom/src/context/resolve.rs"
          brief: "doc/plans/briefs/top-concerns/module-binding.md"
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib context::resolve::'
              timeout_secs: 1800
        - id: origin-check
          owns:
            - "loom/src/verify/goal_backward/reachable_origins.rs"
            - "loom/src/verify/goal_backward/reachable_origins_tests.rs"
            - "loom/src/verify/goal_backward/reachable.rs"
            - "loom/src/verify/goal_backward/mod.rs"
            - "loom/src/plan_check/report.rs"
          brief: "doc/plans/briefs/top-concerns/origin-check.md"
          lane: "sonnet"
          why: 'a warning is sound only when five conditions over the plan and the graph hold together; a false one blocks every author under --strict'
          facts: { settled: true, mechanical: false, risk: cross-module }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_check::'
              timeout_secs: 1800
        - id: origin-examples
          owns:
            - "skills/loom-plan-writer/references/v2-contracts.md"
            - "skills/loom-plan-writer/references/plan-template.md"
            - "skills/loom-wiring-test/SKILL.md"
          brief: "doc/plans/briefs/top-concerns/origin-examples.md"
          lane: "codex luna"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib context::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib context::resolve::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::goal_backward::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_check::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts'
          timeout_secs: 1800
        - command: 'test "$(rg -l "from: main" skills | wc -l)" -eq 0'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test integration binary_spawn_guard'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/plan_check/report.rs"
          pattern: 'reachable_origins::'
          literal: true
          description: 'plan verify runs the origin check'
      contracts:
        - id: own-package-path-resolves
          file: "loom/src/context/resolve/own_package_contract_tests.rs"
          test: "context::resolve::own_package_contract_tests::own_package_path_resolves"
          runner: cargo-test
          scenario: 'builds a graph of a package named my-pkg whose src/main.rs imports my_pkg::cli::run and serde::add, with src/cli.rs defining run'
          rejects: 'a resolver that leaves my_pkg::cli::run external, or one that binds serde::add to a local file of that name'
        - id: dead-end-origin-is-reported
          file: "loom/tests/reachable_origin_contracts.rs"
          test: "dead_end_origin_is_reported"
          runner: cargo-test
          scenario: 'commits a small repository and runs loom plan verify --strict on a version 2 plan whose reachable entry starts at a function that calls nothing, outside the files the stage may write'
          rejects: 'a verify that passes the plan because the entry has non-blank fields'
        - id: origin-the-stage-may-edit-is-silent
          file: "loom/tests/reachable_origin_contracts.rs"
          test: "origin_the_stage_may_edit_is_silent"
          runner: cargo-test
          scenario: 'the same repository, with the origin inside a file listed by a stage the entry depends on'
          rejects: 'a check that warns whenever no path exists yet, which would fail every plan that adds a new symbol'

    - id: owner-disputes
      name: 'One dispute for several stages'
      summary: 'Lets one dispute and one verdict correct every wiring check a single rename broke, instead of one dispute per earlier stage.'
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Stage owner-disputes of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: owners-model, owners-admission (after owners-model), owners-verdict (after owners-model), owners-report. Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: models::dispute::OwnerEntries { stage: String, criterion_indices: Vec<usize> }; CriterionTarget and DisputeKind::Criterion gain more_owners: Vec<OwnerEntries>, beside owner_stage and criterion_indices, which name the first owner. Filing goes through stage_service::handle_dispute_criteria_for_session(work_dir, stage_id, CriterionTarget, reason, None, None, (None, None)); loom/src/daemon/server/dispute_owner_tests.rs shows the owner fixture. A verdict on several owners carries plan_patch {"field":"wiring","stages":[{"stage":"a","patches":[...]}],"reason":"..."}; loom/src/orchestrator/adjudication/tests_owner_wiring.rs shows how a verdict is applied in a test.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/src/stage_service/dispute_owners_contract_tests.rs, loom/src/orchestrator/adjudication/owners_contract_tests.rs.
        INVARIANTS: a dispute with one owner reads, writes and applies exactly as before; nothing is written when any owner is refused; one filing spends one dispute; applying a verdict twice amends each list once; dispute_count still guards against a stale verdict.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/models/dispute_criterion.rs"
        - "loom/src/models/dispute.rs"
        - "loom/src/cli/types_stage_disputes.rs"
        - "loom/src/cli/types_stage_disputes_tests.rs"
        - "loom/src/stage_service/types.rs"
        - "loom/src/daemon/protocol.rs"
        - "loom/src/daemon/protocol_debug.rs"
        - "loom/src/daemon/wire_tests.rs"
        - "loom/src/daemon/server/stage_control.rs"
        - "loom/src/daemon/server/dispute_owner_tests.rs"
        - "loom/src/daemon/server/self_service_tests.rs"
        - "loom/src/daemon/server/tests/self_service_client.rs"
        - "loom/src/commands/stage/dispute_transport.rs"
        - "loom/src/commands/stage/dispute_wording.rs"
        - "loom/src/commands/stage/dispute_criteria_tests.rs"
        - "loom/src/fs/stage_request/apply.rs"
        - "loom/src/fs/stage_request/tests/apply.rs"
        - "loom/src/fs/stage_request/tests/spool.rs"
        - "loom/src/orchestrator/core/inbox_drain/stage_request_dispatch.rs"
        - "loom/src/orchestrator/adjudication/prompt.rs"
        - "loom/src/orchestrator/adjudication/verdict_indices_contract_tests.rs"
        - "loom/src/orchestrator/adjudication/prompt/tests_owner.rs"
        - "loom/src/orchestrator/adjudication/tests_owner_wiring.rs"
        - "loom/src/stage_service/dispute.rs"
        - "loom/src/stage_service/dispute_owners.rs"
        - "loom/src/stage_service/mod.rs"
        - "loom/src/orchestrator/adjudication/mod.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_owners.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_entry.rs"
        - "loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs"
        - "loom/src/orchestrator/adjudication/verdict.rs"
        - "loom/src/orchestrator/adjudication/verdict_owners.rs"
        - "loom/src/orchestrator/adjudication/plan_patch.rs"
        - "loom/src/orchestrator/adjudication/apply.rs"
        - "loom/src/orchestrator/adjudication/apply_accept.rs"
        - "loom/src/orchestrator/adjudication/apply_kinds.rs"
        - "loom/src/verify/completion/aggregated.rs"
        - "loom/src/verify/completion/complete_verification_v2.rs"
        - "loom/src/commands/stage/verdict_wait/report.rs"
        - "loom/src/commands/stage/verdict_wait/amended.rs"
        - "loom/src/commands/stage/verdict_wait.rs"
        - "loom/src/stage_service/dispute_owners_contract_tests.rs"
        - "loom/src/orchestrator/adjudication/owners_contract_tests.rs"
      units:
        - id: owners-model
          owns:
            - "loom/src/models/dispute_criterion.rs"
            - "loom/src/models/dispute.rs"
            - "loom/src/cli/types_stage_disputes.rs"
            - "loom/src/cli/types_stage_disputes_tests.rs"
            - "loom/src/stage_service/types.rs"
            - "loom/src/daemon/protocol.rs"
            - "loom/src/daemon/protocol_debug.rs"
            - "loom/src/daemon/wire_tests.rs"
            - "loom/src/daemon/server/stage_control.rs"
            - "loom/src/daemon/server/dispute_owner_tests.rs"
            - "loom/src/daemon/server/self_service_tests.rs"
            - "loom/src/daemon/server/tests/self_service_client.rs"
            - "loom/src/commands/stage/dispute_transport.rs"
            - "loom/src/commands/stage/dispute_wording.rs"
            - "loom/src/commands/stage/dispute_criteria_tests.rs"
            - "loom/src/fs/stage_request/apply.rs"
            - "loom/src/fs/stage_request/tests/apply.rs"
            - "loom/src/fs/stage_request/tests/spool.rs"
            - "loom/src/orchestrator/core/inbox_drain/stage_request_dispatch.rs"
            - "loom/src/orchestrator/adjudication/prompt.rs"
            - "loom/src/orchestrator/adjudication/verdict_indices_contract_tests.rs"
            - "loom/src/orchestrator/adjudication/prompt/tests_owner.rs"
            - "loom/src/orchestrator/adjudication/tests_owner_wiring.rs"
          brief: "doc/plans/briefs/top-concerns/owners-model.md"
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib cli::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib fs::stage_request::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::'
              timeout_secs: 1800
        - id: owners-admission
          owns:
            - "loom/src/stage_service/dispute.rs"
            - "loom/src/stage_service/dispute_owners.rs"
            - "loom/src/stage_service/mod.rs"
            - "loom/src/daemon/server/dispute_owner_tests.rs"
          brief: "doc/plans/briefs/top-concerns/owners-admission.md"
          after: [owners-model]
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib stage_service::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::server::'
              timeout_secs: 1800
        - id: owners-verdict
          owns:
            - "loom/src/orchestrator/adjudication/mod.rs"
            - "loom/src/orchestrator/adjudication/prompt.rs"
            - "loom/src/orchestrator/adjudication/prompt/criterion_owners.rs"
            - "loom/src/orchestrator/adjudication/prompt/criterion_entry.rs"
            - "loom/src/orchestrator/adjudication/prompt/criterion_reachable.rs"
            - "loom/src/orchestrator/adjudication/prompt/tests_owner.rs"
            - "loom/src/orchestrator/adjudication/verdict.rs"
            - "loom/src/orchestrator/adjudication/verdict_owners.rs"
            - "loom/src/orchestrator/adjudication/plan_patch.rs"
            - "loom/src/orchestrator/adjudication/apply.rs"
            - "loom/src/orchestrator/adjudication/apply_accept.rs"
            - "loom/src/orchestrator/adjudication/apply_kinds.rs"
            - "loom/src/orchestrator/adjudication/tests_owner_wiring.rs"
          brief: "doc/plans/briefs/top-concerns/owners-verdict.md"
          after: [owners-model]
          lane: "sonnet"
          why: 'the verdict crosses recording, replay after a crash and the amendment log, and every existing guard must hold for each part'
          facts: { settled: true, mechanical: false, risk: cross-module }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::'
              timeout_secs: 1800
        - id: owners-report
          owns:
            - "loom/src/verify/completion/aggregated.rs"
            - "loom/src/verify/completion/complete_verification_v2.rs"
            - "loom/src/commands/stage/verdict_wait/report.rs"
            - "loom/src/commands/stage/verdict_wait/amended.rs"
            - "loom/src/commands/stage/verdict_wait.rs"
          brief: "doc/plans/briefs/top-concerns/owners-report.md"
          lane: "agy helium"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::completion::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::stage::'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib cli::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib fs::stage_request::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib stage_service::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib daemon::server::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::completion::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::stage::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/orchestrator/adjudication/verdict.rs"
          pattern: 'verdict_owners::'
          literal: true
          description: 'the verdict check handles several owners'
      contracts:
        - id: bad-second-owner-writes-nothing
          file: "loom/src/stage_service/dispute_owners_contract_tests.rs"
          test: "stage_service::dispute_owners_contract_tests::bad_second_owner_writes_nothing"
          runner: cargo-test
          scenario: 'an integration-verify stage files one wiring dispute naming two completed, merged owners, the second with an index past the end of its list'
          rejects: 'an admission that checks only the first owner and records the dispute'
        - id: two-owners-spend-one-dispute
          file: "loom/src/stage_service/dispute_owners_contract_tests.rs"
          test: "stage_service::dispute_owners_contract_tests::two_owners_spend_one_dispute"
          runner: cargo-test
          scenario: 'the same stage files one dispute naming valid entries of two owners'
          rejects: 'a filing that is split into one dispute per owner and raises dispute_count by two'
        - id: one-accept-amends-both-owners
          file: "loom/src/orchestrator/adjudication/owners_contract_tests.rs"
          test: "orchestrator::adjudication::owners_contract_tests::one_accept_amends_both_owners"
          runner: cargo-test
          scenario: 'applies one accepted verdict whose plan_patch has a stages list with a replacement for each of two owners, then applies it again'
          rejects: 'an apply that amends only the first owner, or that amends a list twice on the replay'

    - id: review-and-input
      name: 'Reviews, returned text and Swift'
      summary: 'Keeps review findings when a scope names an unchanged file, keeps a planner user''s text until the browser has it, and counts Swift Testing tests.'
      stage_type: standard
      skills: ["loom-rust", "loom-swift"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Stage review-and-input of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: scoped-review, returned-input, swift-totals. Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: verify::review::store::ReviewRound gains dropped_scope: Vec<String>; loom/src/commands/hook/review_harvest_scope_tests.rs shows how a review is harvested in a test. The planner hub gains pub fn opened(&self, conn: &ConnCtx), called once the open frames are written; loom/src/plan_server/chat/tests_returned.rs shows the returned-text fixtures. testrun::adapters::swift_test::ADAPTER.parse(&RunOutput) -> RunSummary with executed: Option<u64> and failed.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/src/commands/hook/dropped_scope_contract_tests.rs, loom/src/plan_server/chat/returned_open_contract_tests.rs, loom/src/testrun/adapters/swift_test/totals_contract_tests.rs.
        INVARIANTS: a scoped round never counts as an unscoped one, whatever is left of its scope; a dropped path gives no coverage; returned text is delivered at least once and never to two tabs at a time; hosted mode delivers none; zero tests in both Swift libraries still reads as zero.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/commands/hook/review_harvest_scope.rs"
        - "loom/src/commands/hook/review_harvest_scope_tests.rs"
        - "loom/src/commands/hook/review_harvest.rs"
        - "loom/src/commands/hook/reviewer_model.rs"
        - "loom/src/verify/review/report.rs"
        - "loom/src/verify/review/store.rs"
        - "loom/src/commands/stage/review_status.rs"
        - "loom/src/commands/stage/review_status_tests.rs"
        - "loom/src/commands/usage/run_evidence_tests.rs"
        - "loom/src/commands/verify_timing_iv_tests.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/daemon/server/dispute_kinds_tests.rs"
        - "loom/src/daemon/server/observer_tests.rs"
        - "loom/src/host_verify/tests_complete_support.rs"
        - "loom/src/orchestrator/adjudication/apply_kinds_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/tests_merge_handback.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
        - "loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"
        - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
        - "loom/src/plan_stats/build/contract_tests.rs"
        - "loom/src/plan_stats/tests_files.rs"
        - "loom/src/verify/review/churn_tests.rs"
        - "loom/src/verify/review/coverage_contract_tests.rs"
        - "loom/src/verify/review/coverage_tests.rs"
        - "loom/src/verify/review/gate.rs"
        - "loom/src/verify/review/gate_base_move_tests.rs"
        - "loom/src/verify/review/gate_scoped_contract_tests.rs"
        - "loom/src/verify/review/store_tests.rs"
        - "loom/tests/adjudication_e2e/kinds.rs"
        - "loom/tests/check_timing_gate_contracts.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "loom/tests/retry_bounds_contracts.rs"
        - "loom/tests/review_cap_agreement_contracts.rs"
        - "loom/tests/review_severity_contracts.rs"
        - "loom/tests/usage_evidence_contracts/support.rs"
        - "agents/loom-code-reviewer.md"
        - "loom/src/plan_server/ws/hub.rs"
        - "loom/src/plan_server/ws/conn.rs"
        - "loom/src/plan_server/chat/returned.rs"
        - "loom/src/plan_server/chat/publish.rs"
        - "loom/src/plan_server/chat/tests.rs"
        - "loom/src/plan_server/chat/tests_returned.rs"
        - "loom/src/plan_server/chat/returned_contract_tests.rs"
        - "loom/src/plan_server/collab/rooms/tests/solo_restart.rs"
        - "loom/src/testrun/adapters/swift_test.rs"
        - "loom/src/testrun/adapters/swift_test/failed.rs"
        - "loom/src/testrun/adapters/swift_test/failed_tests.rs"
        - "loom/src/testrun/fixtures/swift-test/PROVENANCE.md"
        - "skills/loom-swift/SKILL.md"
        - "loom/src/commands/hook/dropped_scope_contract_tests.rs"
        - "loom/src/plan_server/chat/returned_open_contract_tests.rs"
        - "loom/src/testrun/adapters/swift_test/totals_contract_tests.rs"
        - "loom/src/commands/hook/mod.rs"
        - "loom/src/plan_server/chat/mod.rs"
      units:
        - id: scoped-review
          owns:
            - "loom/src/commands/hook/review_harvest_scope.rs"
            - "loom/src/commands/hook/review_harvest_scope_tests.rs"
            - "loom/src/commands/hook/review_harvest.rs"
            - "loom/src/commands/hook/reviewer_model.rs"
            - "loom/src/verify/review/report.rs"
            - "loom/src/verify/review/store.rs"
            - "loom/src/commands/stage/review_status.rs"
            - "loom/src/commands/stage/review_status_tests.rs"
            - "loom/src/commands/usage/run_evidence_tests.rs"
            - "loom/src/commands/verify_timing_iv_tests.rs"
            - "loom/src/commands/verify_timing_tests.rs"
            - "loom/src/daemon/server/dispute_kinds_tests.rs"
            - "loom/src/daemon/server/observer_tests.rs"
            - "loom/src/host_verify/tests_complete_support.rs"
            - "loom/src/orchestrator/adjudication/apply_kinds_tests.rs"
            - "loom/src/orchestrator/core/inbox_drain/tests_merge_handback.rs"
            - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
            - "loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs"
            - "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"
            - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
            - "loom/src/plan_stats/build/contract_tests.rs"
            - "loom/src/plan_stats/tests_files.rs"
            - "loom/src/verify/review/churn_tests.rs"
            - "loom/src/verify/review/coverage_contract_tests.rs"
            - "loom/src/verify/review/coverage_tests.rs"
            - "loom/src/verify/review/gate.rs"
            - "loom/src/verify/review/gate_base_move_tests.rs"
            - "loom/src/verify/review/gate_scoped_contract_tests.rs"
            - "loom/src/verify/review/store_tests.rs"
            - "loom/tests/adjudication_e2e/kinds.rs"
            - "loom/tests/check_timing_gate_contracts.rs"
            - "loom/tests/host_verification_e2e.rs"
            - "loom/tests/retry_bounds_contracts.rs"
            - "loom/tests/review_cap_agreement_contracts.rs"
            - "loom/tests/review_severity_contracts.rs"
            - "loom/tests/usage_evidence_contracts/support.rs"
            - "agents/loom-code-reviewer.md"
          brief: "doc/plans/briefs/top-concerns/scoped-review.md"
          lane: "codex terra"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::hook::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::review::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --no-run --lib --test adjudication_e2e --test check_timing_gate_contracts --test host_verification_e2e --test retry_bounds_contracts --test review_cap_agreement_contracts --test review_severity_contracts --test usage_evidence_contracts'
              timeout_secs: 1800
        - id: returned-input
          owns:
            - "loom/src/plan_server/ws/hub.rs"
            - "loom/src/plan_server/ws/conn.rs"
            - "loom/src/plan_server/chat/returned.rs"
            - "loom/src/plan_server/chat/publish.rs"
            - "loom/src/plan_server/chat/tests.rs"
            - "loom/src/plan_server/chat/tests_returned.rs"
            - "loom/src/plan_server/chat/returned_contract_tests.rs"
            - "loom/src/plan_server/collab/rooms/tests/solo_restart.rs"
          brief: "doc/plans/briefs/top-concerns/returned-input.md"
          lane: "sonnet"
          why: 'two tabs, a dropped socket and a concurrent return race over one list, and a duplicate is as visible to the user as a loss'
          facts: { settled: true, mechanical: false, risk: concurrency }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::ws::'
              timeout_secs: 1800
        - id: swift-totals
          owns:
            - "loom/src/testrun/adapters/swift_test.rs"
            - "loom/src/testrun/adapters/swift_test/failed.rs"
            - "loom/src/testrun/adapters/swift_test/failed_tests.rs"
            - "loom/src/testrun/fixtures/swift-test/PROVENANCE.md"
            - "skills/loom-swift/SKILL.md"
          brief: "doc/plans/briefs/top-concerns/swift-totals.md"
          lane: "agy helium"
          facts: { settled: true, mechanical: false, risk: none }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib testrun::'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::hook::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib verify::review::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --no-run --lib --test adjudication_e2e --test check_timing_gate_contracts --test host_verification_e2e --test retry_bounds_contracts --test review_cap_agreement_contracts --test review_severity_contracts --test usage_evidence_contracts'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib plan_server::ws::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib testrun::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --no-run --all-targets'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/plan_server/ws/conn.rs"
          pattern: 'hub.opened('
          literal: true
          description: 'the socket reports its open frames as written'
        - source: "loom/src/plan_server/chat/publish.rs"
          pattern: 'on_opened('
          literal: true
          description: 'the chat removes returned text only then'
      contracts:
        - id: unchanged-scope-path-keeps-findings
          file: "loom/src/commands/hook/dropped_scope_contract_tests.rs"
          test: "commands::hook::dropped_scope_contract_tests::unchanged_scope_path_keeps_findings"
          runner: cargo-test
          scenario: 'harvests a scoped review whose only scope path is a file the stage did not change, with one finding'
          rejects: 'a harvest that records the round as malformed, or one that stores no scope at all so the round counts as unscoped'
        - id: failed-open-keeps-the-text
          file: "loom/src/plan_server/chat/returned_open_contract_tests.rs"
          test: "plan_server::chat::returned_open_contract_tests::failed_open_keeps_the_text"
          runner: cargo-test
          scenario: 'returns text to a browser with no open tab, collects the open frames of a new connection, closes it before the frames are reported written, then opens a second connection'
          rejects: 'an open hook that removes the text when it builds the frame'
        - id: swift-testing-run-is-counted
          file: "loom/src/testrun/adapters/swift_test/totals_contract_tests.rs"
          test: "testrun::adapters::swift_test::totals_contract_tests::swift_testing_run_is_counted"
          runner: cargo-test
          scenario: 'parses output holding Executed 0 tests and a passing Test run with 2 tests line, exit code 0'
          rejects: 'a parser that reads only the XCTest total and reports that no test ran'

    - id: confined-launch
      name: 'Confined bootstrap and submodules'
      summary: 'Runs loom knowledge bootstrap under the same restrictions as a stage session, and stops a stage from writing the git configuration of submodules.'
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: [api-key-sign-in]
      description: |
        Stage confined-launch of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). The defects, decisions and exact edits are in doc/plans/briefs/top-concerns/: common.md first, then one brief per unit.
        Use parallel subagents and skills to maximize performance.
        UNITS: operator-capsule, bootstrap-confine (after operator-capsule), submodule-deny, bootstrap-fixtures (after bootstrap-confine). Owned paths are disjoint, or ordered by after. The units compile one crate, so a check can fail on a neighbour's half-made edit: read the failing file before acting on it.
        PATHS: working_dir is the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        PUBLIC SURFACE for the contract writer: the first contract uses only the loom binary, started through loom_command of loom/tests/test_support, which drops the LOOM_ variables; a direct spawn fails binary_spawn_guard. The refusal is a non-zero exit, and the fake claude records no session. The submodule contract goes through the function that builds the session denies, as loom/src/sandbox/control_surfaces/tests_session_denies.rs does, and reads deny_write and edit for the shared git directory's modules path. This stage depends on a merged stage, so a contract must build at the base: name no symbol this stage adds. Neither contract starts a sandbox.
        The contract writer, a companion session, writes the contracts as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        CONTRACT FILES, off limits to every unit and to the stage session: loom/tests/bootstrap_confinement_contracts.rs, loom/src/sandbox/control_surfaces/modules_contract_tests.rs.
        INVARIANTS: a session never starts unconfined when the capsule cannot be made; bootstrap works with every sign-in mode that works today, an API key included; no secret reaches the agent's commands or the dry-run output; loom pressure starts as before; a linked worktree keeps write access to its own submodule directories; no deny names a path that does not exist.
        LANE: Claude only, because each unit is a security boundary. The user asked for the cheapest capable tier: one unit is on opus, the others on sonnet.
        LEDGER: no unit adds or raises a row in loom/maintainability-baseline.txt; the commit hook may lower one.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too, and a stale-knowledge note for a knowledge section the change contradicts. NEVER loom knowledge in this stage; NEVER Claude Code auto-memory.
      files:
        - "loom/src/orchestrator/terminal/launch/prepare/operator.rs"
        - "loom/src/orchestrator/terminal/launch/prepare.rs"
        - "loom/src/orchestrator/terminal/launch/mod.rs"
        - "loom/src/claude.rs"
        - "loom/src/claude/session.rs"
        - "loom/src/claude/session/stall_tests.rs"
        - "loom/src/commands/knowledge/bootstrap/mod.rs"
        - "loom/src/commands/knowledge/bootstrap/confine.rs"
        - "loom/src/commands/knowledge/bootstrap/prompt.rs"
        - "loom/src/commands/knowledge/bootstrap/tests.rs"
        - "loom/src/sandbox/control_surfaces/session_denies.rs"
        - "loom/src/sandbox/control_surfaces/tests_session_denies.rs"
        - "loom/tests/integration/knowledge_bootstrap.rs"
        - "loom/tests/integration/knowledge_bootstrap_support.rs"
        - "loom/tests/foreground_timeout_contracts.rs"
        - "loom/tests/bootstrap_confinement_contracts.rs"
        - "loom/src/sandbox/control_surfaces/modules_contract_tests.rs"
        - "loom/src/sandbox/control_surfaces.rs"
      units:
        - id: operator-capsule
          owns:
            - "loom/src/orchestrator/terminal/launch/prepare/operator.rs"
            - "loom/src/orchestrator/terminal/launch/prepare.rs"
            - "loom/src/orchestrator/terminal/launch/mod.rs"
            - "loom/src/claude.rs"
            - "loom/src/claude/session.rs"
            - "loom/src/claude/session/stall_tests.rs"
          brief: "doc/plans/briefs/top-concerns/operator-capsule.md"
          lane: "opus"
          why: 'it decides what a session may write and which secrets it sees; a wrong grant passes every ordinary test'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib claude::'
              timeout_secs: 1800
        - id: bootstrap-confine
          owns:
            - "loom/src/commands/knowledge/bootstrap/mod.rs"
            - "loom/src/commands/knowledge/bootstrap/confine.rs"
            - "loom/src/commands/knowledge/bootstrap/prompt.rs"
            - "loom/src/commands/knowledge/bootstrap/tests.rs"
          brief: "doc/plans/briefs/top-concerns/bootstrap-confine.md"
          after: [operator-capsule]
          lane: "sonnet"
          why: 'the completion marker moves out of a directory the capsule denies, and a failed preparation must never fall back to an unconfined session'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::bootstrap::'
              timeout_secs: 1800
        - id: submodule-deny
          owns:
            - "loom/src/sandbox/control_surfaces/session_denies.rs"
            - "loom/src/sandbox/control_surfaces/tests_session_denies.rs"
          brief: "doc/plans/briefs/top-concerns/submodule-deny.md"
          lane: "sonnet"
          why: 'a sandbox boundary where the obvious fix, denying the directory only when it exists, leaves the hole open'
          facts: { settled: true, mechanical: false, risk: security }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --lib sandbox::'
              timeout_secs: 1800
        - id: bootstrap-fixtures
          owns:
            - "loom/tests/integration/knowledge_bootstrap.rs"
            - "loom/tests/integration/knowledge_bootstrap_support.rs"
            - "loom/tests/foreground_timeout_contracts.rs"
          brief: "doc/plans/briefs/top-concerns/bootstrap-fixtures.md"
          after: [bootstrap-confine]
          lane: "sonnet"
          why: 'a fake Claude must satisfy the capsule probe, a cleared environment and a moved marker at once, which takes iteration on failing tests'
          facts: { settled: true, mechanical: false, risk: cross-module }
          check:
            - command: 'cargo test --manifest-path loom/Cargo.toml --test integration knowledge_bootstrap'
              timeout_secs: 1800
            - command: 'cargo test --manifest-path loom/Cargo.toml --test foreground_timeout_contracts'
              timeout_secs: 1800
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib orchestrator::terminal::launch::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib claude::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::bootstrap::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --lib sandbox::'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test integration knowledge_bootstrap'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test foreground_timeout_contracts'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test maintainability'
          timeout_secs: 1800
        - command: 'cargo test --manifest-path loom/Cargo.toml --test file_shape_contracts'
          timeout_secs: 1800
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - command: 'cargo fmt --manifest-path loom/Cargo.toml --check'
          timeout_secs: 1800
      wiring:
        - source: "loom/src/commands/knowledge/bootstrap/*.rs"
          pattern: 'run_foreground_isolated('
          literal: true
          description: 'bootstrap starts Claude through the isolated launcher'
        - source: "loom/src/commands/knowledge/bootstrap/*.rs"
          pattern: 'prepare_operator_capsule('
          literal: true
          description: 'bootstrap prepares a capsule'
      contracts:
        - id: bootstrap-refuses-an-unconfinable-claude
          file: "loom/tests/bootstrap_confinement_contracts.rs"
          test: "bootstrap_refuses_an_unconfinable_claude"
          runner: cargo-test
          scenario: 'runs loom knowledge bootstrap in a small committed repository with a fake claude whose help lists none of the capsule flags and which records every run that is not a help or version query'
          rejects: 'a bootstrap that starts the session anyway, without loom''s restrictions'
        - id: absent-modules-directory-is-denied
          file: "loom/src/sandbox/control_surfaces/modules_contract_tests.rs"
          test: "sandbox::control_surfaces::modules_contract_tests::absent_modules_directory_is_denied"
          runner: cargo-test
          scenario: 'builds the session denies for a linked worktree of a repository that has no submodule and no modules directory'
          rejects: 'a deny added only when the modules directory already exists, so the session can create it'

    - id: integration-verify
      name: 'Integration verification'
      summary: 'Confirms on the merged tree that API key sign-in and all ten fixes work together, the full suite passes and reviewers found nothing open.'
      stage_type: integration-verify
      skills: ["loom-rust"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: [api-key-sign-in, operator-visibility, reachable-origins, owner-disputes, review-and-input, confined-launch]
      description: |
        Final verification of doc/plans/PLAN-top-concerns.md (IN_PROGRESS- once running). Verify that each fix is wired in and works, beyond the tests passing.
        Use parallel subagents and skills to maximize performance.
        Follow doc/plans/briefs/top-concerns/integration-verify.md: the functional proofs, the three reviewers and the logic prober, and the expected integrity events.
        BUILD AND TEST with zero tolerance: every acceptance command below; nothing is pre-existing.
        Fix or dispute every finding; never defer one. Weigh every pending reviewer suggestion; resolve each one implemented with loom memory resolve.
        A fix that changes a file under web/src ends with: cd web && bun run build.
        MEMORY: record discoveries via loom memory, a stale-knowledge note for each knowledge section the merged tree contradicts, and one note for each of the ten fixes saying whether it works on the merged tree: knowledge-distill deletes a concern only on that evidence. NEVER loom knowledge here; NEVER Claude Code auto-memory.
      files:
        - "loom/src/**"
        - "loom/tests/**"
        - "loom/maintainability-baseline.txt"
        - "web/src/**"
        - "web/dist/**"
        - "skills/**"
        - "agents/**"
      acceptance:
        - command: 'cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast'
          timeout_secs: 3600
          stdout_contains: ["stage_probe_sees_an_api_key ... ok", "held_key_is_never_printed ... ok", "wrapper_passes_the_key_without_a_copy ... ok", "overview_survives_a_config_table ... ok", "operator_blocks_need_the_operator ... ok", "expired_token_is_not_sent ... ok", "own_package_path_resolves ... ok", "dead_end_origin_is_reported ... ok", "origin_the_stage_may_edit_is_silent ... ok", "bad_second_owner_writes_nothing ... ok", "two_owners_spend_one_dispute ... ok", "one_accept_amends_both_owners ... ok", "unchanged_scope_path_keeps_findings ... ok", "failed_open_keeps_the_text ... ok", "swift_testing_run_is_counted ... ok", "bootstrap_refuses_an_unconfinable_claude ... ok", "absent_modules_directory_is_denied ... ok"]
        - command: 'cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1'
          timeout_secs: 1200
        - command: 'cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings'
          timeout_secs: 1800
        - 'cargo fmt --manifest-path loom/Cargo.toml --check'
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: 'cd web && node_modules/.bin/vitest run'
          timeout_secs: 900
        - command: 'cd web && node_modules/.bin/tsc -b --noEmit'
          timeout_secs: 900
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/web-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir > /dev/null && diff -r -x .source-hash "$d" dist && rm -rf "$d"'
          timeout_secs: 600
          description: 'web/dist is what the merged web source builds'

    - id: knowledge-distill
      name: 'Knowledge distillation'
      summary: 'Removes the fixed and outdated concerns from the knowledge base and records what the fixes changed about how loom works.'
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: [integration-verify]
      description: |
        Curate this plan's memories into permanent knowledge. SINGLE-AGENT: spawn no subagents. NEVER Claude Code auto-memory.
        Follow doc/plans/briefs/top-concerns/knowledge-distill.md, sections A to E, in this order: corrections from loom memory pending --group; A, delete the concerns this plan fixed, each only when integration-verify recorded that the fix works; B, confirm and delete the entries found stale while planning; C, write what changed as current behaviour in architecture, conventions and mistakes, never as a concern; D, README and skills/loom-usage/SKILL.md; E, receipts.
        Write knowledge only through the loom knowledge CLI; remove an emptied topic file with git rm and run loom knowledge sync.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it.
        Every memory entry taken into knowledge gets loom memory resolve <id> with its outcome; finish with loom memory pending --strict.
      files:
        - "doc/loom/knowledge/**"
        - "README.md"
        - "skills/loom-usage/SKILL.md"
      acceptance:
        - 'loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt'
        - 'loom memory pending --strict'
        - command: 'test ! -e doc/loom/knowledge/concerns/claude-quota-poller.md && test ! -e doc/loom/knowledge/concerns/verification-gate-bugs.md && test ! -e doc/loom/knowledge/concerns/unpassable-reachable-entries.md'
          description: 'the three topics whose every entry is fixed are gone'
        - command: 'rg -n "read_plan_overview|knowledge bootstrap. runs unconfined|Hold a Merge Until an Operator Acts|Library Crate" doc/loom/knowledge/concerns doc/loom/knowledge/concerns.md; test $? -eq 1'
          description: 'no concern still describes a fixed defect'
```

<!-- END loom METADATA -->

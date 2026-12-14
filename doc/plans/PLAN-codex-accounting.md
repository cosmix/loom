# Plan: Codex Token Accounting and Live Model Share

Implements: none

## Overview

During a run where Codex workers did most of the implementation, the live dashboard showed the
three Codex models at 17%, 1% and 1%. `doc/INVESTIGATION-agy-2026-12-14-codex-accounting.md`
named the causes; four read-only validation passes against revision `eac37ed83` and the installed
`codex-cli 0.177.4` confirmed most of them and corrected the rest (table below). This plan fixes
the confirmed ones: a Codex rollout that is missing on its first lookup is retried within seconds
instead of after ten minutes, a run that stops without success still gets a final token scan,
native workers stop spawning child threads loom cannot attribute, the live "By model" share is
computed from cost-weighted tokens in the web dashboard and the TUI, and the smaller defects
around them (a silent TUI cut, a misleading web label, an unchecked `loom ask` model, doctrine
text that omits `gpt-6.3-astra`) are closed.

## Goals

- A Codex thread whose rollout appears after the first lookup is counted on the next retry: 5 s
  after the first miss, backing off to one lookup per 60 s.
- A run that ends `Incomplete` or with a finalization failure refreshes `checkpoint.json` and
  `flow.json` once more and still publishes no plan statistics.
- Native Codex workers launch `codex app-server` with `multi_agent` disabled.
- The by-model totals of a native worker never fall under `unknown` or a missing effort when its
  manifest names both.
- Web and TUI rank and size models by cost-weighted tokens (input 1, cache write 1.25, output 5,
  cache read 0.1); the web table also shows Output and Cache write.
- The TUI block says how many models it hides; the web row for a started thread without a rollout
  reads `awaiting rollout`.
- `loom ask --backend codex --model` accepts only listed Codex models.
- Signal text, tests and the README name `gpt-6.3-astra` wherever they name `gpt-6-luna`.
- Implementation runs on sonnet and haiku workers only; the stage licenses no codex lane and
  needs no opus worker.

Non-goals, each recorded as a concern by the knowledge-distill stage:

- Reading a running macOS worker's rollout from its private Codex home. It stays invisible until
  the boundary's reclaim; with the new retry it is counted within 60 s of that.
- Following `session_meta.payload.parent_thread_id` to count child threads (guardian reviews)
  that Codex may still write with `multi_agent` off.
- Checking the model Codex reports in its `thread/start` reply against the requested one; whether
  the reply carries a model is not established.

## Validation Results

| Finding | Verdict | What the plan does |
| --- | --- | --- |
| A1 600 s miss cache, no scan on a stopped run, test blind spot, web `no thread` label | Confirmed in full | Fixed (W1, W4) |
| A1 live macOS private-root reads, persisting `/thread/path` | Confirmed as a limitation the code documents | Deferred; the two knowledge files that claim it works are corrected |
| A2 native workers leave `multi_agent` on | Confirmed; `codex features list` shows it on by default, and `codex app-server --disable multi_agent --listen stdio://` starts | Fixed (W2) |
| A2 child threads dropped as foreign rows | Confirmed; 8 of 12 sampled rollouts are children carrying `parent_thread_id` | Deferred |
| A3 live parser ignores `token_usage_record` | Confirmed, and harmful to "fix": every sampled rollout carries one record per `token_count`, so parsing both would double count | No change; the stale knowledge sentence is corrected |
| A3 `model_name` and nested `cached_tokens` fallbacks | Confirmed in code, absent from every sampled rollout | No change |
| A3 by-model totals lack the native unit fallback | Confirmed | Fixed (W1) |
| A3 `archived_sessions` not walked | Confirmed; the directory exists on the sampled host | Fixed (W1) |
| A3 stage list from sessions only, `CODEX_HOME` ignored | Confirmed, no failure shown | No change |
| A4 TUI cut at 10 rows with no indicator | Confirmed | Fixed (W3) |
| M1 share from unweighted fresh tokens | Confirmed; in this repository's last run cache writes are 84.95% of Claude's fresh tokens | Fixed (W3, W4) |
| B1 `thread/start` reply read for the id only | Confirmed; no evidence the reply names a model | Deferred |
| B2 astra missing from doctrine text | Confirmed, plus `README.md:1420` and four knowledge files the investigation missed | Fixed (W2, knowledge-distill) |
| B3 `loom ask` passes any Codex model | Confirmed | Fixed (W2) |

Two citations in the investigation were wrong and are not relied on: the web component has no row
cap of its own (the 24-row cap is `MAX_MODEL_ROWS` in `loom/src/tokens/model.rs`), and
`sanitize_token_flow.rs` lives under `loom/src/status/data/`.

## Decisions

- **Backoff, with no terminal-phase signal.** The retry delay after `m` misses in a row is
  `min(5 * 2^(m-1), 60)` seconds. Clearing a miss when the invocation goes terminal would need the
  folded phase carried into the tracker; a 60 s ceiling gives the same result within a minute and
  costs one directory walk per minute for a thread that never writes a rollout.
- **`#[serde(default)]` on the two new checkpoint fields** (`ThreadLookup.misses`,
  `NativeUnit.model`) and no `CHECKPOINT_VERSION` bump: a version mismatch discards the whole
  checkpoint of a running plan.
- **`token_count` stays the only usage line the live tracker reads.**
- **One shared argument list** for the Linux and macOS launch paths
  (`native_worker::boundary::APP_SERVER_ARGS`), so the two cannot drift.
- **The share is weighted on both surfaces, with no toggle.** The right-hand numbers stay raw
  token counts.
- **No knowledge-bootstrap stage.** `doc/loom/knowledge/` already maps this codebase and the
  seams were read while planning.

## Execution Diagram

```mermaid
graph LR
    codex-accounting --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. codex-accounting

One stage. Stage Necessity Test: no piece needs another's code merged first (Q1 no), the four
file sets are disjoint (Q2 no), nothing needs a checkpoint before later work (Q3 no), and the
whole change is about twenty-five files (Q4 no).

Workers:

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-discovery-and-final-scan | Miss backoff, archived rollouts, native-unit fallback, final scan on a stopped run | sonnet | loom/src/tokens/discover.rs, loom/src/tokens/discover_tests.rs, loom/src/tokens/discover_native_tests.rs, loom/src/tokens/accumulate.rs, loom/src/tokens/accumulate_tests_models.rs, loom/src/tokens/flow_build_tests.rs, loom/src/tokens/checkpoint_tests.rs, loom/src/daemon/server/orchestrator.rs, loom/src/daemon/server/orchestrator_tests.rs | loom/src/tokens/tracker.rs (read-only) | doc/plans/briefs/codex-accounting/codex-accounting/w1-discovery-and-final-scan.md |
| w2-launch-ask-doctrine | Launch flag, `loom ask` model check, astra in doctrine text and README | haiku | loom/src/native_worker/boundary/mod.rs, loom/src/native_worker/boundary/linux.rs, loom/src/native_worker/boundary/codex_home_tests.rs, loom/src/commands/ask/mod.rs, loom/src/orchestrator/signals/format/codex.rs, loom/src/orchestrator/signals/format/codex_native.rs, loom/src/orchestrator/signals/format/sections/semi_stable.rs, loom/src/orchestrator/signals/tests_doctrine.rs, README.md | loom/src/codex.rs (read-only) | doc/plans/briefs/codex-accounting/codex-accounting/w2-launch-ask-doctrine.md |
| w3-tui-model-block | `TokenUsage::weighted`, weighted TUI share, hidden-model line | sonnet | loom/src/tokens/model.rs, loom/src/tokens/model_tests.rs, loom/src/commands/status/ui/tui/ledger/tokens_models.rs, loom/src/commands/status/ui/tui/ledger/tokens_models_tests.rs, loom/src/commands/status/ui/tui/ledger/tokens_pane_models_tests.rs | design brief quoted in the brief | doc/plans/briefs/codex-accounting/codex-accounting/w3-tui-model-block.md |
| w4-web-model-view | Weighted web share, Output and Cache write columns, unmatched-job label | sonnet | web/src/lib/tokens.ts, web/src/lib/tokens.test.ts, web/src/components/token-models.tsx, web/src/components/token-models.test.tsx, web/src/components/stage-token-lanes.tsx, web/src/components/stage-token-jobs.test.tsx | design brief quoted in the brief | doc/plans/briefs/codex-accounting/codex-accounting/w4-web-model-view.md |

Tiers: every row started at haiku. W2 stays there: its brief gives each edit as text to replace
or a pattern to copy. W1 moved to sonnet because four existing tests pin the 600 s rule or build
the changed structs and must be re-derived against fixtures, and the final-scan test needs the
work-dir fixture traced. W3 moved to sonnet because every share expectation in the TUI tests has
to be recomputed and checked at three widths. W4 moved to sonnet because it must trace every
consumer of the changed share types across `web/src` and check the wider table at three viewport
widths. No row needs opus: no cross-module invariant, concurrency or security-sensitive path
changes. All four start together; no worker waits on another, and none is expected past 30
minutes.

Risk-checklist walk:

- Lifecycle and concurrency (retry, a stopped run): `miss-retried-within-seconds`,
  `miss-retry-backs-off`, `stopped-run-refreshes-token-flow`.
- Untrusted input (`--model` on the command line; `checked_at` and `misses` read from the
  checkpoint file): `ask-rejects-unknown-codex-model`; the planted-value cases are W1 unit tests.
- External data correctness (Codex rollouts): the plan adds no parser. The facts it leans on were
  read from real rollouts (flat `cached_input_tokens`, `turn_context.payload.{model,effort}`, one
  `token_usage_record` per `token_count`).
- Reachability from the entry point: the TUI contracts call `model_lines`, the block's renderer;
  the web contracts call `modelShares` and render `StageTokens`; the launch flag has a `wiring`
  check on its Linux consumer plus W2's argv test. No contract drives the launch plan: it is
  compiled for Linux only, and a contract's module chain may carry no `cfg` but `test`.
- Check-then-use and rule scope: the same weights on both surfaces,
  `model-share-is-cost-weighted` (TUI) and `web-model-share-is-cost-weighted`.
- The behaviour the stage exists to add beyond those: `native-unit-names-the-model`,
  `model-block-counts-hidden-models`, `unmatched-job-with-thread-awaits-rollout`.
- Filesystem paths, process I/O volume, configuration propagation: not touched.

Gate baseline: `loom plan verify --strict --dry-run` ran every criterion at `eac37ed83` under the
stage's confinement. Every build, lint, format and filtered-test criterion of this stage passed
there, as did integration-verify's full Rust suite, clippy, rustdoc, `bun run check` and
`bun run build`. The three text criteria, both `after_stage` checks and integration-verify's
`loom ask` criterion fail at that commit, as they must before the work.

### 2. Integration Verification

Full Rust suite, clippy as errors, format, rustdoc, the web gate (`bun run check`) and the web
build, with zero tolerance; reviewers over accounting correctness, the two share surfaces, and
test coverage; every finding fixed or disputed.

### 3. Knowledge Distillation

Applies the stale-knowledge corrections listed in the stage, records the three non-goals as
concerns, and curates the stage memories.

## Before `loom run`

Commit this plan and `doc/plans/briefs/codex-accounting/` on the base branch: stage worktrees are
cut from commits, and `loom run` refuses plan inputs that are neither committed nor ignored.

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
    - id: codex-accounting
      name: "Fix Codex token accounting and the live model share"
      summary: "Counts Codex worker tokens within seconds instead of after ten minutes, keeps them when a run stops early, and ranks models in the dashboard and TUI by cost-weighted tokens."
      stage_type: standard
      skills: ["loom-rust", "loom-react", "loom-typescript", "loom-frontend-design"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: []
      description: |
        Fix the confirmed Codex token-accounting defects and switch the live By-model share to
        cost-weighted tokens. Read the plan's Overview, Decisions and stage 1 section
        (doc/plans/, by line range) before starting.
        Use parallel subagents and skills to maximize performance.

        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
        The design brief is already written: it is the "Design brief" section of the W3 and W4
        briefs, identical in both. It keeps the existing design language (the classes and colours
        of web/src/components/token-models.tsx; Theme::dimmed and the bar glyphs of the TUI block)
        and adds no colour, component or dependency. W4 checks the web block at 360, 768 and 1280
        px wide.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal unless
        said otherwise):
        - loom/src/tokens/discover.rs: struct ThreadLookup { rollout: Option<String>,
          checked_at: i64, misses: u32 } (misses is new, serde default 0: lookups in a row that
          found no rollout). discover(work_root: &Path, codex_sessions_root: Option<&Path>,
          threads: &mut BTreeMap<String, ThreadLookup>, now: i64) -> Result<Vec<Source>> keeps its
          signature. A recorded miss is looked up again once now - checked_at reaches
          min(5 * 2^(misses-1), 60) seconds: 5, 10, 20, 40, 60, 60. A miss stores checked_at: now
          and misses + 1; a find stores misses: 0. The constant MISS_RETRY_SECS is removed.
          A Codex source has key "codex-<thread id>". Fixture pattern for a native worker thread
          and a sessions root: setup(true) and discover_fixture in
          loom/src/tokens/discover_native_tests.rs:28-43, built on crate::tokens::tests_fixture;
          a rollout file is named rollout-<YYYY-MM-DDThh-mm-ss>-<thread id>.jsonl.
        - loom/src/tokens/accumulate.rs: struct NativeUnit { unit_id: String, model: String,
          effort: String } (model is new, serde default empty). An AgentState whose unit is
          Some(NativeUnit) books usage in by_model under the rollout's model and effort when it
          has named them, else under the unit's model (when not empty) and the unit's effort; an
          agent without a unit keeps today's ("unknown", None) fallback. Test helpers for a Codex
          agent and a token_count line: AgentState::new(AgentKind::Codex, "/r/rollout.jsonl"),
          agent.ingest(..) and codex_count(..) as used in
          loom/src/tokens/accumulate_tests_models.rs:107-125; the unit is the field agent.unit.
        - loom/src/daemon/server/orchestrator.rs: finish_orchestration(work_dir: &WorkDir,
          result: &OrchestratorResult) -> TerminalOutcome (private, signature unchanged) runs
          crate::tokens::final_scan(work_dir.root(), None, now) before it returns
          TerminalOutcome::Incomplete or TerminalOutcome::FinalizationFailure, and publishes no
          plan statistics on either. The scan writes flow.json in the tokens directory under the
          work root. Fixture pattern for a work dir with a stage session and a transcript: the
          tests near loom/src/daemon/server/orchestrator_tests.rs:137, :210-230 and :291.
        - loom/src/commands/ask/mod.rs: AskRequest { question: String, backend: Backend,
          model: Option<String>, timeout: Duration } and its private method
          model(&self) -> anyhow::Result<&str>. For Backend::Codex with a model it returns
          crate::codex::resolve_codex_model(model), or an error whose text contains
          "unknown codex model"; with no model it returns the backend default; for
          Backend::Claude it returns the model unchanged.
        - loom/src/tokens/model.rs: pub fn weighted(&self) -> u64 on TokenUsage { input,
          cache_write, cache_read, output } = (20*input + 25*cache_write + 100*output +
          2*cache_read) / 20, computed in u128 and saturated.
        - loom/src/commands/status/ui/tui/ledger/tokens_models.rs:
          model_lines(models: &[crate::tokens::ModelUsage], width: u16) -> Vec<Line<'static>>
          (pub(super), signature unchanged) and MODEL_BLOCK_MAX_ROWS = 10. ModelUsage has the
          fields model: String, effort: Option<String>, total: TokenUsage. Models are ordered by
          weighted tokens descending, then name; a model row holds the model name and its whole
          percent of the weighted sum, written like "80%". When the block would pass
          MODEL_BLOCK_MAX_ROWS lines it keeps the first nine and ends with the line
          "  +N more models" ("  +1 more model" for one), N being the models whose row is not
          among the nine. A line's text is the concatenation of its spans' contents.
        - web/src/lib/tokens.ts (exported): weighted(u: TokenUsage): number; modelShares(models:
          readonly ModelUsage[]): ModelShare[] with ModelShare = { model, fresh, weighted, share },
          share = weighted / sum of weighted, ordered by weighted descending then model; empty
          when the sum is 0. ModelUsage is { model: string, effort: string | null, total: {
          input, cache_write, cache_read, output } }. COST_WEIGHT is input 1, cache_write 1.25,
          output 5, cache_read 0.1.
        - web/src/components/stage-tokens.tsx: StageTokens renders one row with
          data-testid "codex-job-row" for each Codex job that has no token lane. Its text holds
          "<model>/<effort> · no thread" when the job's thread_id is null and
          "<model>/<effort> · awaiting rollout" when thread_id is a string no agent matches.
          Render pattern and fixture: web/src/components/stage-token-jobs.test.tsx:1-60.
        Contract files hold only contract tests; write any helper they need inside the file.

        WORKERS: the table in the plan's stage 1 section is authoritative. Territories are
        DISJOINT. Workers NEVER spawn subagents. Spawn all four BY AGENT TYPE in ONE message,
        each with the fixed prompt plus "Your brief: <path>. Read it in full before anything
        else.": w1, w3 and w4 as loom-software-engineer (sonnet), w2 as loom-software-developer
        (haiku, effort medium). Briefs are in doc/plans/briefs/codex-accounting/codex-accounting/:
        w1-discovery-and-final-scan.md, w2-launch-ask-doctrine.md, w3-tui-model-block.md,
        w4-web-model-view.md. Name the frozen contract files read-only in every prompt. This
        stage starts no codex unit and needs no opus worker; a worker that fails clear acceptance
        moves up one tier with its evidence. Route a review round's fixes to one
        loom-software-engineer, or one loom-software-developer when every finding is mechanical.

        INVARIANTS: no usage is counted twice when a rollout is found on a later retry; a thread
        that never writes a rollout costs at most one sessions-tree walk per 60 s; a run that did
        not succeed publishes no plan statistics; the web and TUI shares use the same weights.

        INTEGRITY: expected TI-edit events, each because the test pinned the behaviour this stage
        replaces and still asserts the new rule in full: loom/src/tokens/discover_tests.rs (the
        600 s retry tests now assert the backoff), loom/src/tokens/discover_native_tests.rs (the
        reclaim test now reuses one thread map), loom/src/tokens/checkpoint_tests.rs,
        loom/src/tokens/flow_build_tests.rs (struct literals gain a field),
        loom/src/commands/status/ui/tui/ledger/tokens_models_tests.rs and
        tokens_pane_models_tests.rs (order, percents, title and the cut now follow the weighted
        share and the count line), web/src/lib/tokens.test.ts and
        web/src/components/token-models.test.tsx (order, shares and headers follow the weighted
        share and the two new columns). Paste this line into every reviewer prompt.

        GATE: run loom check codex-accounting once beside the final review round; fix failures
        and re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
        too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/tokens/discover.rs"
        - "loom/src/tokens/discover/**"
        - "loom/src/tokens/discover_tests.rs"
        - "loom/src/tokens/discover_native_tests.rs"
        - "loom/src/tokens/accumulate.rs"
        - "loom/src/tokens/accumulate/**"
        - "loom/src/tokens/accumulate_tests_models.rs"
        - "loom/src/tokens/flow_build_tests.rs"
        - "loom/src/tokens/checkpoint_tests.rs"
        - "loom/src/tokens/model.rs"
        - "loom/src/tokens/model_tests.rs"
        - "loom/src/daemon/server/orchestrator.rs"
        - "loom/src/daemon/server/orchestrator/**"
        - "loom/src/daemon/server/orchestrator_tests.rs"
        - "loom/src/native_worker/boundary/mod.rs"
        - "loom/src/native_worker/boundary/linux.rs"
        - "loom/src/native_worker/boundary/codex_home_tests.rs"
        - "loom/src/commands/ask/mod.rs"
        - "loom/src/commands/ask/contract_tests.rs"
        - "loom/src/orchestrator/signals/format/codex.rs"
        - "loom/src/orchestrator/signals/format/codex_native.rs"
        - "loom/src/orchestrator/signals/format/sections/semi_stable.rs"
        - "loom/src/orchestrator/signals/tests_doctrine.rs"
        - "loom/src/commands/status/ui/tui/ledger/tokens_models.rs"
        - "loom/src/commands/status/ui/tui/ledger/tokens_models/**"
        - "loom/src/commands/status/ui/tui/ledger/tokens_models_tests.rs"
        - "loom/src/commands/status/ui/tui/ledger/tokens_pane_models_tests.rs"
        - "web/src/lib/tokens.ts"
        - "web/src/lib/tokens.test.ts"
        - "web/src/lib/model-share.contract.test.ts"
        - "web/src/components/token-models.tsx"
        - "web/src/components/token-models.test.tsx"
        - "web/src/components/stage-token-lanes.tsx"
        - "web/src/components/stage-token-jobs.test.tsx"
        - "web/src/components/unmatched-codex-job.contract.test.tsx"
        - "README.md"
      before_stage:
        - command: "rg -qF 'GPT-6.2 Astra' README.md"
          exit_code: 0
          description: "the README still names the superseded astra version before the stage"
      after_stage:
        - command: "rg -qF 'GPT-6.2 Astra' README.md"
          exit_code: 1
          description: "the README no longer names the superseded astra version"
        - command: "rg -qw 'MISS_RETRY_SECS' loom/src/tokens"
          exit_code: 1
          description: "the flat 600-second miss delay is gone from the tracker"
      wiring:
        - source: "loom/src/native_worker/boundary/linux.rs"
          pattern: "APP_SERVER_ARGS"
          description: "the Linux launch plan takes its codex arguments from the shared list that disables multi_agent"
        - source: "loom/src/orchestrator/signals/format/sections/semi_stable.rs"
          pattern: "gpt-6.3-astra"
          literal: true
          description: "the ultracode section lists astra among the codex models"
      contracts:
        - id: miss-retried-within-seconds
          file: loom/src/tokens/discover/contract_tests.rs
          scenario: "a stage with one started native worker thread and an empty sessions root; discover is called at NOW with a thread map that is kept, the rollout file rollout-<timestamp>-<thread id>.jsonl is then created under the root, and discover is called again at NOW + 5 with the same map; checks the second call returns a source with key codex-<thread id>"
          rejects: "a lookup that keeps a missed thread out for the flat 600 seconds, or for any first delay longer than 5 seconds"
        - id: miss-retry-backs-off
          file: loom/src/tokens/discover/contract_tests.rs
          scenario: "the same thread and kept map with a rollout that never appears; discover is called at NOW, NOW + 5, NOW + 10 and NOW + 15; checks the thread's checked_at is NOW + 5 after the third call and NOW + 15 after the fourth"
          rejects: "a fixed 5-second retry that walks the sessions tree again on every tracker tick for a thread that never writes a rollout"
        - id: native-unit-names-the-model
          file: loom/src/tokens/accumulate/contract_tests.rs
          scenario: "a Codex AgentState whose unit is NativeUnit { unit_id: u1, model: gpt-6.1-terra, effort: high } ingests one token_count line with non-zero usage and no turn_context before it; checks by_model holds that usage under model gpt-6.1-terra and effort high, and holds no entry for model unknown"
          rejects: "an accumulator that books a native worker's usage under (unknown, no effort) until the rollout names a model, so the by-model totals disagree with the agent row"
        - id: stopped-run-refreshes-token-flow
          file: loom/src/daemon/server/orchestrator/contract_tests.rs
          scenario: "a work dir with one stage session whose transcript holds token usage and no flow.json in its tokens directory, then finish_orchestration with a result that lists one failed stage; checks the outcome is TerminalOutcome::Incomplete and the tokens directory now holds a flow.json naming that stage"
          rejects: "a finish that returns Incomplete without a final token scan, leaving usage written after the tracker's last tick uncounted"
        - id: ask-rejects-unknown-codex-model
          file: loom/src/commands/ask/contract_tests.rs
          scenario: "an AskRequest with backend Backend::Codex and model Some(gpt-9-nova), then its model() method; checks it returns an error whose text contains 'unknown codex model'"
          rejects: "a request that hands any --model string to codex exec without resolving it against the listed Codex models"
        - id: model-block-counts-hidden-models
          file: loom/src/commands/status/ui/tui/ledger/tokens_models/contract_tests.rs
          scenario: "model_lines at width 100 over six models, each with two efforts and non-zero output tokens; checks it returns exactly MODEL_BLOCK_MAX_ROWS lines and the last line's text contains '+3 more models'"
          rejects: "a block that truncates to ten lines and drops the smallest models without saying any were cut"
        - id: model-share-is-cost-weighted
          file: loom/src/commands/status/ui/tui/ledger/tokens_models/contract_tests.rs
          scenario: "model_lines at width 100 over model a with total { cache_write: 1000, others 0 } and model b with total { output: 1000, others 0 }; checks the first model row names b and contains '80%' and the second names a and contains '20%'"
          rejects: "a share computed from unweighted fresh tokens, which gives both models 50% and orders them by name"
        - id: web-model-share-is-cost-weighted
          file: web/src/lib/model-share.contract.test.ts
          scenario: "modelShares over model a with total { input: 0, cache_write: 1000, cache_read: 0, output: 0 } and model b with total { input: 0, cache_write: 0, cache_read: 0, output: 1000 }, both with effort null; checks the models come back as b then a with shares 0.8 and 0.2"
          rejects: "a modelShares that divides unweighted fresh tokens, which returns a then b at 0.5 each"
        - id: unmatched-job-with-thread-awaits-rollout
          file: web/src/components/unmatched-codex-job.contract.test.tsx
          scenario: "StageTokens rendered as stage-token-jobs.test.tsx renders it, for a stage whose one Codex job has a non-null thread_id that no flow agent matches; checks the codex-job-row text contains 'awaiting rollout' and does not contain 'no thread'"
          rejects: "a row that prints 'no thread' for every job without a token lane, including one whose thread started"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::discover"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::accumulate"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::checkpoint"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::flow_build"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::model"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::server::orchestrator"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::ask"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger::tokens_models"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger::tokens_pane"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "cd web && bun run typecheck"
        - "cd web && bun run lint"
        - "cd web && bun run format:check"
        - "cd web && bun run test src/lib/tokens.test.ts src/components/token-models.test.tsx src/components/stage-token-jobs.test.tsx"
        - "rg -qF 'GPT-6.3 Astra and GPT-6 Luna' README.md"
        - "rg -qF 'luna and astra only on request' loom/src/orchestrator/signals/format/codex.rs"
        - "rg -qF 'awaiting rollout' web/src/components/stage-token-lanes.tsx"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Runs the full Rust and web suites on the merged tree and reviews the accounting fixes and the two weighted-share views."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-react", "loom-typescript", "loom-frontend-design"]
      working_dir: "."
      dependencies: ["codex-accounting"]
      description: |
        Final verification after all stages. Verify FUNCTIONAL INTEGRATION, not just tests
        passing. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Validation Results, Decisions and stage 1 section by
        line range (doc/plans/), loom memory show --all, doc/loom/knowledge/INDEX.md and only the
        relevant sections.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief.
        The design brief is the "Design brief" section of
        doc/plans/briefs/codex-accounting/codex-accounting/w4-web-model-view.md.
        LOGIC PROBE: before the reviewers, one logic prober over loom/src/tokens/discover.rs,
        loom/src/tokens/accumulate.rs and loom/src/daemon/server/orchestrator.rs with the stage's
        INVARIANTS line: no usage is counted twice when a rollout is found on a later retry; a
        thread that never writes a rollout costs at most one sessions-tree walk per 60 s; a run
        that did not succeed publishes no plan statistics; the web and TUI shares use the same
        weights. Its Probe Report goes into the first reviewer's brief.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) accounting correctness:
        the miss backoff and its checkpoint field, the native-unit fallback, the archived-rollout
        walk, the final scan on Incomplete and FinalizationFailure and that neither publishes plan
        statistics; (2) the two share surfaces: the same weights in loom/src/tokens/model.rs and
        web/src/lib/tokens.ts, every consumer of modelShares and modelGroups, the hidden-model
        line, the web table at narrow widths, the unmatched-job label; (3) the launch flag on
        both platforms' paths, the loom ask model check, the doctrine text and test coverage.
        Fix every finding with loom-software-engineer, or loom-software-developer when every
        finding is mechanical; every finding is fixed or disputed, never deferred.
        BUILD & TEST (zero tolerance, fix ALL warnings and errors): run loom check
        integration-verify once, only after a review round has returned with no open finding and
        every worker has returned; until then prove a fix with --criterion <n> and --static.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one
        implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL: confirm the Linux launch plan and the macOS app_server_args both take
        APP_SERVER_ARGS; confirm finish_orchestration calls the final scan on both non-success
        returns; confirm TokenModels renders the Output and Cache write columns and the weighted
        caption; confirm the contract tests of stage 1 ran in the full-suite output.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file the
        tree contradicts: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && bun run check"
          timeout_secs: 1200
        - command: "cd web && bun run build"
          timeout_secs: 1200
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- ask --backend codex --model gpt-9-nova --question hello 2>&1 | rg -qF 'unknown codex model'"
          timeout_secs: 1800

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Corrects the knowledge that described Codex token discovery and the fresh-token share, and records what this plan left out."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
        narrow.
        START with loom memory pending --group; read the plan's Overview, Validation Results,
        Decisions and stage 1 section by line range, and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
        replace-section <file> "<heading>" "<body>", never with loom knowledge update.
        KNOWN STALE SECTIONS to rewrite to current truth (find each by its text, state only how
        the tree works now):
        - architecture/usage-evidence.md: the sentence that live discovery "can locate an active
          macOS rollout in the worker's private Codex home" (the tracker reads only the host
          sessions and archived_sessions trees; a macOS rollout is counted after the boundary's
          reclaim, on the next retry); the sentence that sampled rollouts emit no
          token_usage_record (codex-cli 0.177.4 writes one per token_count, with the same usage,
          and the live tracker reads token_count only so nothing is counted twice); the "Fresh
          tokens", models and web By-model paragraphs (the share is cost-weighted on both
          surfaces, with the weights; the table shows Fresh, Output, Cache write, Cache read);
          the miss retry (5 s doubling to 60 s) wherever the 600 s delay is described.
        - architecture/codex-concurrency.md: the sentence that "Live token discovery can also
          find active macOS rollouts", and the model list that names terra, sol and luna without
          astra; add that native workers launch with multi_agent disabled.
        - architecture/signal-generation.md: the ultracode sentence mirroring ULTRACODE_SECTION
          gains gpt-6.3-astra.
        - patterns/doctrine-cross-surface.md and patterns/subagent-hierarchy.md: the model lists
          that name terra, sol and luna without astra.
        - concerns/token-accounting-and-proof-defects.md "Model Legend Layout" if the legend or
          table it describes changed.
        CONCERNS to record: a running macOS worker shows no tokens until its boundary is
        reclaimed (live reads of the private Codex home were left out); Codex child threads
        (session_meta.payload.parent_thread_id, thread_source guardian_review) are dropped as
        foreign rows by live tracking and scoped loom usage; the thread/start reply is read for
        the thread id only, so a model Codex substitutes would go unnoticed.
        Then curate mistakes, patterns, decisions and conventions via loom knowledge update.
        TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger
        ones go to loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary and link.
        README: stage 1 already corrected the two astra mentions; change nothing else unless a
        memory names a user-facing gap.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then
        resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
        promoted|merged|discarded|deferred right after the write that used it; finish with
        loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

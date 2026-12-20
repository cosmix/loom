# Agy Quota And Accounting

> agy quota, budget routing, usage, token flow

## Quota Reads and Model Budget

The daemon's quota poller reads agy beside Claude and Codex ([usage evidence](usage-evidence.md#sources)): `agy usage --json` inside the boundary, parsed by bucket id (`gemini-5h`, `gemini-weekly`) into the shared `ProviderQuota` shape, cached in `.loom/work/quota/agy.json` with history in `quota/history/agy.jsonl`. `QuotaSnapshot.agy` is optional and skipped when absent; `tokens::QuotaProvider::Agy` has wire value `agy`. A poll with the lane not Native clears the cached reading and reschedules quietly, so the file exists only while agy is signed in for loom.

The `## Model Budget` signal section lists Agy after Codex and routes by pressure ([signal sections](signal-generation.md#model-budget-section-formatbudgetrs)): `AGY_ROUTING` when agy alone is pressed, a joint line when agy is pressed with others, and `CLAUDE_ROUTING_AGY`, `CODEX_ROUTING_AGY` and `BOTH_ROUTING_AGY` replacing the legacy line when agy is fresh and not pressed. A raw 74.6% prints `75% used` with no routing line, the same rule Claude and Codex follow.

Renderers: `loom usage --quota` prints an `Agy` line after Codex; the TUI footer draws agy only once a reading exists (never a ghost meter); the web footer draws an agy group only when `quota.agy` exists and the statistics page offers an Agy series. The help illustration shows the fixture's agy meter to every reader. `loom usage`'s quota-history section lists agy.

## Usage Events and Token Flow

The worker supervisor appends one `NativeEvent::Usage` per answered prompt to the invocation's `events.jsonl` (input = `inputTokens`, cache_read = `cachedReadTokens`, cache_write = `cachedWriteTokens`, output = `outputTokens` with thought included, thought = `thoughtTokens`; model and effort from the manifest). agy leaves no transcript loom parses, so these journal lines are the only source. A prompt's `inputTokens` excludes `cachedReadTokens`; a trivial first prompt costs about 13,000 input tokens.

- **Live flow.** `tokens/discover_agy.rs` makes one tracker source per invocation whose ACP session id is recorded (`ThreadStarted`), reading its own journal (`agy_line.rs` parses one line). `AgentKind::Agy` (wire `agy`) keys the flow agent `agy-` plus the first 8 characters of the session id (`AGY_PREFIX`, shared with the TUI ledger and web job matching) and its totals equal the journal sums. A unit without a recorded session id has no agent; an id that fails `is_safe_id` gives no live tracker source while `loom usage` still counts the invocation. The token checkpoint version is 8 (the first tracker pass after an upgrade is a full rescan).
- **Plan statistics.** `plan_totals::AGY_LANE` (`agy`) is a lane of `ModelUsage`; the plan-statistics record is `SCHEMA_VERSION` 2 with an agy working column; an older record is refused by the statistics view (no migration, by project rule). The global-statistics wire stays at version 1 ([global statistics](global-statistics.md#wire-contract-and-frozen-fixture)).
- **Provider ledger.** `loom usage --provider agy` lists one row per answered prompt with source kind `agy-native` (`commands/usage/agy_provider.rs`), direct stage attribution; `--provider all` lists claude, codex and agy ([ledger rules](token-accounting-and-receipts.md#provider-ledger-loom-usage)).
- **Jobs.** The dashboard job wire keeps the names `codex_jobs` and `CodexJob` (`status/data/codex_jobs.rs`) and carries a `provider` field, so agy jobs travel through the same rows: the TUI tokens pane shows `agy <unit>`, the web stage dialog's Tokens section shows the agy lane with its mark, and the statistics page offers the agy lane. The shared web fixtures carry no agy agent, job or model row, so parity of the new strings rests on the Rust serde tests and the web schema tests.
- **Not counted.** One-shot agy runs (pressure reviews, `loom ask`, quota reads, `loom agy status --live`) enter no flow, statistic or ledger, as Codex one-shot runs do not.

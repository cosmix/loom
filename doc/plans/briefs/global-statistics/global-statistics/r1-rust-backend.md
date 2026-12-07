# R1: Rust reader and dashboard routes

Read `doc/plans/briefs/global-statistics/common.md` first. This brief adds the detail for the Rust side. You are a leaf worker: do the work yourself, spawn nothing.

## Files you own

- `loom/src/global_stats/**` except `contract_tests.rs` (new module)
- `loom/src/lib.rs` (the `mod global_stats;` line; the contract session may already have added it)
- `loom/src/plan_stats/publish.rs`, `record.rs`, `build.rs`, `mod.rs`, `tests.rs`, `tests_files.rs`, `tests_fixture.rs`
- `loom/src/planning/runtime.rs`, `loom/src/planning/summary/cost.rs`
- `loom/src/commands/status/web/connection.rs`, `router.rs`, `mod.rs`, `tests.rs`, `tests/pure.rs`
- `loom/src/commands/status/web/statistics_api.rs`, `tests/statistics.rs` (new)

Read-only: the two frozen contract files, `web/src/api/fixtures/statistics.json`, everything else.

## Steps, in order

1. **Project name** (`loom/src/planning/runtime.rs`). `project_key` (line 94) builds `<sanitised directory name>-<12 hex>`. Extract the sanitising step so both forms share it, and add:

   ```rust
   /// The sanitised directory name `project_key` starts with.
   pub fn project_name(root: &Path) -> Result<String>;
   /// A project key without its trailing `-<12 lowercase hex>`; the key itself when it has none.
   pub fn project_name_of_key(key: &str) -> &str;
   ```

   `project_key`'s output must not change: every existing planning directory is named by it. Test both functions beside the existing runtime tests, including a key whose name itself ends in hex-like text (`cafe-0123456789ab-0123456789ab` gives `cafe-0123456789ab`).

2. **Record field** (`loom/src/plan_stats/record.rs`, `build.rs`). Add `project` as common.md states. In `build` (`build.rs:28`, `work_dir` is `<repo>/.loom/work`), set it from `project_name(work_dir.parent().parent())`; any failure gives `None`, never an error. `sanitize.rs` flattens strings: pass the name through the same flattening as `plan_name`. Extend the existing `plan_stats` tests: a built record carries the project; a record JSON without the key still parses; a record with `project: None` serializes without the key.

3. **Archive access** (`loom/src/plan_stats/publish.rs`, re-exported from `mod.rs`):

   ```rust
   pub struct ArchiveScan { pub records: Vec<PlanStatsRecord>, pub truncated: bool, pub unreadable: u32, pub oversize: u32, pub unsupported: u32 }
   /// Reads up to `limit` records, newest file name first.
   pub fn scan_archive(home: &Path, limit: usize) -> ArchiveScan;
   /// The record whose id is exactly `plan_id`.
   pub fn read_archived(home: &Path, plan_id: &str) -> Option<PlanStatsRecord>;
   ```

   Reuse what `publish.rs` already has: `open_existing_archive_dir` (no-follow directory open), the bounded no-follow read (`read_bounded_at`, `MAX_RECORD_BYTES`) and `PlanStatsRecord::from_json` (it refuses an unknown `schema_version`). A missing archive directory is an empty scan. Classify failures as common.md's Archive rule says. `read_archived` returns `None` unless `plan_id` is 1 to 128 characters of `[A-Za-z0-9_-]`; do NOT route the id through `archive_path`, which maps other characters to `-` and would hand back a different plan's record. After reading, also require `record.plan_id == plan_id`. If `publish.rs` would pass 360 lines, put the scan in a new `loom/src/plan_stats/scan.rs` (inside your `plan_stats` ownership) and re-export it.

4. **Cost ledger by path** (`loom/src/planning/summary/cost.rs`). Add `pub fn read_log_at(path: &Path) -> Result<Vec<CostLine>>` holding today's body of `read_log` (line 130), and make `read_log` call it with `paths.summary_cost`. Behaviour of `read_log` is unchanged: last 8 MiB, no-follow open, malformed lines skipped, absent file is empty.

5. **`loom/src/global_stats/`**. Suggested layout, each file well under 400 lines: `mod.rs` (public functions, `MAX_PLANS`), `wire.rs` (the types in common.md), `digest.rs` (record to `PlanDigest`: per-stage hour slices and their phase totals), `quota.rs` (merge), `upkeep.rs` (aggregate), `tests.rs`.
   - Enumerate `home/plan/` once, without following symlinks, taking only directories and at most 4096 entries; pass each to the quota and upkeep readers.
   - Quota: `quota::read_history(dir, provider, 0, None)` already appends `quota/history/<provider>.jsonl` to the directory it is given and never errors. Then apply common.md's Quota rule. Ignore the per-file `continuity`; compute `reset` after the merge.
   - Upkeep: `read_log_at(dir.join("summary-cost.jsonl"))`; an error for one directory skips that directory. `CostLine.time` is RFC 3339: take the start of its UTC hour as `at`. `TokenVector` fields are `Option<u64>`: `None` counts as 0, and `fresh_input` maps to `TokenUsage.input`.
   - `plan_record` is `plan_stats::read_archived`.
   - Unit tests in `tests.rs` build their own home in a `TempDir`: a span crossing an hour boundary and one crossing midnight split into the right `hours` entries, `phase_secs` equal to the column sums of `hours`, a stage without spans getting its one zero entry, the hourly quota downsample, the reset flag, upkeep summing two lines of one key, the `MAX_PLANS` cut with `truncated`.

6. **Routes** (`loom/src/commands/status/web/`).
   - `connection.rs`: add `Route::Statistics` and `Route::StatisticsPlan`. In `route()` (line 147), before the `/api/` catch-all: `path == "/api/statistics"` gives `Statistics`; a path starting `/api/statistics/plans/` gives `StatisticsPlan`. `Route` is `Copy` over `&'static` data, so the variant carries nothing and the handler reads the id from `head.path`. In `handle_route` (line 62) dispatch both to the new module. `dispatch` already answers 405 to a POST.
   - `statistics_api.rs` (declare `mod statistics_api;` in `mod.rs`): `serve` and `serve_plan`, taking what `config_api::serve_get` takes with the statistics home in place of `base`. Order of checks in both: `policy.origin_allowed(local, head, OriginRequirement::Optional)` else 403; `policy.authenticated(head.cookie.as_deref())` else 401 with the message the config gate uses (`config_api/request.rs:123-134`); then the body. Add `pub stats_home: Option<PathBuf>` to `ServeOptions` and carry it to the handlers the way the router carries `base` (`router.rs`, `DashboardRouter`); `None` resolves `crate::user_config::loom_user_dir()` per request. The user-config test redirect is per thread and does not reach the server's threads, so socket tests pass a scratch home through `start_with`. On a resolve error log with `tracing::warn!` and answer 500 with a fixed JSON body that names no path. `serve_plan` strips the prefix from `head.path` and answers 404 with a JSON error body when `plan_record` is `None`. Write JSON error bodies with `serde_json::json!({ "error": message })`.
   - `tests/pure.rs`: assert both new `route()` results, and that `/api/statistics/plans/../x` and `/api/statisticsx` are `Route::Missing`.
   - `tests/statistics.rs` (add its `#[path]` line to `tests.rs`): socket tests with the helpers in `tests.rs` (`workspace`, `start_with`, `stop`, `request`, `body`, `skip_without_loopback`, `assert_security_headers`) with `ServeOptions { stats_home: Some(scratch), ..Default::default() }`. Cover: 200 with security headers and a parseable `GlobalStats`; the plan route's 200 and 404; a POST answers 405. For the cookie rule, open `tests/remote.rs` and reuse its pattern (`dashboard_options`, `start_dashboard`, `bootstrap_cookie`, `skip_without_wildcard`): on a remote bind `GET /api/statistics` answers 401 without the cookie and 200 with it, while `GET /api/status` stays 200 without it.

## Invariants

- No read follows a symlink or leaves the loom user directory.
- One unreadable input never fails the response; it is counted or skipped.
- No response body or log line at `warn` or above carries a home path, a token or a `lock` file's content.
- `project_key` output and `read_log` behaviour are unchanged.

## Done

Run from `loom/`, and report each result:

```bash
cargo build --all-targets
cargo test --lib global_stats::
cargo test --lib plan_stats::
cargo test --lib planning::runtime
cargo test --lib planning::summary::cost::
cargo test --lib commands::status::web::
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo test --test maintainability
```

Report: files changed, each command's result, anything in a frozen contract you believe is wrong, anything surprising.

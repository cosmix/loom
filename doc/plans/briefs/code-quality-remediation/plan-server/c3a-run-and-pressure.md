# plan-server / C3a: run and pressure consumers (codex unit)

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory. No git, no `.loom/`; run no test that needs tmux, a git repository fixture, the network or a confined child (compile it, say so in the report). Wave 2, beside C1a, C1b, C2 and C3b, whose files are disjoint from yours.

## Goal

The run and pressure code reads its services from `ctx.services()` and holds no process-wide mutex. `run/child.rs` and `run/dashboard.rs` lose their `static INSTALL` mutexes, `install_jobs` runs nowhere twice, and the `None` branches that could only run while a built-in service was missing are deleted.

## Files owned

`src/plan_server/run/**`, `src/plan_server/pressure/**`. You edit no file outside them.

## Read only

`src/plan_server/services.rs` (S1 wrote it before your wave), `src/plan_server/extensions.rs`, `src/plan_server/services_contract_tests.rs` (frozen). S1 already made `struct Dashboard` in `run/dashboard.rs` `pub(in crate::plan_server)`; keep it.

Services API (`ctx.services()` returns `&Services`). Built in, never fail, return `&Arc<T>`: `run_jobs` (`RunJobs`), `dashboard` (`Dashboard`), `pressure_running` (`PressureRunning`), `leases` (`AuthoringLeases`), `catalogue`, `board`, `chat_state`, `validation`. Slots, return `Option<Arc<T>>`: `bridge`, `rebuilds`, `pressure_runs`, `text_store`, `search`, `concept`, `review`, `settle_queue`, `guidance`, `web_fetch`. Setters: `set_<accessor>(Arc<T>)` (a second call warns and changes nothing), for example `set_pressure_runs(Arc<PressureRuns>)`. Test helpers: `#[cfg(test)] Services::replace_rebuilds`, `PlanContext::for_test(&Path) -> Arc<PlanContext>`. `ApiRequest.ctx` is `&Arc<PlanContext>`.

Names owned by other units that you rely on, unchanged by them: `chat::lease::{AuthoringLease, AuthoringLeases}` (C1a does not touch the module), `Rebuilds::suspend` (C2), `crate::plan_server::run::install(ctx)` and `pressure::install(ctx)` as `routes.rs` calls them.

## Steps

1. `run/child.rs`: delete `install_jobs`, `jobs` and the `INSTALL` static (and the comment above it). Every caller reads `ctx.services().run_jobs()`: `run/commit.rs` ~146, `run/start.rs` ~88, `run/state.rs` ~93, `run/abandon/route.rs` ~43 and ~102, and the tests (`run/tests.rs` ~169, `run/start/tests_refusal.rs`, `run/commit/tests_route.rs`, `run/abandon/tests/route.rs`, `run/state/tests.rs`). `RunJobs::begin` takes `self: &Arc<Self>`; check the receiver type compiles against `&Arc<RunJobs>`.
2. `run/commit.rs`: delete `CommitContext` and `install`; the handler uses `Arc::clone(req.ctx)` for the owned context. `run/start.rs`: delete `install` and the `Weak<PlanContext>` lookup (its 500 `internal` "run start is not installed" arm goes with it); `spawn_start` gets `Arc::clone(req.ctx)`. `run/install.rs`: `run` calls `dashboard::install_dashboard(ctx)` then `strip::spawn_strip(Arc::clone(ctx))` only.
3. `run/dashboard.rs`: delete the `INSTALL` static and the lazy `install_dashboard` call inside `post_dashboard_with_bin` (the comment above the static too). `install_dashboard(ctx)` registers the shutdown hook once, for `Arc::clone(ctx.services().dashboard())`, with the same `drain` and `abort` as now and no `get` or `insert`. `current_url` and `post_dashboard_with_bin` read `ctx.services().dashboard()`; the `let Some(..) else { return unavailable() }` arm in `post_dashboard_with_bin` goes, while `unavailable()` stays for the `current_exe` error in `post_dashboard`. `install_dashboard` is called once per context, from `run::install`.
4. `pressure/install.rs`: `run` reads `ctx.services().bridge()`; when it is missing it logs the existing line and returns (no `PressureRunning` insert). `install_with` clones `ctx.services().pressure_running()` and ends with `ctx.services().set_pressure_runs(Arc::clone(&runs))`. `pressure/options.rs` reads `ctx.services().pressure_running().0` (no `is_some_and`); fix its doc line ~23 that says "`PlanContext::extensions`". `pressure/routes.rs` `runs` reads `pressure_runs()` and keeps its 503 on `None`. `pressure/driver.rs`: `Holds.lease` becomes `AuthoringLease` (no `Option`) and `Holds::take` is `let lease = ctx.services().leases().hold();` plus `ctx.services().rebuilds().map(|rebuilds| rebuilds.suspend(SuspendReason::PressureRun))`; `finish` keeps its destructure and `drop(lease)`. Remove the `AuthoringLeases` import there if unused.
5. Tests in your files. Accessors and setters replace the old gets and inserts: `pressure/options/tests.rs` stores `true` into `pressure_running().0` instead of inserting; `pressure/tests.rs` drops its `AuthoringLeases` insert (and import) and uses `set_rebuilds`; `pressure/tests/authoring.rs` ~93 and ~106 read `ctx.services().leases()`; `pressure/tests/duties.rs` likewise. Delete every `install_jobs(&ctx)` call and every call of the removed `commit::install` and `start::install` (`run/commit/tests.rs` ~85, `run/state/tests.rs` ~53, `run/start/tests_refusal.rs` ~74, `run/abandon/tests/route.rs` ~27).
6. A context that builds an `ApiRequest` from a bare `PlanContext` (`run/abandon/tests/route.rs`, `run/dashboard/tests.rs`, `run/state/tests.rs`, `run/commit/tests_route.rs`, `run/start/tests_refusal.rs`, `pressure/tests.rs`) wraps it in `Arc::new` and passes `ctx: &ctx`. A standard-setup context (`ReadOnly::from_problems(vec![])`, `OwnWrites::default()`, loopback `BindInfo`) becomes `PlanContext::for_test(root)`; keep `PlanContext::new` where the test pins the token or bind, uses `with_runtime` or read-only problems.
7. `run/dashboard/tests.rs`: its `context()` helper calls `install_dashboard(&ctx)` once (the shutdown tests relied on the lazy call). In `two_calls_reuse_child_and_installation` delete the `first_state` binding, the second `install_dashboard` call and the `Arc::ptr_eq` assertion (one dashboard per context is structural now); keep the start-count assertion. Name this deletion in your report: the stage files it as an expected test-integrity event.

## Traps

- Leave the pressure driver's tmux call alone: `Tools::tmux`, `extra_panes` in `pressure/driver/step.rs` and the `tools_at` fixture in `pressure/tests.rs` stay as they are (the next stage changes them).
- Unrelated contexts must not share state: no `static` mutex or cell may replace the removed `INSTALL`s.
- `chat::lease` imports in `pressure/` stay valid; only unused ones go.
- Do not change any assertion except to swap an accessor or setter in it, apart from the one named in step 7.
- Other units' test files may not compile until they finish; errors outside your territory are theirs.

## Done when

`rg -n 'xtensions|INSTALL|CommitContext|install_jobs' src/plan_server/run src/plan_server/pressure` and `rg -n 'Weak<PlanContext>' src/plan_server/run` are empty (`PressureRuns` keeps its own `Weak<PlanContext>`); `cargo check --lib` passes; your module tests compile.

## Proof

```bash
cargo check --lib
cargo test --lib plan_server::run:: --no-run
cargo test --lib plan_server::pressure:: --no-run
cargo test --lib plan_server::run::dashboard
cargo test --lib plan_server::pressure::options
```

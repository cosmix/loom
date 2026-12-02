# file-shape / T8: status commands, terminal UI and the foreground run config

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

The three oversized functions of the status commands are split into named helpers, the two `too_many_arguments` allows in the dashboard web code and the one in the foreground run are gone, and nothing that prints, serves or closes a socket changes. This territory holds no fragment to merge.

## Files owned

`src/commands/status/**`, `src/commands/status.rs`, `src/status/**`, `src/commands/run/foreground.rs`. You edit no file outside these globs: the one other caller of `handle_upgrade` is `src/commands/status/web/router.rs`, inside `src/commands/status/**`.

## Read only

`tests/file_shape_contracts.rs` (frozen). `src/web_server/serve.rs` (`ConnInfo`, a public struct with public fields). `src/orchestrator/core/orchestrator.rs` (`OrchestratorConfig` and its `Default`, owned by T4a).

## Re-derive before starting

The tree changed in eight earlier stages (`src/commands/status/data.rs` and `merge_status.rs` are gone; `compute_all_levels` has a new home). From `loom/`:

```bash
rg -n '^(file|function) src/(commands/status|status/)' maintainability-baseline.txt
rg -n 'too_many_arguments' src/commands/status src/commands/run
wc -l src/commands/status.rs src/commands/status/render/graph.rs src/commands/status/ui/tui/renderer.rs src/commands/status/web/terminal/upgrade.rs src/commands/status/web/connection.rs src/commands/run/foreground.rs
cargo test --test maintainability 2>&1 | rg 'commands/status|commands/run'
```

Ignore test-path rows. "no longer violates its limit" is done; "shrank from X to N" with N above 400 (file) or 50 (function) is not done.

## Steps

1. `src/commands/status.rs` `execute_static` (81): extract `print_plan_title(plan_name: Option<&str>)` and `print_daemon_section(work_dir: &WorkDir, daemon_status: DaemonStatus)`. `execute_static` keeps `let daemon_status = DaemonServer::check_status(work_dir.root());` where it stands today, before the logo, and passes the value; the socket probe never moves behind output. The second helper computes the scheduler alerts and the loop state, prints the daemon line and the alerts, then the blank line. The long comment about `ProcessOnly` and `Unreachable` moves with that code.
2. `src/commands/status/render/graph.rs` `render_graph` (64): extract `sorted_by_level(stages: &[StageSummary], levels: &HashMap<String, usize>) -> Vec<&StageSummary>`, `color_map_for(sorted: &[&StageSummary]) -> HashMap<&str, Color>` and `count_per_level(sorted, levels) -> HashMap<usize, usize>`. Also extract `stage_row(stage: &StageSummary, connector: &str, color: Color, color_map: &HashMap<&str, Color>) -> String`: it computes the indicator, the dependency annotation, the coloured id, the tags and the annotations, keeps the layout comment, and returns `format!("{connector}{indicator}  {colored_id}{tags}{deps}{annotations}")`; the loop writes it with `writeln!(w, "{ROW_INDENT}{row}")`, the same bytes as today. With the three helpers above the function would still end near 47 lines, over the 46 margin of shape.md; this fourth helper brings it near 38. The row loop's index bookkeeping, `write_row_hints` call and the legend stay.
3. `src/commands/status/ui/tui/renderer.rs` `render_completion` (119): extract `completion_header(summary: &CompletionSummary) -> Paragraph<'static>` (success or failure heading, totals line, bordered block) and `completion_table(summary: &CompletionSummary) -> Table<'static>` (sort by completion then id, rows, widths, header). `render_completion` keeps the layout split, the two `render_widget` calls, `render_handoffs` and the footer.
4. `src/commands/status/web/terminal/upgrade.rs` `handle_upgrade` (8 parameters): the last four (`running`, `limits`, `policy`, `local`) are the fields of `crate::web_server::ConnInfo`. New signature: `handle_upgrade(stream: TcpStream, head: &RequestHead, base: &Path, lane: Option<&TerminalLane>, conn: &ConnInfo<'_>)`. `admit` takes `conn` in place of the same four. `authorize` keeps `policy` and `local`; pass `conn.policy`, `conn.local`. `start_bridge` keeps its `running: &AtomicBool` and gets `conn.running`. Delete the allow.
5. Call sites of `handle_upgrade`: `src/commands/status/web/router.rs` (in `upgrade`, which already holds `conn`) passes `conn`. `src/commands/status/web/terminal/tests_upgrade/shutdown.rs` builds `ConnInfo { local, policy: &policy, limits: &limits, running: &running }` and passes it. Change only the argument list of that one call; no assertion or setup line changes.
6. `src/commands/status/web/connection.rs` `handle_route`: it has seven parameters, which clippy allows (the lint fires above seven). Delete the `#[allow(clippy::too_many_arguments)]` line only. Run `cargo clippy --lib` on the crate and read the output for `too_many_arguments`; if it still fires, replace `policy, local` with `conn: &ConnInfo<'_>` (`dispatch` already holds `conn`).
7. `src/commands/run/foreground.rs`: the orchestrator-core stage already rewrote `foreground_orchestrator_config` to set only the fields that differ from `OrchestratorConfig::default()`, keeping `lock_identity: None` with its comment. Keep that body and its comment; change only the signature. Add a private `struct RunOptions { manual: bool, max_parallel: Option<usize>, watch: bool, auto_merge: bool }`. `execute` (public signature unchanged) builds it and calls `execute_foreground(&options, &work_dir)`. New signatures: `execute_foreground(options: &RunOptions, work_dir: &WorkDir)` and `foreground_orchestrator_config(options: &RunOptions, work_dir: &WorkDir, base_branch: Option<String>, plan_sandbox: SandboxConfig, plan_id: Option<String>) -> Result<OrchestratorConfig>`. Inside the bodies read `options.manual`, `options.watch` and the rest where the parameters were used. Delete the allow. Remove imports that become unused.

## Traps

- `render_graph` and `build_tree_display` (in `src/commands/graph/tree.rs`, T7) repeat the same sort, colour and per-level loop. Leave each copy in its own file; a shared helper would cross territories.
- Line order of `print_daemon_section` output is observable; `loop_state_for` and the alerts run after the daemon status probe as today.
- `ConnInfo.limits` is `&Arc<Limits>`; `Limits::new` already returns the `Arc`.
- Knowledge mistake "Moving helpers changed module visibility": check the visibility of each helper and run `cargo build --all-targets`.
- `src/commands/status/**` has many test files; none changes except the single call in item 5.

## Done when

No production ledger row under `src/commands/status`, `src/commands/status.rs`, `src/status` remains; the three allows are gone; `cargo build --all-targets` and `cargo clippy --all-targets -- -D warnings` pass for these files.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- commands::status::render:: commands::status::ui:: commands::status::tests
cargo test --test maintainability 2>&1 | rg 'commands/status|commands/run'
```

`commands::status::web::` tests bind sockets and the foreground run needs git and tmux: compile them and say in the report that they were not run.

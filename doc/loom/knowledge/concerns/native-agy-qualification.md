# Native Agy Qualification

> agy unmeasured behaviour, exposure, checklist

## Operator Checklist

Everything below is unmeasured until an operator runs it on a signed-in host with network; the authoring hosts had no login. Run in order after the agy stages merge. Mac steps need a plain macOS shell.

1. `loom agy login`: the token file in the login home is mode 0600 and `~/.gemini` is unchanged.
2. `loom agy status --live` prints `live: SUCCESS` with non-zero tokens. This is also the proof that a copied file token authenticates a fresh state directory.
3. `agy/runs` and `agy/leases` are empty afterwards. If agy 1.6.1's shared-server mode outlives the boundary, add `--no-server` through a contract replacement.
4. A scratch plan with stages `[agy, claude]` and `[codex, claude]` runs under `loom run`.
5. `loom subagents start --provider agy iv-a gemini-helium high` exits 0 and the manifest says provider `agy`.
6. `watch agy:iv-a` succeeds and the briefed file exists.
7. `result` prints the report.
8. `events.jsonl` holds `ThreadStarted`, `TurnStarted`, `TurnCompleted end_turn`, non-zero usage, `ReportStored`, `Terminal succeeded` and `OwnershipReleased`.
9. The run and lease directories are removed.
10. `status codex:iv-a` exits 3 naming `agy:iv-a`.
11. `steer` on `iv-b` gives `TurnCompleted superseded` and `Message delivered`, and the steered note is written.
12. `cancel` on `iv-c` ends `Terminal cancelled` with no agy process left.
13. A codex-only stage refuses `--provider agy`.
14. `--after agy:iv-a` queues and `--after codex:iv-a` is refused.
15. A renamed login home turns the run advisory, the dashboard text and the preflight into the unavailable forms.
16. `loom pressure --dry-run` lists the agy review `gemini-4-carbon-high` read-only; a plan outside the repository prints `agy review skipped:`.
17. A real pressure round writes `agy-<plan>` before `/address`, the review is cited, the record says `Agy gemini-4-carbon-high` and no report is left.
18. Ctrl-C during the agy wait leaves no agy process or report within 5 s.
19. The planner shows the Agy row, the Agy stop and the `Agy reviewing` pill; Stop is clean and a killed plan server prints the interrupted notice.
20. `loom ask --backend agy` answers and prints the usage line.
21. The daemon writes `quota/agy.json` within 180 s with 5h used equal to `(1 - remaining_fraction) * 100`; a read costs zero model tokens (check, because `agy usage --json` may cost tokens per call).
22. `loom usage --quota` prints an Agy line after Codex; the TUI at 120, 90 and 64 columns and the web footer at 1280, 768 and 360 px draw it; removing `agy.json` removes the group; the statistics page shows an Agy series.
23. Stop the daemon about 1 s into its first agy read: it exits within 5 s, no agy, proxy or bwrap process outlives it, `quota/agy.json` is unchanged or absent, the log has no `quota: agy:` line, and `agy/runs` and `agy/leases` are empty (a leftover pair is the recorded unverified exception; `loom agy status` removes it once its lease proves release). Repeat with `loom plan`.
24. `flow.json` holds an agent of kind `agy` with id `agy-<8 chars>` and totals equal to the journal sums.
25. `loom status --live` shows an `agy <unit>` row; the web Tokens section shows the agy lane; the statistics page offers it at 360, 768 and 1280 px.
26. `loom usage --provider agy --project . --json` lists one row per answered prompt with source kind `agy-native`; `--provider all` lists claude, codex and agy.
27. A daemon restart mid-run keeps the totals.
28. An archived plan record has `schema_version` 2 and lane `agy`; the Lane control offers Agy.
29. macOS: steps 1 and 2.
30. macOS: steps 4 to 9.

## Exposure Facts

- The token copy and its refreshes are readable by every process in an agy boundary and can leave over the three allowlisted hosts. The proxy inspects no TLS. With agy's own sandbox off, any command an agy worker runs can reach those hosts.
- The run's `.gemini/GEMINI.md` and agy config under the run home are writable by the run, private to it and discarded.
- A refresh inside a run lands in the run's copy only and is discarded. If Google rotates refresh tokens on use, the login home's token may stop working and the operator signs in again. Whether it rotates is unmeasured.
- A token a model-driven process could write never replaces the operator's login: nothing is copied back from a run home.
- A run's lease records its owner, a spawn marker and the boundary identity outside every writable tree. A crashed run's token copy waits for the next sweep (`RunHome::create` or `loom agy status`); a run that began spawning but recorded no identity, or whose boundary `verify_quiescent` cannot prove released, keeps its token copy until a reboot or a later proof.
- On Linux a session started before the agy root existed is not covered by the OS deny. Loom creates both agy roots before it writes any session's settings; a creation failure is logged and leaves only the native-tool guard for that session.
- Each one-shot run is owned by one thread that spawns, times out, stops and tears down the boundary; other threads end a run only through its `PrintStop`. If the owning process dies, Linux kills the boundary through `--die-with-parent`; on macOS the bridge's own exit rules apply and the lease keeps the run directory until a sweep proves release.
- A private run directory nested deeper than `MAX_DEPTH` makes every removal fail with `ELOOP`, so its run home and token copy stay (`native_worker/boundary/private_root.rs`). Revisit if a model-driven process is shown to nest that deep.

## Unmeasured Behaviour

- **macOS.** The Seatbelt home, `HOME` remapping, file-token login inside the profile and agy workers are unmeasured until steps 29 and 30 run; the macOS boundary files are never compiled on a Linux gate host.
- **File token.** Whether a copied file token authenticates a fresh state directory is unmeasured (step 2).
- **Operator install.** That agy lists the skills loom installs in `~/.gemini/config/skills`, and that its `view_file` may read `~/.gemini/loom-skill-catalog` (outside the workspace and under a directory agy partly protects), is taken from agy 1.6.2's bundled docs and changelog text; no agy session has loaded an installed catalogued skill. If the read is refused, move the catalog out of `~/.gemini`.
- **Shared server.** agy 1.6.1's shared-server mode (`--server`, `AGY_ENABLE_SHARED_SERVER`) is unmeasured; the print run's arguments assume it does not outlive the boundary (step 3).
- **Sizing.** The doctrine's agy sizing figures (4 to 6 file-sized changes on neon, 12 on helium) are borrowed from Codex. Revisit when agy jobs have been measured.
- **Stale login.** The lane check is static, so a login that stops working leaves the verdict Native and units fail after start; the operator runs `loom agy status --live` and `loom agy login`.
- **Host qualification.** Every failure reports `agy needs loom's own sandbox and cannot start inside another one` with the measured reason, because nothing tells "inside another sandbox" from "this host lacks bubblewrap or sandbox-exec".
- **ACP.** A pre-empted prompt's `end_turn` is told apart only by its request id; an oversized `tool_call_update` frame is skipped, so its tool boundary is lost and the report may include earlier text; the steer-error path (agy refusing a second prompt) is reasoned, never observed; the refusal text for unknown server requests is shared by both providers. A steer that answers `end_turn` first with no text drops the superseded task's text and ends Succeeded with no report (`acp/tests_steer.rs`); consider marking such a success reportless.
- **Codex argv on Linux** is proven only by `boundary::tests`, which skip without bwrap on PATH; `linux::command` resolves bwrap with `which::which` and takes its read roots and Cargo scratch from the host, so no host-independent snapshot of the Linux Codex argv exists (`codex-launch-unchanged` pins the Seatbelt render only). Revisit when the Linux argv render takes the bwrap path and host roots as inputs.

## Recorded Limits

- **No agy summary backend.** Sealing a summary takes the lock file `<runtime>/summaries.lock` inside the planning runtime directory and writes the repository summaries directory, and the boundary grants whole writable directories only; a summary run would need the whole runtime directory writable. Decision: agy is not a summary backend (no `plan.summary_backend` value `agy`, no `plan.summary_agy_*` keys). Revisit when the boundary can grant a single file or the lock moves outside the runtime directory. agy is a worker lane and a pressure and ask reviewer only.
- **One-shot runs are not counted.** Pressure reviews, `loom ask`, quota reads and `loom agy status --live` enter no token flow, plan statistic or `loom usage` row, as Codex one-shot runs do not.
- **Old records.** Plan records archived before the plan-statistics schema change are rejected by the statistics view (no migration, by project rule); the token checkpoint bump makes the first tracker pass after the upgrade a full rescan.
- **Signal sections.** The short agy section relies on the Codex section for the shared rules; a stage listing both lanes with Codex unavailable gets the full agy section. `agy_lane()` runs for every signal, so on a host with the agy CLI and no agy stage the first host-boundary probe runs inside signal generation, outside `BusyOp::AgyLaneProbe` (`orchestrator/signals/generate/context.rs`); resolve only when the stage lists agy. On a `[codex, agy]` stage with Codex unavailable and agy native, the Codex fallback routes terra and sol work to Claude while the agy section offers agy for the same pieces. `agy_lane_warning` repeats `codex_lane_warning` with names swapped; one helper in `native_doctrine.rs` would do. The Claude-pressure routing text of the legacy line sends straightforward pieces only to codex.
- **Pressure records.** A run with neither second reviewer still records `Claude review only (Codex not installed)`, kept so records of runs without agy stay byte for byte what they are today; the wording is slightly inexact when agy is also absent. agy reads the whole repository read-only during a review, as Codex does. A host without an agy lane prints no `agy review skipped:` line (decision: Codex-only and Claude-only runs print their pre-agy lines; the skip line appears for a Native host and a plan outside the repository). Codex-only and Claude-only dry runs list the agy-report delete steps, the accepted exception to byte-identical output. The terminal validates the agy model and effort pair before the lane check, so a configured pair the model does not offer blocks `loom pressure` on a host without agy, while the planner substitutes defaults for a non-Native lane. The planner reports `agy_model_used` None for Empty and Failed reviews while the terminal reports the label. A Ctrl-C after agy wrote its report leaves `agy-<plan>` on disk and the interrupted notice names only the Codex report. On a spawn failure the stop handle stays in the slot; a later stop finds it already ended. `ask/agy.rs`: on interrupt, a teardown over 10 s drops the scratch directory while the boundary may still bind it.
- **Quota.** With three readings the TUI quota line at 120 columns drops its bars and the time-left label (decision), and at 64 columns is cut at the end (revisit: `QUOTA_FULL_WIDTH` 150 or shorter groups). An agy read can hold the poller thread up to 30 s, delaying that cycle's Claude and Codex polls and outliving the daemon's 5 s shutdown join; a planner and a daemon each poll agy every 180 s. `quota_left` emits an Agy entry from history rows when there is no `agy.json`, so the serialized flow carries agy while `snapshot.agy` is None. A top-level `"status": null` is accepted, and with duplicate `gemini-5h` buckets whose first has a non-numeric fraction the second fills the slot; real output has neither. The help demo ignores `quota.agy.observed_at`.
- **Accounting.** The job wire keeps the names `codex_jobs` and `CodexJob` (and `matchCodexJobs`, `codex-job-row`) while carrying agy jobs; a native-job name would match the content. The agy usage provider repeats Codex's provenance selection and empty-model fallback (`commands/usage/agy_provider.rs`, `codex_provider.rs`). `unreadable_agy_count` walks the stage directory a second time when some record is unreadable (`native_worker/index.rs`); the subtraction is saturating. The shared web fixtures carry no agy agent, job or model row, so wire parity of the new strings rests on the Rust serde tests and the web schema tests. The global statistics wire keeps `schema_version` 1 although `WorkingCells` changed shape.
- **Provider-neutral wording.** A text both native lanes share says "native worker" (relay kind docs, the knowledge-scope refusal, the capacity, queue and gate refusals, the wait and guard texts); only texts about the Codex binary, the Codex boundary (`native_worker/boundary/*`) or Codex-only doctrine keep "Codex". The `--after` provider-mismatch text in `admission_chain.rs` is built beside `model::provider_mismatch`; the flag differs (`--after` against `--worker`), so a shared helper would need the flag as a parameter.
- **Environment.** `loom agy login` inherits the operator environment apart from `HOME`; the measured token path is `$HOME/.gemini/antigravity-cli`, so an inherited `XDG_CONFIG_HOME` is no defect today and `signed_in` fails if agy ever writes elsewhere. Clearing `XDG_*` would make the isolation explicit. The `extra_env` check of `agy/launch.rs` refuses reserved names through `refuse_variable`.
- **Table cells.** `` `--provider codex|agy` `` inside a table cell of `CLAUDE.md.template` splits the cell under GFM; write it as `codex` or `agy`.
- **Maintainability.** A fix that adds lines to a function near 50 lines needs `tests/maintainability.rs` in its check ([mistake](../mistakes/agy-support-delivery.md)).

## Minor Review Leftovers

Reviewer findings nobody implemented, none a defect today. Paths are under `loom/src/`.

- `agy/print_tests.rs`: `run_home_in` creates a private run home without `require_directory_owners!`, unlike `home_tests`, `launch_tests` and the `commands::agy` tests.
- `agy/home_sweep.rs`: the doc line of `run_id` sits above `spawn_unmarked`'s doc, so `run_id` has none and the other starts with an unrelated line.
- `quota/poller.rs`: write the lane guard as `!matches!(lane(), AgyLane::Native)` so it states the invariant and stays correct if `AgyLane` gains a variant.
- `orchestrator/signals/format/agy.rs`: on an agy-only stage or with Codex unavailable the full form says `same boundary as a Codex worker` and `as on Codex sol and terra` while no Codex section is rendered; say `the native worker boundary` and drop the comparison.
- `commands/pressure/agy.rs`: `let Ok(review) = Result<_, Infallible>` needs Rust 1.82 or later, which the build gate confirms.

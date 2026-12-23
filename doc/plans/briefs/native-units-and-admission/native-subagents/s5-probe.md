Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s5-probe

Lane: opus (agent loom-senior-software-engineer), about 40 minutes. Starts with s1, s2, s3, s4 and s6; it calls s4's and the tokens stage's functions only through the skeleton's signatures. Why: it starts a real provider through the real boundary and supervisor outside any stage, and its scrub decides what of a user's provider traffic is written to disk.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS3: `loom subagents probe --provider <codex|agy>` runs one native worker with subagents on, keeps the scrubbed provider frames, evaluates NS2 with the daemon's own readers, writes the record and prints it. The daemon runs it by itself in the background at the first unit it admits for a provider whose installed program version has no verdict yet (`ensure_probed`), and the user may run it by hand; a stage session is refused. A run that got no answer (network, quota, login, deadline) is no verdict: it is recorded as `NotRun` and tried again after 6 hours. For agy a free look at the program comes first, so a version that holds no subagent reporting costs no paid run.

## Files you own

- `loom/src/native_worker/subagent_probe.rs` (created by the skeleton; the bodies of its four functions)
- `loom/src/native_worker/subagent_probe/scrub.rs`, `loom/src/native_worker/subagent_probe/background.rs` (new, private modules of the file above)
- `loom/src/native_worker/subagent_probe_tests.rs` (new; `#[cfg(test)] #[path = "subagent_probe_tests.rs"] mod tests;`)
- `loom/src/commands/subagents/probe.rs` (created by the skeleton; body of `run`)

Remove the `Inert:` doc lines and replace each `todo!("replaced by stage native-subagents")` you fill: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `supervisor/mod.rs` (`run_from_dir`, `claim::stage_cache_of`), `supervisor/io.rs` (`provider.log`: one re-serialised frame per line, capped at `MAX_RECORD_BYTES`, then the line `{"loom":"provider log capped"}`), `runner.rs` (`NativeRunner::command`: how the daemon spawns `subagents supervise --dir`), `host_verify/runner.rs` (`installed_binary`, `is_session_variable`), `commands/subagents/native_hidden.rs` (`supervise`: the refusal inside a session), `loom/src/agy/mod.rs` (`find_agy_path`), `process/identity.rs` (`verify_process_identity`), `user_config/mod.rs` (the two getters), `supervisor/claim.rs` (`claim`: `supervisor.json` holds `pid` and `start`), `store.rs` (`create_invocation`, `invocation_dir`, `write_cancel`), `ids.rs` (`mint_invocation_id`), `index.rs` (`unit_snapshot`: a unit's state and its events from one read), `subagent_gate.rs`, `tokens/children.rs`, `codex.rs` and `loom/src/agy/mod.rs` (model ids).

## The change

Every file of the probe lies under `P` = `<loom user dir>/native-probes` (created 0700). Files are written 0600 without following a link (`crate::fs::safe_replace::replace_private`).

**One rule for every entry.** `run_probe` is the one place that starts a probe worker, for the daemon and for the user's command, so both checks stand there. First the key: with `native.<p>_subagents` false it is an `Err` that reads `native.<p>_subagents is false: loom does not probe <p>; set it to true first`, before the lock, before any program runs and before anything is written (NS3: the key off stops every probe of the provider). Then the lock. A private `lock(p)` opens `P/<p>.lock` (create, 0600, `O_NOFOLLOW | O_CLOEXEC`) and takes `fs2::FileExt::try_lock_exclusive`; the returned file holds the lock until it is dropped. `run_probe` holds it from there to its return; when another process holds it, `run_probe` is an `Err` that reads `a probe of <p> is already running`. The lock ends with the process that holds it, so no stale marker is left.

**A spawned loom.** Both spawns below go through one private helper, after `NativeRunner::command`: the program is `installed_binary(std::env::current_exe()?)`; every variable `is_session_variable` names is removed (`supervise` refuses to run beside `LOOM_SESSION_ID` or `LOOM_STAGE_ID`, and a daemon may have been started from a session); stdin null; its own session (`setsid` in `pre_exec`); the current directory is `P`, never a project.

`run_probe(p)`:

1. The key, the lock, then `let version = subagent_gate::installed_version(p)?` (an `Err` ends the probe: no record is written).
2. Look at each `P/run-<p>-*` an earlier probe left. Its unit is terminal with `Ownership::Released`: remove it. Its supervisor still runs (the pid and start time of its `supervisor.json`, `verify_process_identity`): return an `Err` that reads `an earlier probe of <p> has not ended (supervisor pid <pid>)`, since a `run_probe` that gave up waiting has let go of the lock and its worker still runs. Any other (the supervisor is gone and nothing proves its processes gone): leave it, it is evidence. A private `sweep(p)` does this and is tested alone. Then a fresh root `P/run-<p>-<invocation id>/` (0700) with `work/` (the work root the store writes under), `scratch/` (the directory the worker runs in; one file `README.txt` with the line `probe`, so the task has something to list) and `cache/`.
3. A manifest: stage `native-probe`, unit `probe-<p>`, the invocation id of step 2 (`mint_invocation_id()`), owner `probe`, `workspace_root` the scratch dir, model and effort the provider's floor rung of SK2 (`gpt-6.1-terra`/`high` for Codex, `gemini-helium`/`high` for agy, from the constants of `codex.rs` and `loom/src/agy/mod.rs`), `deadline_secs` `PROBE_DEADLINE_SECS` = 600, `provider` p, `subagents: true`, `subagents_off: None`. The brief is the constant `PROBE_BRIEF`:

```text
This is a probe of subagent support. Do not write, create or delete any file.
Start two subagents of your own at the same time. Ask the first to list the files in the
current directory and report how many there are. Ask the second to report the name of the
current directory and, if it can start a subagent of its own, to have that one report the
number of characters in that name. Wait for both answers, then reply in one line with the
count and the name.
```

   `store::create_invocation(work, &manifest, PROBE_BRIEF.as_bytes())`.
4. Spawn `subagents supervise --dir <invocation dir>` with `LOOM_WORK_DIR` the probe's `work/` and `XDG_CACHE_HOME` the probe's `cache/` (the supervisor makes a stage build cache there, so nothing of loom's is left outside `P`), stdout and stderr to `<run root>/supervisor.log`. Wait at most `PROBE_DEADLINE_SECS + 120` s; past it, `store::write_cancel` and wait 60 s more; then report a hung supervisor as an error naming its pid (never kill: the boundary's own teardown and proof apply).
5. `let (state, events) = index::unit_snapshot(work, "native-probe", unit)`. When its `outcome` is not `Some(Succeeded)`, the run says nothing of the provider: the record is `NotRun` with the one reason `"the probe's worker ended <outcome>: <outcome_reason>"`, and nothing is evaluated. A worker that succeeded with an `ownership` other than `Released` is `NotRun` too, with `"loom could not prove that the probe's processes ended"`. Continue with step 7.
6. Facts: `children` = `state.children`; `lives` = the `(id, live)` of every `Child` event of `events`, in order; `log_capped`: `provider.log` ends with the capped marker; `tokens`: `crate::tokens::children::child_tokens(work, None, "native-probe")` (the daemon's reader; `None` takes the host Codex sessions tree, where a Linux worker's rollouts land and a macOS worker's are reclaimed); `unattributed` (completeness, NS2), by the private `unattributed(p, dir, &state, since)` that `audit_unit` uses too, `since` the time step 4 spawned the supervisor:
   - Codex: `crate::tokens::children::foreign_rollouts(None, since, <state.thread_id>, <the ids of state.children>)`; `None` without a thread id.
   - agy: from `<dir>/provider.log` itself: every distinct string value of a `sessionId` key (at any depth of a frame that parses as JSON) that is neither the worker's session nor a journalled child is an unattributed record; when no frame carries the worker's own session id, `None` (the probe cannot tell).

   `let reasons = subagent_gate::evaluate(&facts)`; verdict `Pass` when empty, else `Fail`.
7. Read `installed_version(p)` again: when it is not `version`, the program changed under the run and the record is `NotRun` with `"<p> changed from <version> to <the new one> while the probe ran"`. Write `scrub_capture(provider.log)` to `P/<p>-capture.jsonl` (when there is a log). Build `ProbeRecord { v: 1, provider, program_version: version, loom_version: env!("CARGO_PKG_VERSION"), probed_at, verdict, reasons, children: ProbeChild per child (`child-<n>`, started = a `true` in `lives`, ended, asked = title present, tokens = reported total), capture: Some(..) or None }`. Save it with `save_record`, except a `NotRun` record while a `Pass` or `Fail` record of this program version exists: that one stays, since a run without an answer takes back no evidence. Remove the run root by the rule of step 2 (only when released) and return the record.

`scrub_capture(log)`: per line; a line that is not JSON becomes `{"loom":"unparsed line"}`. Walk the value: an object key named `id` or ending in `Id`, `Ids` or `_id` with a string value, or an array of strings, → each `<id-N>`; an object key that is itself UUID-shaped (8-4-4-4-12 hex; Codex keys `agentsStates` by thread id) → `<id-N>`; any string → every UUID-shaped substring → `<id-N>`, then every substring that starts with `/` and continues with a path character run of at least two segments, or starts with `~/`, → `<path>`; the home directory's name and the user's login name (from `HOME`, `USER`) anywhere → `<user>`. N is stable per distinct original value within one capture. Numbers, booleans, `null` and all other keys are kept, so present, `null` and absent stay distinguishable (NS4).

`commands/subagents/probe.rs::run(provider)`: first, when `LOOM_SESSION_ID` or `LOOM_STAGE_ID` is set, print `probe runs only from the loom daemon or by the user, outside a stage session` to stderr and return 2 (a private `refused(session: Option<&OsStr>, stage: Option<&OsStr>) -> bool` decides). Then parse `codex` or `agy`; call `run_probe`; print `<p> subagents probe: pass`, `fail` or `not run`, then one line per reason, one per child (`child-1: started, ended, asked, 1234 tokens` or `.. tokens not reported`), the capture path when there is one, and `state: <subagent_gate::state_lines(&[p])>`; exit 0 on pass, 1 on fail, 2 on `not run` and on an error (printed to stderr; the key off and a probe that runs already are errors). By hand it runs the whole probe, for agy too, whatever the installed version.

`ensure_probed(provider)` (NS3; `subagent_gate::launch_decision` calls it whenever the key is on and the answer is off): returns at once. Under `cfg!(test)` it does nothing. It returns too when a check of this provider started less than 60 s ago in this process (a `static` `Mutex<HashMap<Provider, Instant>>`). Otherwise a thread runs `check`, so that no tick waits for a program. `check(p, now, version, reports, launch)` is a private function that holds the whole schedule and takes what touches the machine as arguments, so that a test drives it with a clock and counters: `version: impl Fn() -> Result<String, String>` (`installed_version`), `reports: impl Fn() -> anyhow::Result<bool>` (step 3), `launch: impl FnOnce() -> anyhow::Result<()>` (step 4: spawn and wait):

1. `installed_version(p)`; an error is logged and ends the check.
2. A private pure `probe_due(record: Option<&ProbeRecord>, version, now) -> bool`: no record, or one of another version: true; `Pass` or `Fail` of this version: false; `NotRun` of this version: true from `PROBE_RETRY_SECS` = 21600 (6 h) after `probed_at`. An unreadable record ends the check (the gate shows its error). The deadline is the saved record's own `probed_at`, so it holds for a daemon that kept running and for one that started since.
3. For agy, `reports` looks at the program itself, without starting it. The protocol names no answer by which an agent announces subagent reporting (its RFD "subagents": the client alone advertises, NS4a), so the `initialize` answer proves nothing; a program that never holds the name of an update cannot send one. A private pure `holds_subagent_reporting(program: impl Read) -> io::Result<bool>` reads the file `find_agy_path` names (canonicalized) in chunks, each search overlapping the last chunk by the longest name less one byte, for two names: `agent_message_chunk`, which every agy loom works with sends, and `subagent_update`. `false` only when the first is there and the second is not; when the first is missing too (a wrapper script, a packed program) the file says nothing and the answer is `true`, so the probe runs. agy 1.6.2 holds the first and not the second (read on 2026-12-23). `false`: under the lock, with the record read again, save a `Fail` record of this version with the one reason `this agy version has no subagent reporting`, no children and no capture, and stop. An error reading the file is logged and ends the check. For Codex `reports` is always `true`.
4. `launch`: only while `lock(p)` is free, spawn `subagents probe --provider <p>` with stdout and stderr to `P/<p>-probe.log`, and wait for it. When it ended without a record of this version newer than its start, and `lock(p)` is free (else another probe runs and will write one), save a `NotRun` record with the reason `"the probe could not run; see <log path>"`, by the rule of step 7 above.

So an installation gets one verdict per provider and program version; `Pass` and `Fail` are never repeated by the daemon, and a run without an answer costs at most one more run every 6 hours, only while units of that provider are admitted. The probe outlives a daemon that stops: it is bounded by its own deadline and writes its own record. Two daemons on one machine share the lock and the record. Any error on this path is logged with `tracing::warn!` and starts nothing: a unit is never delayed or failed by the probe.

`audit_unit(work_dir, stage_id, unit_id)` (NS2 on a real unit; stage `dispatch` calls it when a native entry's worker has ended). Return at once unless the unit's latest invocation has `subagents: true`. Only that invocation's own session is judged: `unattributed(provider, <its invocation dir>, &state, <its manifest's created_at>)`. A sibling unit that still runs, and any other Codex session in the same worktree, has another session id and is never read. `Some` and not empty: `subagent_gate::void_record(provider, "unit <unit> of stage <stage>: <n> record(s) the provider wrote belong to no worker or reported subagent")` and one `tracing::warn!`; the provider's subagents are then off for every later unit until a new probe passes, and every status surface shows that reason. `None` (it cannot tell) and any error change nothing and are logged: the probe proved the join for this program version. The function returns nothing and never fails or delays a unit.

## Tests (`subagent_probe_tests.rs`)

- `scrub_replaces_paths_ids_and_user`: a constructed Codex and a constructed agy log (both marked constructed) with absolute paths, UUIDs, `threadId`, `sessionId`: none survives; the same id maps to the same `<id-N>` twice.
- `scrub_replaces_ids_in_keys_and_lists`: `receiverThreadIds` with two UUIDs and `agentsStates` keyed by one of them: no UUID remains, and the key and the list element share one `<id-N>`; `thread_id` with a value that is no UUID is replaced too.
- `scrub_keeps_forms`: `"title": null` stays `null`, an absent key stays absent, numbers stay numbers.
- `scrub_survives_garbage`: a non-JSON line and the capped marker.
- `facts_from_a_constructed_record`: a work root built with the store and a journal holding `ThreadStarted`, `Child` start and end events: the private facts builder (step 6 without the token call; inject `Vec<ChildTokens>`) yields the children, their `lives` in journal order and `log_capped` as written.

- `agy_sessions_outside_the_family_are_unattributed`: a constructed agy log with frames of the parent session, one journalled child and one further `sessionId`: the private helper returns that one id; a log without the parent's session id returns `None`.
- `a_probe_is_due_once_per_version`: `probe_due` with no record, another version, `Pass`, `Fail`, `NotRun` of 5 h 59 min and of 6 h (pass the clock in; never sleep).
- `a_second_probe_is_refused_while_one_runs`: with `lock(p)` held through a second open file, `run_probe(p)` is `Err` and leaves an existing `run-<p>-*` directory in place (the lock comes before `installed_version`, so no program is run).
- `a_run_that_did_not_succeed_is_not_evaluated`: the private record builder on a seeded state with outcome `Failed` and the reason "429 Too Many Requests" gives `NotRun` with that text and no "started no subagent"; `Succeeded` with ownership unverified gives `NotRun`; the same state `Succeeded` without children gives `Fail`.
- `a_run_without_an_answer_keeps_a_verdict`: a `NotRun` record saved over a `Pass` of the same version leaves the `Pass`; over one of another version it replaces it.
- `a_program_without_the_update_name_has_no_reporting`: `holds_subagent_reporting` over bytes in memory: only `agent_message_chunk` → false; both names, also with `subagent_update` split over two chunks → true (a later version is probed); neither → true.
- `one_launch_per_version_and_a_retry_after_six_hours`: `check` with a redirected user directory, a passed-in clock and a launcher that counts and saves a `NotRun` record: no record → one launch; again 5 h 59 min after the record → none; at 6 h → one more, read from the saved record alone, as a daemon that started since would; a `Pass` and a `Fail` of the version → none; another version → one; `reports` false → no launch and a `Fail` record with the reason.
- `a_provider_whose_key_is_off_is_not_probed`: with `native.codex_subagents = false` in the redirected configuration `run_probe` is `Err` naming the key, and no `native-probes` directory exists.
- `only_a_released_run_is_swept`: `sweep` over three seeded run roots: one terminal and released (removed), one terminal with ownership unverified (kept, `Ok`), and one not terminal whose `supervisor.json` names this test process (kept, `Err` naming the pid).

- `an_agy_unit_with_a_hidden_session_voids_the_record`: a redirected user directory with a passing agy record; a work root seeded with one agy unit (`subagents: true`), its journal naming child c1, and a `provider.log` with frames of the parent session, of c1 and of a third session: after `audit_unit` the record's verdict is `Fail` and its reason names the unit. The same unit with `subagents: false`, one whose log holds only the family, and one beside a sibling unit whose own log names other sessions: the record is unchanged.

In `commands/subagents/probe.rs` (`#[cfg(test)] mod tests`): `a_stage_session_is_refused` (`refused` with either variable set is true, with neither false).

No test starts a provider or the supervisor.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_probe
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::probe
cargo build --manifest-path loom/Cargo.toml
rustfmt --edition 2021 --check loom/src/native_worker/subagent_probe.rs loom/src/native_worker/subagent_probe/scrub.rs loom/src/native_worker/subagent_probe/background.rs loom/src/native_worker/subagent_probe_tests.rs loom/src/commands/subagents/probe.rs
```

## Traps

- The probe runs outside any project: no `.loom` of the current directory is read or written.
- The supervisor's `claim::stage_cache_of` derives the stage cache from the invocation directory's third ancestor (`work/`) and `XDG_CACHE_HOME`, and creates it: you create nothing for it.
- Codex writes its session files where every native worker's go (`~/.codex/sessions`); the probe leaves them there.
- `cfg!(test)` is false in the targets under `loom/tests/`: one that runs a real daemon and admits a native unit must set `native.codex_subagents` and `native.agy_subagents` to false in its own `LOOM_HOME`. Report any you find.
- `subagent_probe.rs` has a limit of 400 lines and will pass it with all of this: put `scrub_capture` into `loom/src/native_worker/subagent_probe/scrub.rs` and `ensure_probed` with `check` and `holds_subagent_reporting` into `loom/src/native_worker/subagent_probe/background.rs` (private modules of the file, re-exported), both yours.
- The scrubbed capture is the input of the fix when the gate fails (NS4): keep frames whole, only values replaced.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +450); what the supervisor needed that the brief did not name.

Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s5-probe

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts with s1, s2, s3, s4 and s6; it calls s4's and the tokens stage's functions only through the skeleton's signatures. Why: it starts a real provider through the real boundary and supervisor outside any stage, and its scrub decides what of a user's provider traffic is written to disk.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed: every fixture you build from it carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS3: `loom subagents probe --provider <codex|agy>` runs one native worker with subagents on, keeps the scrubbed provider frames, evaluates NS2 with the daemon's own readers, writes the record and prints it. The daemon runs it by itself in the background at the first unit it admits for a provider with no record for the installed program version (`ensure_probed`), and the user may run it by hand; no stage session runs it.

## Files you own

- `loom/src/native_worker/subagent_probe.rs` (created by the skeleton; bodies of `run_probe` and `scrub_capture`)
- `loom/src/native_worker/subagent_probe_tests.rs` (new; `#[cfg(test)] #[path = "subagent_probe_tests.rs"] mod tests;`)
- `loom/src/commands/subagents/probe.rs` (created by the skeleton; body of `run`)

Remove the `Inert:` doc lines and replace each `todo!("replaced by stage native-subagents")` you fill: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `supervisor/mod.rs` (`run_from_dir`, `claim::stage_cache_of`), `supervisor/io.rs` (`provider.log`: one re-serialised frame per line, capped at `MAX_RECORD_BYTES`, then the line `{"loom":"provider log capped"}`), `runner.rs` (how the daemon spawns `subagents supervise --dir`), `store.rs` (`create_invocation`, `invocation_dir`, `write_cancel`), `ids.rs` (`mint_invocation_id`), `index.rs` (`unit_state`), `subagent_gate.rs`, `tokens/children.rs`, `codex.rs` and `agy/mod.rs` (model ids).

## The change

`run_probe(p)`:

1. `let version = subagent_gate::installed_version(p)?` (an `Err` ends the probe: no record is written).
2. A fresh root `<loom user dir>/native-probes/run-<p>/` (remove a previous one; create 0700), holding `work/` (the work root the store writes under) and `scratch/` (the empty directory the worker runs in; create one file `README.txt` with the line `probe`, so the task has something to list).
3. A manifest: stage `native-probe`, unit `probe-<p>`, `mint_invocation_id()`, owner `probe`, `workspace_root` the scratch dir, model and effort the provider's floor rung of SK2 (`gpt-6.1-terra`/`high` for Codex, `gemini-helium`/`high` for agy, from the constants of `codex.rs` and `agy/mod.rs`), `deadline_secs` `PROBE_DEADLINE_SECS` = 600, `provider` p, `subagents: true`, `subagents_off: None`. The brief is the constant `PROBE_BRIEF`:

```text
This is a probe of subagent support. Do not write, create or delete any file.
Start two subagents of your own at the same time. Ask the first to list the files in the
current directory and report how many there are. Ask the second to report the name of the
current directory and, if it can start a subagent of its own, to have that one report the
number of characters in that name. Wait for both answers, then reply in one line with the
count and the name.
```

   `store::create_invocation(work, &manifest, PROBE_BRIEF.as_bytes())`.
4. Spawn the running loom executable (`boundary::loom_program::current()`) with `subagents supervise --dir <invocation dir>`, stdout and stderr to `<run root>/supervisor.log`, as `runner.rs` does; wait at most `PROBE_DEADLINE_SECS + 120` s; past it, `store::write_cancel` and wait 60 s more; then report a hung supervisor as an error naming its pid (never kill: the boundary's own teardown and proof apply).
5. Facts: `index::unit_state(work, "native-probe", unit)` → `children`; `log_capped`: `provider.log` ends with the capped marker; `tokens`: `crate::tokens::children::child_tokens(work, None, "native-probe")` (the daemon's reader; `None` takes the host Codex sessions tree, where a Linux worker's rollouts land and a macOS worker's are reclaimed).
   `unattributed` (completeness, NS2), with `known` = the parent's thread or session id and every journalled child id. Codex: `crate::tokens::children::foreign_rollouts(None, <the probe worker's working directory, as its manifest names it>, <the time step 4 spawned the supervisor>, &known)`. agy: from `provider.log` itself: every distinct string value of a `sessionId` key (at any depth of a frame that parses as JSON) that is not in `known` is an unattributed record; when no frame carries the parent's own session id, `None` (the probe cannot tell).
6. `let reasons = subagent_gate::evaluate(&facts)`; verdict `Pass` when empty. Write `scrub_capture(provider.log)` to `<loom user dir>/native-probes/<p>-capture.jsonl` (0600, no-follow). Build `ProbeRecord { v: 1, provider, program_version: version, loom_version: env!("CARGO_PKG_VERSION"), probed_at, verdict, reasons, children: ProbeChild per child (`child-<n>`, started true, ended, asked = title present, tokens = reported total), capture }`, `save_record`, remove `run-<p>/` when the supervisor exited (keep it when it did not), return the record.

`scrub_capture(log)`: per line; a line that is not JSON becomes `{"loom":"unparsed line"}`. Walk the value: an object key named `id` or ending in `Id` with a string value → `<id-N>`; any string → every UUID-shaped substring (8-4-4-4-12 hex) → `<id-N>`, then every substring that starts with `/` and continues with a path character run of at least two segments, or starts with `~/`, → `<path>`; the home directory's name and the user's login name (from `HOME`, `USER`) anywhere → `<user>`. N is stable per distinct original value within one capture. Numbers, booleans, `null` and the set of keys are kept, so present, `null` and absent stay distinguishable (NS4).

`commands/subagents/probe.rs::run(provider)`: parse `codex` or `agy`; call `run_probe`; print `<p> subagents probe: pass` or `fail`, then one line per reason, one per child (`child-1: started, ended, asked, 1234 tokens` or `.. tokens not reported`), the capture path, and `state: <subagent_gate::state_lines(&[p])>`; exit 0 on pass, 1 on fail, 2 on an error (printed to stderr).

`ensure_probed(provider)` (NS3; called by `subagent_gate::launch_decision` when no record exists for the installed version): returns at once, and under `cfg!(test)` does nothing. Otherwise, once per (provider, version) in this process (a `static` `Mutex<HashSet<..>>`) and once across processes (create `<loom user dir>/native-probes/<p>.probing` with `create_new`, holding the version and the time; an existing file younger than `PROBE_DEADLINE_SECS + 300` s means a probe runs: return; an older one is replaced): spawn the running loom executable with `subagents probe --provider <p>`, stdin null, stdout and stderr to `native-probes/<p>-probe.log` (0600, no-follow), and hand the child to a thread that waits for it, removes the `.probing` file, and, when the child ended without writing a record for that version (exit 2, a signal), saves a `ProbeRecord` with verdict `Fail` and the one reason `"the probe could not run; see <log path>; run 'loom subagents probe --provider <p>' to try again"`. So an installation probes a provider once per program version, pass or fail, and never again by itself; the command is the way to repeat it. Any error on this path is logged with `tracing::warn!` and starts nothing: a unit is never delayed or failed by the probe.

`audit_unit(work_dir, stage_id, unit_id)` (NS2 on a real unit; stage `dispatch` calls it when a native entry's worker has ended). Return at once unless the unit's latest manifest has `subagents: true`. `known` = the thread or session id and every journalled child id of every native unit of the stage (`index::load_stage`), so that a sibling unit's records are never read as hidden children. Codex: `crate::tokens::children::foreign_rollouts(None, <the manifest's workspace root>, <the earliest start of a native unit of the stage>, &known)`. agy: the session ids of the unit's `provider.log` outside `known`, by the helper of step 5. `Some` and not empty: `subagent_gate::void_record(provider, "unit <unit> of stage <stage>: <n> record(s) the provider wrote belong to no worker or reported subagent")` and one `tracing::warn!`; the provider's subagents are then off for every later unit until a new probe passes, and every status surface shows that reason. `None` (it cannot tell) and any error change nothing and are logged: the probe proved the join for this program version. The function returns nothing and never fails or delays a unit.

## Tests (`subagent_probe_tests.rs`)

- `scrub_replaces_paths_ids_and_user`: a constructed Codex and a constructed agy log (both marked constructed) with absolute paths, UUIDs, `threadId`, `sessionId`: none survives; the same id maps to the same `<id-N>` twice.
- `scrub_keeps_forms`: `"title": null` stays `null`, an absent key stays absent, numbers stay numbers.
- `scrub_survives_garbage`: a non-JSON line and the capped marker.
- `facts_from_a_constructed_record`: a work root built with the store and a journal holding `ThreadStarted`, `Child` start and end events: the private facts builder (step 5 without the token call; inject `Vec<ChildTokens>`) yields the children and `log_capped` as written.

- `agy_sessions_outside_the_family_are_unattributed`: a constructed agy log with frames of the parent session, one journalled child and one further `sessionId`: the private helper returns that one id; a log without the parent's session id returns `None`.
- `a_probing_marker_is_respected_and_ages_out`: the private marker helper returns "running" for a fresh file and replaces one older than the bound (pass the clock in; never sleep).

- `an_agy_unit_with_a_hidden_session_voids_the_record`: a redirected user directory with a passing agy record; a work root seeded with one agy unit (`subagents: true`), its journal naming child c1, and a `provider.log` with frames of the parent session, of c1 and of a third session: after `audit_unit` the record's verdict is `Fail` and its reason names the unit. The same unit with `subagents: false`, and one whose log holds only the family: the record is unchanged.

No test starts a provider or the supervisor.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_probe
cargo build --manifest-path loom/Cargo.toml
rustfmt --edition 2021 --check loom/src/native_worker/subagent_probe.rs loom/src/native_worker/subagent_probe_tests.rs loom/src/commands/subagents/probe.rs
```

## Traps

- The probe runs outside any project: no `.loom` of the current directory is read or written.
- The supervisor's macOS launch needs a stage cache under the work root (`claim::stage_cache_of`): read how it is derived and create what it needs under `work/`.
- The scrubbed capture is the input of the fix when the gate fails (NS4): keep frames whole, only values replaced.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +220); what the supervisor needed that the brief did not name.

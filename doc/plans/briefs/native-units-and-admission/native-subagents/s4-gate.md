Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s4-gate

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts with s1, s2, s3, s5 and s6. Why: the gate decides when the boundary launch changes; a wrong verdict, a stale record or a version test that passes on error turns unproven provider behaviour on for every native worker.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS2 and the state half of NS3: the probe record, its file, the version test, the verdict over a capture, the decision written into each run's manifest, and the state line every surface prints. Fail closed: any error reading the key, the record or the installed version leaves subagents off, with the reason. "Off" for Codex means the worker has no subagent tool (s1); for agy it means loom does not opt in, and agy 1.6.2 may still use subagents, whose tokens are in the unit's combined figure (NS4a): the state line says so.

## Files you own

- `loom/src/native_worker/subagent_gate.rs` (created by the skeleton with the types and stubs; bodies yours)
- `loom/src/native_worker/subagent_gate_tests.rs` (new; `#[cfg(test)] #[path = "subagent_gate_tests.rs"] mod tests;`)

Replace every `todo!("replaced by stage native-subagents")` of the file: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `user_config/mod.rs` (`loom_user_dir`, `UserConfig::load`, the two getters), `codex.rs` (`find_codex_path`), `loom/src/agy/mod.rs` (`find_agy_path`), `native_worker/model.rs` (`Provider`, `NativeChild`), `tokens/children.rs` (`ChildTokens`, a stub of the stage beside), `supervisor/preflight.rs` (how the supervisor finds each program), the contract file `subagent_gate_contract_tests.rs`.

## The change

- `record_path(p)`: `loom_user_dir()?.join("native-probes").join("<p>.json")` with `<p>` `codex` or `agy` (`Provider`'s serde name).
- `load_record(p)`: absent → `Ok(None)`; read with a bounded no-follow reader (search `crate::fs::safe_read`; 64 KiB); parse; `v != 1` or a provider other than `p` → `Err`.
- `save_record(r)`: create `native-probes` 0700, write the JSON pretty-printed with `crate::fs::safe_replace::replace_private(<user dir>, "native-probes/<p>.json", bytes)` (atomic, no-follow, 0600).
- `installed_version(p)`: the program as the supervisor finds it (`find_codex_path` or `find_agy_path`, canonicalized); `<program> --version` with stdin null, `AGY_CLI_DISABLE_AUTO_UPDATE=1` for agy, under `crate::process::run_bounded_output` with 10 s; the first non-empty stdout line, trimmed, at most 200 bytes at a char boundary; non-zero exit, timeout or empty → `Err(text)`. Cache an `Ok` by (canonical path, file length, modified time) in a `static` `Mutex<HashMap<..>>` for the process's life: the daemon admits many units, and a reinstall changes length or time.
- `evaluate(facts)`: reasons, in this order, each a full sentence: no children → `"the worker started no subagent, so the capture shows nothing of one"`; exactly one child → `"the worker started one subagent where the probe asks for two at the same time, so the capture shows nothing of subagents that run together"` (ruled on 2026-12-20: one child proves little); `log_capped` → `"the provider log reached its cap, so the capture is incomplete"`; `unattributed` `None` → `"the probe cannot tell whether the provider wrote records for subagents it did not report"`; `Some(ids)` not empty → `"<n> record(s) the provider wrote for this run belong to neither the worker nor a reported subagent"` (completeness, NS2: a provider that hides a child never passes with a silent zero); at least two children, but no point of `lives` at which two children the worker itself started (`parent` is `None`) were live together → `"no two subagents the worker itself started were seen running at the same time"` (walk `lives` in order with a set of the live direct ids: children that ran one after the other, and one child with a child of its own, do not pass); per child, named `child-<n>` by journal order: no `lives` entry of it with `true` → `"child-<n>: the worker's stream reported no start"`; `!ended` (its last report is no end, also when it ended once and ran again) → `"child-<n>: the worker's stream reported no end"`; no `ChildTokens` for its id, or `!reported` → `"child-<n>: no token figures of its own"` (one figure for parent and children together never passes, NS2); `reported` with `total == 0` → `"child-<n>: its token figures are zero"`. What it was asked is not required.
- `evaluate` judges a run whose worker ended `Succeeded` and whose processes are proven gone; s5 never calls it for another end.
- `decide(p, key_on, record, installed)`: key off → `off_reason` `"native.<p>_subagents is false"`; record `None` → `"no probe yet; the daemon starts one at the first <p> unit it admits, or run 'loom subagents probe --provider <p>'"`; `installed` `Err(e)` → `"the installed <p> version cannot be read: <e>"`; versions differ → `"the probe was made with <p> <recorded>; <installed> is installed; the daemon starts a new one at the next <p> unit it admits"`; verdict `NotRun` → `"the probe of <date> could not run: <reasons joined by '; '>; the daemon tries again 6 h after it, or run 'loom subagents probe --provider <p>'"`; verdict `Fail` → `"the probe of <date> failed: <reasons joined by '; '>"`, with `"; see <capture>"` when there is one; else `on: true, off_reason: None`. The key is checked first: a provider the user turned off reads "off by key" whatever the record says. The key never turns a failing provider on.
- `void_record(p, reason)` (NS2 on a real unit, ruled on 2026-12-20: no accounting, no subagents): `load_record(p)`; None is `Ok(())`; else the same record with `verdict: Fail` and `reasons: vec![reason.to_owned()]`, saved. `decide` then answers off with that reason until a new probe writes a passing record; the daemon starts no probe by itself for a version whose verdict is `Pass` or `Fail`, so the user runs `loom subagents probe --provider <p>` after reading the reason.
- A private `current(p)`, lazy in this order: the getter of `UserConfig::load()` (off → answer, nothing else is read); `load_record(p)` (`Err` → off, `"the probe record cannot be read: <e>"`; `None` → `decide` with no record, and no program is run); `installed_version(p)`. Two rules hold in the lib test binary (`cfg!(test)`): with no user-config redirect in force there is no record (`record_path` would name the operator's real loom home; the redirect is private to `user_config`, so compare `loom_user_dir()` with `<home directory>/.loom` and with the directory `LOOM_HOME` names), and `current` passes `decide` the version `Err("no provider program runs in a unit test")` instead of calling `installed_version`. So no test of another stage that admits a unit or publishes a scheduling report reads the operator's record or starts `codex` or `agy`.
- `launch_decision(p)`: `current(p)`; remove its `Inert:` doc line. It is called only where the daemon admits a native unit (stage `native-lane`, `admit_unit`), so it is also where the daemon starts the probe by itself (NS3): when the key is on and the answer is off, write the call exactly as `subagent_probe::ensure_probed(p)` (import the module: `use super::subagent_probe;`; `integration-verify` searches for that form) and return the off answer unchanged. `ensure_probed` returns at once and decides on its own thread whether a probe is due. The unit never waits for the probe: it starts without subagents.
- `state(p)`: `On`, `OffByKey` or `Off(reason)` from `current(p)`; it never starts a probe (every status surface calls it). `state_lines(ps)`: `"<p> subagents: on"`; for Codex `"codex subagents: off (native.codex_subagents = false)"` and `"codex subagents: off: <reason>"`; for agy, whose subagents loom cannot switch off (NS4a), `"agy subagents: off: not reported separately; agy may still use subagents, counted in the unit's total (<reason>)"`, with `native.agy_subagents = false` as the reason when the key is off.

## Tests (`subagent_gate_tests.rs`; install the user-config redirect as `user_config` tests do, `crate::user_config::redirect_user_config`, so records go under a temp dir)

- `evaluate_passes_only_a_complete_family`: two children of the worker (the least the probe accepts) whose `lives` overlap (c1 on, c2 on, c1 off, c2 off), both ended, both `reported` with figures, `unattributed: Some(vec![])` → no reason, and none with a third child whose `parent` is c2; each defect alone gives exactly its reason.
- `a_record_of_an_unreported_child_fails_the_gate`: the same family with `unattributed: Some(vec!["t-9"])` → the one "belong to neither" reason; with `None` → the "cannot tell" reason. Rejects a verdict that passes a provider whose children are partly hidden.
- `children_that_did_not_run_together_do_not_pass`: c1 on, c1 off, c2 on, c2 off → the "running at the same time" reason; the same with c2 on throughout and `parent: Some(c1)` (nested only) → that reason; c2 with an end and no start → the "no start" reason; c1 on, off, on with `ended: false` → the "no end" reason. Rejects a verdict that counts children and never looks at when they ran.
- `one_child_does_not_pass`: one ended child with figures and nothing unattributed: exactly the one-subagent reason.
- `a_voided_record_keeps_subagents_off`: a passing record, same version, key on: on; after `void_record(p, "unit w1 of stage s: 1 record(s) ..")`: off, and the off reason holds that text; `void_record` with no record is `Ok` and writes nothing.
- `state_never_starts_a_probe`: with no record, `state(p)` returns `Off` and leaves no `native-probes` directory under the redirected user directory.
- `no_record_runs_no_program`: with a redirect and no record, `state(p)` is `Off` with a reason that starts with `no probe yet`; without a redirect the same (rejects a gate that reads the operator's loom home in a test).
- `a_probe_that_did_not_run_says_when_it_is_tried_again`: a `NotRun` record of the installed version → off, the reason holds its text and `6 h`; a `Fail` record without a capture prints no `see`.
- `the_agy_line_states_the_limit`: every off line of agy holds `may still use subagents`; no Codex line does.
- `one_figure_for_the_family_does_not_pass`: children ended, `tokens` empty (the provider reported only a parent total) → the "no token figures of its own" reason per child.
- `decide_fails_closed`: the six off cases (key, no record, version unreadable, version differs, `NotRun`, `Fail`) give their texts; a passing record with the same version and the key on → on.
- `the_key_never_turns_a_failure_on`: key on, record `Fail` → off with the failure reason.
- `record_round_trip_and_damage`: save then load equal; a record with `"v": 2`, an unknown field, or `provider` `agy` in `codex.json` → `Err`, and `launch_decision` reads off.
- `version_line_is_bounded`: a 500-byte first line → 200 bytes; empty output → `Err` (test the pure line-picking helper, never a real program).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_gate
rustfmt --edition 2021 --check loom/src/native_worker/subagent_gate.rs loom/src/native_worker/subagent_gate_tests.rs
```

## Traps

- No test runs `codex` or `agy`.
- The file stays under 400 lines: put the version cache in a private submodule of the file if it grows.
- `launch_decision` is called by the daemon once per admitted native unit (stage native-lane's line): keep it cheap after the first call per program.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +230); assumptions.

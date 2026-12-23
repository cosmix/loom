# Stage Throughput
>
> Slow stages and delivery slips

## One Stage Took 5.9 Hours for Five Units and 17 Contracts

**What happened:** minutes counted from the start of the contract session.

| Window | Minutes | What ran | Defect |
| --- | --- | --- | --- |
| 0-25 | 25 | contract session | three web contracts frozen with run directory `.`, where they cannot run |
| 27-137 | 110 | 18 codex jobs in 6 waves | one unit ran as five serial cold jobs (79 min); each wave waited for its slowest job; effort xhigh |
| 137-193 | 56 | tests, a tree-editing mutation pass (35), logic probe (13) | serial passes; the first review started at minute 193 and found 7 major defects |
| 193-305 | 112 | 4 review rounds (14 min of review), 8 codex fix jobs | each fix a cold job; one hit the 1500 s deadline and returned nothing |
| 305-352 | 47 | contract trial, 3 disputes, 3 fresh sessions, completion | the run-directory defect, a frozen file over the commit hook's size limit, 3 test-integrity events and a wiring gap, found one after the other |

**Why:** five loom defects, none specific to the project: fixes routed back to cold codex jobs; one unit built as serial codex slices behind wave barriers; verification passes run one after the other at the end; completion blockers that surfaced one at a time, each dispute replacing the session; and a hook refusal on a help call.

**Prevention:**

- Fixes never go to codex; a codex start is refused after an unscoped review round. Codex runs at effort high.
- Dependent codex units are chained with `--after`, never held in orchestrator waves.
- Review a finished unit with a scoped round while others are being written; start the logic probe once its files are done; put no tree-editing pass on the critical path.
- Run `loom check <stage-id> --static` before spending a completion; file several disputes, then `loom stage verdict --wait`.
- A contract runs from its package root, and the freeze refuses a JavaScript red that only proves a wrong run directory; the contract writer reads the commit hook before writing.
- Plan every stage under 90 minutes of critical path; `loom plan verify` warns past 16 contracts.

## A Contract Fixture Called the Create-Only `save_stage` on an Existing Stage

**What happened:** two frozen contracts panicked with `Stage already exists` for every implementation, so the red they froze proved nothing and both needed a contract dispute with replacements.

**Why:** the writer's helper loaded the fixture's stage and wrote it back with `save_stage`, which only creates (`fs/stage_store/persistence.rs`). A red outcome does not show that the failure is the missing behaviour.

**Prevention:** change an existing stage in a fixture with `fs::stage_store::update_stage`. Read each red contract's failure message before freezing; a panic in setup is a fixture defect.

## A Worker's Rename Broke the Stage's Wiring Pattern

**What happened:** a review-fix brief let the worker replace `package_runner_in`; the next round found the stage's wiring check broken.

**Why:** the brief did not list the names the plan's `wiring` patterns pin.

**Prevention:** before briefing a rename, `rg` the stage's wiring patterns and name the symbols that keep their names.

## A New Lint Allow Passed Its Stage and Failed Integration-Verify

**What happened:** `#[allow(clippy::too_many_arguments)]` failed `tests/file_shape_contracts.rs::no_too_many_arguments_allow` only in integration-verify; the stage's reviewer had filed it as a suggestion.

**Why:** the stage's scoped test filters never ran that integration target.

**Prevention:** a stage that adds a lint allow runs the `file_shape_contracts` target; reviewers treat a new clippy allow as a finding in this repository.

## A Fix Worker Reported a Test That Was Not in the Tree

**What happened:** the report named a new hook test that no file held.

**Why:** the report was taken as the record of what changed.

**Prevention:** compare a worker's changed-file list with `git status` before relying on a test it claims.

## A Pending Background Restore Overwrote Later Edits

**What happened:** a fail-before experiment ran in a background shell that restored a file from a snapshot after cargo exited; edits made to the file meanwhile were lost.

**Why:** the restore wrote the snapshot whenever the build finished, whatever the file held by then.

**Prevention:** never edit a file whose restore is pending; restore in the foreground or run the experiment in a separate copy.

## A Hand-Rolled Wait on a Completion Job Hung on Stdin

**What happened:** a background loop ran `rg -q` over a record path that does not exist for completion jobs; with an empty file list `rg` read stdin and hung about 15 minutes after the job had finished.

**Why:** completion records were assumed to share the check jobs' directory.

**Prevention:** wait on a completion by rerunning `loom stage complete <stage-id>`; guard any file loop against an empty path.

## Chained Memory Commands Lost the Later Notes

**What happened:** several `loom memory note` calls joined with `&&` stopped at one stale-knowledge note that lacked `Correction:`; the notes after it never ran, and the earlier ticket waited for a later relay.

**Why:** a refused note exits non-zero, which ends the chain and skips the relay hook for the whole Bash call.

**Prevention:** one `loom memory` write per Bash call, and every stale-knowledge note carries `Correction:`. A loop of `resolve` calls stays within the session's 32 unconsumed relay tickets: batch under that and check `loom memory pending --strict` after.

## The Idle-Stop Background Notice Re-Armed on Every Heartbeat

**What happened:** An unattended stage session waiting on 8 background tasks got the idle-stop background block after every turn end. An earlier fix had made that block uncounted, which left "the heartbeat timestamp changed" as its only limiter, and every tool call and every SubagentStop refreshes the heartbeat.

**Why:** The fix removed the cap without adding another limit, and it did not ask why the session counted as idle at all. `session_child_disposition` read only the lifecycle journal, which gets a Claude subagent at SubagentStop and never at start, so a running subagent left the session `NoChildren`. The test pinned the re-arming as intended behaviour.

**Prevention:** When a guard is exempted from its cap, give it a replacement bound (once per session, or a flag in its marker) and test it across several heartbeat changes. Before trusting a "children quiet" fact, check that the evidence source records the child's start as well as its end.

**Fix:** `subagent_lifecycle/claude_running.rs` pairs `starts.jsonl` rows with journal stop records, so an unpaired start younger than `unpaired_start_bound` makes the session `Active`. The `.idle-stop` marker carries a background-notice flag, so the background notice goes out once per session; the counted idle block and its cap are unchanged.

## Scratch Builds and Logs Filled or Clobbered the Shared Tmpfs

**What happened:** contract writers and workers built second copies of the loom crate under the session temp directory or the loom scratch directory, filled the tmpfs quota (`Disk quota exceeded`, linker crashes, lost command output), and one shared `CARGO_TARGET_DIR` between two source copies reran the other copy's test binary as a false failure. Workers and concurrent stage sessions logged to the same generic file name and read each other's output.

**Why:** the temp directory is one tmpfs with a quota, shared by every worker of a stage and by concurrent sessions; a debug loom target with incremental builds passes 15 GB; cargo reuses fingerprints across copies by mtime.

**Prevention:** check `df` before blaming the linker; build a second copy under the stage cache directory with `CARGO_INCREMENTAL=0` and debuginfo 0, one target directory per source copy, and delete it after use. Prefix scratch log names with the unit or stage id.

**Fix:** remove the extra targets and rebuild.

## Tests That Could Not Fail

**What happened:** a frozen contract looked a child up by its full thread id while published agent ids are shortened, so no implementation could pass; a test looked an agent up by its checkpoint key with a zero default, so it passed vacuously; a contract split its scenario over several test functions, so the named contract passed at the stage base.

**Why:** `unwrap_or_default` and `map_or(0)` hid a missed lookup, and only the named test is frozen.

**Prevention:** assert the lookup found something before asserting on it; select agents with `tests_fixture::agents_of`; one `#[test]` per contract with private assert helpers; run a contract against a scratch implementation before freezing.

**Fix:** assert on stage totals and merge the scenario into the named test.

## A Native Unit's Success Was Not Its Work

**What happened:** a Codex unit reported success with nothing implemented (a heredoc temp-file failure), and others returned with most brief-listed tests unwritten because `loom test` stays pending inside a native worker.

**Why:** the report was taken for the result.

**Prevention:** compare `git status` with the brief and check that the named acceptance tests exist before building on a native unit.

**Fix:** restart the unit on the next rung with the partial tree.

## A Denying Check Sat Behind a Fail-Open Exit

**What happened:** the spawn guard's unit-queue check came after early exits for missing `jq` and unreadable stdin, which let the call through.

**Why:** a fail-closed check was appended to a fail-open hook.

**Prevention:** decide whether a new denying check applies before the hook's first early exit, and test empty, cut and late stdin.

**Fix:** the check runs ahead of the fail-open exits.

## A Rule Guessed a Fact the Record Did Not Hold

**What happened:** a fix for a refused shifted start read any standing refusal as a refused shift, so a unit refused on its own lane was kept off a free licensed provider. The logic probe found it; two reviewers did not.

**Why:** the start refusal does not say which provider refused.

**Prevention:** when a rule needs a fact the record lacks, store the fact first.

**Fix:** `UnitTickState.refused_shifts` records the refused shift.

## Doctrine and Wiring Written From the Plan's Wording

**What happened:** doctrine text described daemon placement and ladder behaviour from the plan and offered a queue to stages that have none; two integration-verify wiring checks named the files the plan expected while the briefs put the calls one file away.

**Why:** neither was checked against the code or updated with the briefs.

**Prevention:** verify each daemon claim against `units/place.rs`, `units/decide/` and the fill path, and gate unit text on `Stage::has_unit_queue`. A wiring check names the file its brief assigns, or uses `reachable`.

**Fix:** rewrite the text against the code and dispute the wiring source.

## Parallel Units Copied What Neither Could Share

**What happened:** two parallel units duplicated a constant and a config-key check, and one copy (`load_strict`) read a damaged value as on.

**Why:** each unit owned only its files and could not widen visibility elsewhere.

**Prevention:** the brief names the shared owner and its visibility change; search for copied constants after a parallel wave.

**Fix:** one definition, visible to both.

## Smaller Slips From the Native Units Plan

**What happened:** a throttle row matched `529` as a substring of a request id; `loom usage` counted unreported children against the default Codex root while its rows came from `--codex-root`, and listed one child once per journaling invocation; contract files arrived as 0444 placeholders that the Write tool kept, failing rustfmt; `rm -rf` on a command-substituted variable was denied; a test passed `Stage::new`'s name as the id.

**Why:** a rule applied to one row only, a silent default root, a second consumer without the first's dedup, mount-point placeholders for denied absent paths (inferred), and unread signatures.

**Prevention:** numeric markers go through `contains_number`, tested inside an id and a duration; pass the Codex root to every rollout reader; a second consumer of `child_threads_in` applies the same dedup; a contract writer makes its own files 0644 before formatting; remove only literal paths; `Stage::new` takes a name and generates the id.

**Fix:** applied where each was found.

## Waiting and Verifying Inside a Multi-Worker Stage

**What happened:** `loom test` jobs timed out at 300 s before compiling; one unit's build error blocked every sibling's test after a long wait for a check slot; a test that `set_var`s `TMPDIR` raced every concurrent `tempfile::tempdir()`; `loom stage verdict --wait` refused with `mismatched Claude evidence` after a worker resumed for its own background job and stopped again.

**Why:** the 300 s limit includes the wait for cargo's build lock; the units build one worktree; the environment is process-wide; the resumed agent has no exact start row.

**Prevention:** pass `--timeout-secs 1500` for a wave's first build or compile the library first; pass a parent directory to the function under test instead of setting `TMPDIR`; tell workers to leave no background command running when they hand back. A skeleton stage runs its unit tests only after its last declaration is in.

**Fix:** rerun after the library builds; after such a verdict refusal, end the turn once the dispute is filed.

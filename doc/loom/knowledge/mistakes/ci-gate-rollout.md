# Ci Gate Rollout

> CI gate rollout slips: untested gates, known-red runs

## Strict CI Gates Reached Main Untested, and the macOS Job Grew to an Hour (2026-11-21)

**What happened:** about 80 commits from 2026-11-19 to 2026-11-21 reached CI in one push. They had made the main test step strict (`LOOM_TEST_REQUIRE_SANDBOX_FREE=1`), added strict confined toolchain probes and a macOS host-job lane that reruns the lib suite confined. No CI run had validated any of them. The first run failed on both OSes: the toolchain seeds were exported after the strict step, zsh was missing on Linux, kickoff-draft fixtures lacked a field made required, a new pass-cache test was not `#[serial]`, a hook-test helper raced on a broken pipe, and the confined bun, Go, Maven and Gradle probes could not reach toolchains installed under the runner's home. `Test (macos)` took 56 minutes, 19 of them compiling.

**Why:** strictness turns every skip into a failure, so each missing tool, unseeded cache or step-order slip fails, and nothing ran these gates before main. The macOS lib test build needs about 10 GB for one rustc while the runner has 7 GB, so it swaps; the earlier "twice as slow as Linux" reading came from one older run and was wrong by a factor of two to three.

**Prevention:** a commit that makes a CI gate strict or adds a CI lane is pushed alone and watched green before the next one builds on it. A step that exports variables through `GITHUB_ENV` comes before every step that reads them. Compare CI durations from at least two runs of the current workflow, and measure memory before blaming cores or the linker.

**Fix:** seeding and the strict toolchain probes, the macOS suites and the host-job lane run in `.github/workflows/nightly.yml`; `.github/workflows/ci.yml` runs Linux lib and integration jobs with `CARGO_PROFILE_DEV_DEBUG=0` and cancels superseded runs. The confinement gap for toolchains under `$HOME` is open (see [CI macOS Test Build Time](../concerns/worktree-build-cold-start.md) for the memory finding).

## A Commit Took Another Session's Staged Files (2026-11-21)

**What happened:** `git commit` of one test file in the main checkout committed 18 files: another session had staged its own changes, and the pre-commit hook re-adds every staged file.

**Why:** the index is shared by every session working in one checkout; staging only your own path does not exclude what is already staged.

**Prevention:** before committing in a shared checkout, run `git diff --cached --name-only`; when other paths are staged, commit from a temporary index (`GIT_INDEX_FILE=<tmp> git read-tree HEAD`, `git add <own paths>`, `git write-tree`, `git commit-tree`, `git update-ref`), then `git reset -q HEAD -- <own paths>` so the shared index matches the new HEAD for those paths.

**Fix:** the commit was undone with `git reset --soft HEAD~1` and rebuilt from a temporary index; the other session's staging stayed untouched.

## A CI Run Was Started on Gates Known to Fail (2026-11-21)

**What happened:** with two failure classes still open (confined toolchain probes under `$HOME`, hook policy tests under the host-job lane), `.github/workflows/nightly.yml` was dispatched anyway, committing about an hour of macOS runner time to failures already known.

**Why:** the goal of one full green run was treated as a reason to start the run, ahead of fixing what was known to fail.

**Prevention:** start a CI run only when every failure it can show is unknown. Reproduce and fix known failures locally first; the macOS host-job lane and the confined probes both run on a Mac (`cargo test --lib -- --ignored --exact process::sandbox_probe::host_job_lane::the_lib_tests_pass_under_host_job_confinement`).

**Fix:** the dispatch was cancelled; the known failures are fixed locally before the next nightly dispatch.

## A Tool's Behaviour Was Taken From Memory, Costing a CI Round (2026-11-21)

**What happened:** to keep confined Gradle from forking a daemon (which needs loopback TCP that Seatbelt denies), `GRADLE_OPTS` was set to `-Xmx1g -Dorg.gradle.jvmargs=-Xmx1g` on a recollection of Gradle's launcher. A 30-minute nightly round showed it still forked: in Gradle 8.10 setting `org.gradle.jvmargs` makes `canUseCurrentProcess` demand exact equality of immutable JVM args, which the client cannot meet.

**Why:** the fix and its explanation came from memory; no source, doc or run confirmed them before the push.

**Prevention:** verify a third-party tool's behaviour before relying on it: read its source at the exact version (`gh api repos/<owner>/<repo>/git/trees/<tag>?recursive=1`, then `contents/<path>?ref=<tag>` with the raw media type) or run it. State in the code comment which source was read.

**Fix:** `GRADLE_OPTS=-Xmx1g` only (`stage_cache/environment.rs::GRADLE_IN_PROCESS_OPTS`), derived from `BuildActionsFactory::canUseCurrentProcess` and `CurrentProcess::isLowMemoryProcess` at v8.10.2. That made the build run in-process, but the next CI failure was then misreported as "still forked": a "single-use Daemon" line from another part of the log was taken for the probe's, while the probe's own stack ran through `RunInProcess`. The real blocker was Gradle's UDP lock socket (`FileLockCommunicator.java:48`) and, for workers, loopback TCP; the loopback grant that followed was removed again and confined Gradle is unsupported on macOS ([Seatbelt loopback grant](native-macos-delivery.md#a-seatbelt-localhost-listener-was-re-added-as-if-it-held-binds-to-loopback)). Read the failing test's own output, not a grep across the whole job log.

## Forwarding the Host's GOPROXY and MAVEN_OPTS Into Sessions Leaked Credentials

**What happened:** the plan's design table forwarded the host's `GOPROXY`, `GOFLAGS` and `MAVEN_OPTS` to every consumer. Integration-verify review found two defects: the seed and override variables never reached any consumer (the daemon allowlist stripped them), and once forwarded, a `GOPROXY` with URL userinfo and a `MAVEN_OPTS` holding proxy passwords would ride into every session wrapper. The code's own comment claimed "a credential never rides along".

**Why:** the design copied the host's proxy settings as a unit without asking which of them can hold a secret.

**Prevention:** forward cache LOCATION variables freely and settings only after checking them for credentials. `HOST_ENV_NAMES` reads `GOPROXY` and `GOFLAGS` (a `GOPROXY` with userinfo in any entry is dropped whole) and never `MAVEN_OPTS`. Two frozen contracts asserted the old behaviour, so three test-integrity events stayed on purpose (the session contract's socket path and two host-`MAVEN_OPTS` assertions). Open remainder: [the daemon environment](../concerns/state-confinement-gaps.md#open-reviewer-suggestions-from-the-stage-cache-plan).

**Fix:** [Stage Build Cache](../architecture/stage-build-cache.md#host-seeds-come-from-looms-own-environment).

## Stage Cache Variables Reached Unsandboxed Hooks and Gate Jobs

**What happened:** the wrapper's `exec env -i` line gave claude every stage cache variable, among them `PERL5LIB` and `GEM_HOME`. Hooks inherit claude's environment and run outside the sandbox, so a module a session planted in the cache would have run there. The same variables let a planted `Test/More.pm` end a failing criterion of a host job with exit 0, and `turbo run test` replay the session's result.

**Why:** each variable was judged by the session command that needed it. Who else inherits it, and that the session can write the directory it names, was not asked.

**Prevention:** for every variable that names a session-writable directory, list the processes that receive it (claude, hooks, workers, host jobs) and ask whether any program loads code, reads configuration or reports a stored result from there.

**Fix:** the variables go only into the script that precedes the session's sandboxed commands, and `stage_cache/host_jobs.rs` restricts a host job's set; a test lists what stays shared. See [Stage Build Cache](../architecture/stage-build-cache.md#what-a-sessions-commands-get-beside-claudes-environment).

## One sccache Socket in the Shared Root Let a Host Job Reach the Session's Server

**What happened:** the first design put every consumer's socket in the stage cache root (`s.sock`, `w.sock`, `h.sock`) and relied on Seatbelt granting `h.sock` alone. Review found that bubblewrap cannot filter path-based Unix sockets and binds the whole root for Linux host jobs and workers, so a host job could connect to the session's server, which runs compilers outside the host job's confinement. macOS provisioning's blanket outbound allow reached it too.

**Why:** the Seatbelt rule was read as the boundary, and the Linux half was never compared with it.

**Prevention:** when a rule is expressed per platform, check what the other platform's mechanism can filter. Session and worker sockets now live in a consumer-private directory (`StageCache::with_socket_dir`) and `environment` omits `SCCACHE_SERVER_UDS` without one.

## Seeds Read From a Confined Command's Environment Were Silently Empty

**What happened:** host-job seeds resolved from the confined command's filtered environment, which lacks `GOPATH`, `GOMODCACHE`, `CCACHE_DIR` and `GRADLE_USER_HOME`, so every seed fell back to the HOME default and the environment branches never ran.

**Prevention:** read seeds from `stage_cache::host_env_from_process()` for every consumer. A test that sets a variable and asserts the seed uses it is the only thing that catches the fallback.

## Running an Editing Subagent Beside Reviewers Records No Review Round

**What happened:** an editing subagent (a functional test writer) ran in parallel with three `loom-code-reviewer` spawns; all three stops were skipped with `review_harvest_failed.worktree_changed`, so no round was recorded.

**Why:** the review hook requires the worktree fingerprint to be unchanged from spawn to stop.

**Prevention:** spawn reviewers only while no other agent writes the tree; run editing work in a separate wave. The same rule holds for the gate: each `loom check` call compares the worktree digest (`host_verify/wait.rs::state_matches`), so a rerun while a subagent edits relays a new request and the daemon cancels the previous host job (three runs were lost). Run the gate once every editing subagent has returned.

## Smaller Findings From the Stage Cache Plan

- **A signal's scaffold section can disagree with the freeze.** The contract signal for `stage-cache-sessions` said "No scaffold edits: every contract file is already collected", yet `stage_cache/mod.rs` lacked `mod session_contract_tests;`; the freeze pre-check named it. Trust the freeze pre-check over the signal and add the declaration (`#[cfg(test)] mod ...;`). The contract writer of the first stage likewise needed `pub mod stage_cache;` in `lib.rs` and a `mod.rs` holding only the contract test module.
- **A goal-backward `reachable` check cannot follow a path-qualified call.** `host::wrap(...)` leaves the name `wrap` ambiguous; a `use` import plus a bare call gives the graph its edge (`apply_stage_cache` reachable from `run_job_bound` needed this).
- **rustfmt expands long calls one argument per line.** With `fn_call_width` 60, `assert_eq!` and `var(...)` calls whose arguments exceed 60 characters grow by several lines each; count them before budgeting a test file under 400 lines (`stage_cache/tests.rs`).
- **An unquoted YAML `run:` value ending in `::` is a mapping error** (`.github/workflows/ci.yml`, `cargo test ... stage_cache::`). Quote it.
- **A long `TMPDIR` turns the sccache socket off.** Under `loom check` and inside a temp-dir `HOME`, `<root>/h.sock` or the scratch socket exceeds SUN_LEN, `SCCACHE_SERVER_UDS` is omitted and sccache falls back to TCP, which Seatbelt denies; the session-wrapper contract then fails. Tests that need the socket resolve the cache under `tempdir_in("/tmp")` and assert the length first.
- **Nested Seatbelt fails every confined test inside a sandboxed agent session.** `sandbox-exec: sandbox_apply: Operation not permitted` (exit 71) fails the confined contract tests, the wrapper-run tests (also bash process substitution under `/dev/fd`) and the `host_verify` runner tests there, and the completion host job of a stage can hit it too. Classify by that text, run the stage's non-confined tests for evidence, and dispute the criteria that fail only because of where they run ([Seatbelt denials](sandbox-tooling-and-network.md#seatbelt-denials-read-as-build-warnings-and-test-failures-that-are-environment-not-code-2026-10-15)). `boundary/linux.rs` cannot be compiled on macOS (no `x86_64-unknown-linux-gnu` std), so Linux-only edits need the operator's Linux probe or CI.

## CI monitoring waited on the whole run while jobs had already failed

**What happened:** a CI watch used `gh run watch` on the full run and idled until the slowest job finished, while four other jobs had already failed and the user saw them first.

**Why:** `gh run watch` returns only when every job ends; the Linux lib job runs far longer than the lint, macOS and web jobs.

**Prevention:** poll per-job state (`gh run view <id> --json jobs`) and act on the first failed job; fetch its log through `gh api repos/{owner}/{repo}/actions/jobs/<job-id>/logs`, since `gh run view --log-failed` refuses while the run is in progress.

**Fix:** switched to per-job polling and fetched failed job logs through the API.

## Nightly history load run never passed its reindex wait

**What happened:** the nightly `Measure live history` step (`web/scripts/live-load/history.mjs`) timed out after 900 s waiting for the startup reindex of 10,000 seeded 1 MB versions. 2026-12-07 was the first nightly that ran the job at all.
**Why:** the lane was added without running the default fixture size. The reindex spawned four git processes per version, re-read the previous blob, hashed every row and diffed whole 1 MB texts. A later profile showed that once spawns were gone, sha256 and the diff in unoptimized debug dependencies dominated, so "debug and release take the same time" had only meant spawns dominated.
**Prevention:** a seeded load run waits on progress (newest row moving) with a cap set from a measured rate, and reports how far it got. Re-profile each phase after every optimization step.
**Fix:** one `git cat-file --batch` per reindex (`git::runner::cat_file`), text carried forward per path, only the row that becomes `live_last_versions` hashed, line counts over the trimmed middle. 10,000 versions reindex in about 7.5 s on a debug build.

## A path-filtered log line read as the branch head

**What happened:** while fixing CI after a push, `git log --oneline origin/main -1 -- <path>` and `git log --oneline -3` ran in one command; the path-filtered line (an old commit) was read as the head of local main, and a fix worktree was based on it.
**Why:** two logs printed back to back with no separator, and only the first line was checked.
**Prevention:** read a branch head with `git rev-parse <branch>` or a separate `git log -1 <branch>`; check a base with `git merge-base --is-ancestor <pushed> <base>` before building on it.
**Fix:** the worktree was moved to the real head before anything was committed.

## Bundle stamped from a dirty tree

**What happened:** a `chore(web): rebuild the bundle` commit stamped `web/dist/.source-hash` from a working tree holding uncommitted and untracked `web/src` files, so CI's "committed bundle is current" check failed on the pushed commit although the built assets were identical.
**Why:** `web/scripts/source-hash.mjs` hashes `git ls-files --cached --others`, so untracked sources enter the stamp.
**Prevention:** build the bundle that gets committed from a clean checkout of the commit (a detached worktree) whenever other work is uncommitted.
**Fix:** restamped from a clean worktree.

## A run-level CI watch hid failed jobs

**What happened:** a status report said jobs were still running when they had already failed, because the watcher waited on the run as a whole and reported only at the end.
**Prevention:** report CI progress from per-job state (`gh run view <id> --json jobs`), never from a run-level watch.

## A path checkout overwrote another session's uncommitted files

**What happened:** after committing journey fixes in a detached worktree and moving main to it, `git checkout main -- web/scripts/hosted` ran in the shared checkout to sync it. Another session had uncommitted edits to eight of those files; the status line printed just before showed them, but the `&&` chain ran the checkout anyway and overwrote them. Later, a guarded fast-forward (`merge-base --is-ancestor && update-ref && ...`) was followed by `; git push origin main`: the guard failed because the other session had committed, and the push still ran, publishing that session's commits without the fix.
**Why:** a status check or guard inside a command chain does not stop steps joined with `;`, and the sync assumed paths and branch were as they had been minutes earlier.
**Prevention:** sync a shared checkout one file at a time, guarded by `git diff --quiet HEAD -- <file>`, never `checkout`/`restore` a directory another session edits, and push the verified commit by sha (`git push origin <sha>:refs/heads/main`) inside the same `if` as its guard.
**Fix:** the overwritten edits were rebuilt by replaying that session's recorded edit script and three-way merging (`git merge-file`); the fix was cherry-picked onto the new head and pushed by sha.

## The bundle stamp broke the bundle criterion copied between plans

**What happened:** Plans carry the integration-verify criterion `vite build --outDir "$d" ... && diff -r "$d" dist`. Since `bun run build` stamps `web/dist/.source-hash` (`web/scripts/source-hash.mjs`), a bare `vite build` output has no such file and the diff exits 1 on a correct bundle. A pressure test of the gate-pass-reuse plan found it; the unstarted plans that copied the line had the same fault.

**Why:** The stamp was added to the build script without searching `doc/plans/` for criteria that compare a second build with `web/dist`. No skill reference owns the line, so it spreads by copying an older plan.

**Prevention:** A change to what `bun run build` writes into `web/dist` is followed by `rg -n 'diff -r' doc/plans` over the unstarted plans. A plan that compares a rebuilt bundle with `web/dist` excludes the stamp: `diff -r -x .source-hash "$d" dist`.

**Fix:** the gate-pass-reuse plan's criterion uses `diff -r -x .source-hash`.

## A Journey Script Edit Left web/dist Stale

**What happened:** a fix to `web/scripts/hosted/journey-live-presence.mjs` was committed and pushed without `bun run build`, and CI failed `web_bundle_fresh` on Linux and macOS plus the Web dashboard freshness check.
**Why:** `web/scripts/source-hash.mjs` hashes every tracked or untracked file under `web/` except `dist/`, `output/`, `node_modules/`, test files and markdown, so build and journey scripts are inputs too, although the error text names only `web/src`.
**Prevention:** after any edit under `web/` outside those exclusions, run `cd web && bun run build` and commit `web/dist/.source-hash` with it.
**Fix:** rebuilt `web/dist` and committed the new stamp.

## A CI-Only Gate Failed on a Runner and an Index Nobody Provisioned

**What happened:** tests running real `pytest` contracts reached `main` while no workflow installed `pytest`, so `LOOM_TEST_REQUIRE_SANDBOX_FREE=1` failed them in CI while they passed on the developer machine. A markdown lint fix edited a knowledge file by hand and left `doc/loom/knowledge/INDEX.md` stale, failing the knowledge check in the Hook syntax job. The same gap recurred on 2026-12-24: eight knowledge bootstrap tests guarded by `skip_without_capsule` need `bwrap` and `socat`, and the Linux test job installed only `bubblewrap`.

**Why:** the developer machine already had the tool, and the local pre-push hook runs neither the tests nor `loom knowledge check`.

**Prevention:** a test that needs an external runner lands with the step installing it in every workflow that runs that test under `LOOM_TEST_REQUIRE_SANDBOX_FREE`. After any edit to a knowledge file, run `loom knowledge sync` and `loom knowledge check`.

**Fix:** `.github/workflows/ci.yml` and `.github/workflows/nightly.yml` install a pinned `pytest`; the test job of `.github/workflows/ci.yml` installs `socat`; the index was regenerated.

## A Plan Format Change Dropped a Choice the User Had, and macOS Saw the Program Only After the Push

**What happened:** the unit format that replaced worker tables had no effort field, so the per-worker effort that plans could state was lost and the daemon took a fixed value per lane. None of the program reached CI until all of it had merged; the macOS jobs then failed on tests that assumed Linux argument limits, path lengths, file-name bytes and sandbox error text.

**Why:** the new format was specified from what the scheduler needed, without listing what the old format let a user choose. Nothing was pushed between plans.

**Prevention:** a change that replaces a format or command lists every choice the old one offered and keeps each one or gets the user's agreement to drop it. Every model selection takes a configurable effort. Push between the plans of a program and dispatch `.github/workflows/nightly.yml` for macOS.

**Fix:** units take an optional `effort`, and the `[lanes]`, `[ask]` and reviewer effort keys set the defaults; the macOS tests were made portable.

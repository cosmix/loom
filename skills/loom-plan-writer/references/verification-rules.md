# Verification Rules — realizability, gates, produced artifacts

Read when: writing any `acceptance` or `wiring_tests` entry, prescribing a test, or asserting a fact about an artifact the stage will produce.

**Realizability — a prescribed check must be able to PROVE what it claims.** Grounding claims about code (`SKILL.md` Section 1) is half the job; the tests/acceptance the plan PRESCRIBES must themselves be grounded. A green check that verifies nothing is worse than none — it reads as "covered." Every `acceptance`/`wiring_tests` command, and every test a stage description prescribes, must clear four gates:

1. **Expressible** — the existing harness can already do this. "Stub the response," "intercept the request," "seed this store" are NOT free — confirm the suite already has that mechanism, or the plan must add it as explicit work.
2. **Executes the code under test** — the runtime that runs the check actually loads the code being asserted. A value baked only by the prod bundler is undefined under the unit runner; an inline script the module graph never imports is never executed; a symbol defined for one package is absent in another that also runs the file. If the code lives outside the harness's normal load path, the "test" is a grep — say so and add a real one. Corollaries (each a logged failure): a production build cannot verify a module nothing in the entry graph imports (tree-shaken out — the test runner that loads it is the real proof); a bundler neither type-checks nor compiles shader/TSL graphs (`build` proves bundling only); a round-trip test on the raw in-memory value proves nothing about the emitted artifact — decode the emitted bytes.
3. **Assertion strength matches the claim** — a substring/contains check cannot guard a "byte-unchanged / identical" contract (use exact-equality); a presence check cannot guard behavior. **A `wiring` grep proves the call site EXISTS, not that the logic is correct** — any change with real logic needs a check that RUNS it.
4. **Actually selected** — the command runs the NEW artifact. A test file a CI filter (`--grep @smoke`, a path glob, a tag) never selects is dead coverage; an asset/CSS defect only `build` catches means `build` belongs in `acceptance`. **For EACH artifact a stage produces, ensure at least one acceptance command would FAIL if that artifact were broken.**
5. **Grounded like a code claim** — a cited test precedent ("mirror how X is tested") must EXIST in the named file (grep it, never assume); the fixture must DISCRIMINATE — a plausible-WRONG implementation must fail it (a golden case where right and wrong agree proves nothing) — and must drive the specific BRANCH making the asserted call; and the test targets the layer where the behavior actually LIVES (find the implementing file before naming the test file).

**A unit's check is scoped to the unit.** Each `check` entry of a unit proves the files that unit owns and runs from the stage's `working_dir` through `loom test` (`loom test [--timeout-secs <n>] -- <command>`). A unit's check never holds the whole suite, a repository lint or a build: those belong to the stage's `acceptance`. Examples: `pytest tests/store/test_load.py`, `go test ./store/...`, `bun test store/load.test.ts`, `cargo test --lib store::load`.

**A criterion is worth the plausible wrong implementations it rejects.** Before a criterion or a prescribed test enters the plan, name the near-miss it fails on: the implementation an agent could write while believing it correct (follows the symlink, runs on the setting's default, handles the first run and breaks on the retry). A check that the correct implementation and that near-miss both pass is worth nothing, however specific it reads; a check that only an empty stub fails is worth little more. If you cannot name one, the check proves presence and says nothing about behaviour. In a `version: 2` plan the behavioural part lives in each standard stage's `contracts`: `rejects` states the wrong implementation, a companion contract writer writes the test beside the implementers, and loom freezes it (`v2-contracts.md`). Acceptance then carries the build, the lint and the stage's filtered tests.

**Per-stage gate coverage — the producing stage gets its own signal.** A standard stage's acceptance lists checks scoped to what the stage touches: its own tests, selected by file, name, target or package as the project's runner allows, and the project's lint, typecheck and build in a scoped form where the tool can scope (to the changed files or to the stage's package). Examples: Rust `cargo test --lib <module>::` and `cargo clippy -p <crate>`; TypeScript `bunx vitest run <path>`, `bunx eslint <files>` and `bunx tsc --noEmit -p <package tsconfig>`; Python `uv run pytest <file>` and `uv run ruff check <files>`; Go `go test ./<pkg>/...` and `go vet ./<pkg>/...`. In a plan with two or more standard stages, the unscoped gates (the full suite, and the repository's lint, typecheck and build over the whole repository) are listed in integration-verify only, and so is a tool that cannot scope. A scoped command covers every file the stage owns: a subset that leaves one of them out under-covers it. Deferring a check on a file the stage writes to a downstream dependent stage means the defect surfaces where it wasn't written (a logged #1 recurring failure). If a stage edits file X, its acceptance runs the command that exercises X — a spike that edits a shared test file runs every test in that file, not only its own subsystem's.

**A regenerated path is built by its declared command, never by every stage.** A bundle, a generated client or a lockfile that a command writes belongs under the plan's `regenerated` key (`v2-contracts.md`, the `regenerated` section) and in no unit's `owns:`. A stage that never reads the output neither rebuilds nor commits it. A stage whose acceptance reads the output (a test that imports `web/dist`, a check against `clients/python`) runs the declared command first, inside the criterion, and lists the output in its `files:` when it commits it. For example, run `(cd web && bun run build) && bun test web/src/app.test.ts`, `go generate ./... && go test ./clients/go/...`, or `uv lock --check && uv run pytest tests/api/`. The last verifying stage runs every declared command and checks that its output is current, as in the `regenerated` section.

**Every gate must be GREEN at BASELINE, in the environment that will run it.** A command the plan's
author has never watched pass does not belong in the plan, however much it covers. Acceptance is what `loom stage complete` runs, so a criterion that is red for
reasons the stage's diff cannot touch does not report a problem — it STRANDS a finished,
committed stage, and the agent cannot wave it through (`--no-verify` needs a one-time operator
proof derived from `.loom/work/admin.token`, which the session sandbox denies by design). Acceptance runs in the daemon's
host job (`loom check <stage-id>` runs the same job). Before any
command enters `acceptance`:

1. **Run it, at HEAD, before the plan exists.** Not "it is the repo's standard command" — RUN it.
   Record the observed baseline in the plan prose (`cargo test --all-targets`, `bunx vitest run`, or `uv run pytest` at HEAD: N passed,
   0 failed) so a stage agent inheriting a red gate can tell your evidence from your assumption.
2. **Run it where the STAGE will run it** — in the daemon's host job, under loom's confinement (no
   network; the tree and a private scratch writable), never the session's sandbox and not from
   your main checkout with your own permissions. `loom check <stage-id>` from a session runs it
   there (`SKILL.md` Section 8, `sandbox.md`). `loom plan verify --strict --dry-run` runs every acceptance, after_stage and wiring_tests command in one checkout of the committed HEAD (never the working tree: commit what a command reads) under the stage's confinement and timeout. It reports environment failures (a bubblewrap or namespace error, a socket or network denial, and exit 126 or 127 for a stage with no dependencies) and timeouts as errors. An empty test selection is a note. Before the criteria it runs the plan's `loom.provision` entries in that checkout, so provisioned tools exist. A criterion that already passes is a note, and a warning only when every acceptance criterion of a standard stage with no dependencies passes (the stage could not tell done from not done). A plain failure is a note, and so is exit 126 or 127 in a stage with dependencies, where an earlier stage may provide the program or script. `--strict --dry-run` therefore passes on a plan with sound criteria. A stage with dependencies is expected to fail at base; only its environment classes mean anything there. A command that times out runs once more in the same checkout, whose build cache the first run warmed. Only a second timeout is reported, so a cold build alone is not an error; a package that still exceeds its criterion's timeout with a warm cache needs a larger `timeout_secs` on that criterion.
3. **A red baseline is a fork in the plan, never a footnote.** Either the plan OWNS the repair (a
   first stage that fixes or guards the failing target, with that repair as its own acceptance),
   or the gate EXCLUDES the known-red target by an explicit narrow filter (`--skip <name>`,
   `-E 'not test(...)'`, a self-skip guard on the test itself) plus a one-line note naming the
   coverage given up and why. Inheriting someone else's red gate makes EVERY stage in the plan
   un-completable, and the failure surfaces at the worst possible moment: after the work is
   finished and committed.
4. **Environment-dependent tests are the usual culprit** — anything needing a daemon, a socket, a
   display, a container, or the network. A test that cannot pass in the environment the gate runs
   in belongs behind a self-skip guard, not inside a stage's acceptance list. The gate runs in the
   host job's bubblewrap (`--unshare-all`, network denied, private `/tmp`): a test can create and
   use a Unix socket under that private `/tmp` or in the tree, but no host daemon, host socket
   (`/run`, docker, D-Bus), display or container runtime is reachable. A stage session's own
   sandbox is stricter: it denies `AF_UNIX` unless the stage sets `allow_all_unix_sockets`, so an
   agent's own run of the tmux e2e suite there skips itself when its bind probe fails (its file
   header says so). Read such a header before writing `--all-targets` into a gate.
5. **Scratch directories and `HOME` — enforced by `loom plan verify`.** It rejects a bare
   `mktemp -d`, `HOME=` assigned from a variable or substitution, a `TMPDIR=<absolute path>`
   override, a literal `/tmp/` path or grant, a grant missing on the host that loom does not
   create at stage start (a file, a control surface, a path with an unset variable), and a
   `mkdir`, `touch` or redirect aimed outside the worktree (logged: a criterion with `HOME=""`
   "passed" by writing the operator's real `~/.loom/config.toml`). Write
   `H=$(mktemp -d "${TMPDIR:-/tmp}/<name>.XXXXXX") && [ -n "$H" ] && ...`. Repair at run time
   with `loom stage amend --field acceptance|wiring|wiring-tests|artifacts|reachable`.
6. **The full suite runs once: in integration-verify, or in the one standard stage of a one-stage plan.** A standard stage's acceptance proves the
   code that stage wrote: `cargo test --lib <module>::`, `cargo test --test <target>`,
   `bunx vitest run <path>`, `uv run pytest <file>`, `go test ./<pkg>/...`, or a name
   filter over its own tests, plus the scoped lint, typecheck and build lines (`cargo clippy -p <crate>`,
   `bunx eslint <files>`, `bunx tsc --noEmit -p <package tsconfig>`, `uv run ruff check <files>`,
   `go vet ./<pkg>/...`). Do not put `cargo test --all-targets`
   (or an unfiltered `cargo test`, `cargo nextest run`, `bunx vitest run`, `uv run pytest` or `go test ./...`) on every stage: each copy runs the whole
   suite in the agent's own checks, again in `loom stage complete`, and again for every
   adjudication of that criterion.
   Reserve the unfiltered run and the repository's unscoped lint, typecheck and build for the integration-verify stage (or, in a one-stage plan, for its one standard stage), and let sandbox-sensitive tests
   self-skip rather than carrying a `--skip` list. `loom plan verify` warns when a full-suite run
   appears outside integration-verify and outside the one standard stage of a one-stage plan. A stage description lists no shell gate beyond
   `loom check` plus the steps acceptance cannot carry, and lint and format are acceptance
   criteria, so the gate the daemon starts covers them and a fix round needs no extra command. In integration-verify, put a specific test's proof
   into `stdout_contains` on the full-suite criterion instead of a second filtered run.
   The dry run counts executed tests per runner and directory and warns at
   half of the integration-verify suite (200 tests or more), so it catches `cargo test --lib`,
   `bunx vitest run` with no path, `uv run pytest` with no file, or a list
   of top-level directories: narrow to the changed modules. Output with no test count is not checked. Two criteria of one standard stage run at the same time on one checkout (`SKILL.md` Section 6): a command that needs a database, a port or a device carries `exclusive: true`, and no criterion relies on the order of its neighbours.

**Criteria about an artifact the stage has yet to PRODUCE — the baseline rule cannot reach them.**
A criterion asserting a fact about a file the stage will generate MUST be red at HEAD, so "run it
and watch it pass" tells the author nothing and the command gets skipped. The expression is then
never executed even once, and every constant inside it is never measured. This is the costliest
plan defect there is: it strands a finished, committed, CORRECT stage at the very end, after all
the work is paid for. (Logged: one stage, implemented correctly and committed, went green on 86 of
its 88 criteria and stalled on two that no artifact could ever satisfy. The agent's route out —
`loom stage dispute-criteria`, `SKILL.md` Section 9 — is real and autonomous, and still costs far more than
one dry run at authoring time.) Four rules, each of them from that stage:

**1. Invariant or measured constant — only ONE of the two may carry a number.** An INVARIANT holds
for every correct implementation ("no month band references a city id absent from the cities map";
"every country carries 12 monthly entries"). A MEASURED CONSTANT asserts a value that comes from
the data ("DE has 1 zone"; "nodata count is 0"; "198 countries join"). Prefer the invariant every
time: it states what you actually mean and survives a source-data bump. A measured constant enters
the plan ONLY with provenance — you ran the measurement against the real source and recorded the
command and its output in the plan prose. Recalled, reasoned-about, and arithmetic-derived
constants are plan defects. (Logged: `.zonesByCode.DE | length == 1`, written because "Germany has
one timezone" is a plausible fact. The plan pinned tzdb 2026c, whose `zone1970.tab` gives DE two
rows — Europe/Berlin, and Europe/Zurich for the Büsingen exclave — and which uses Germany as its
own worked example of a multi-zone country. Under the stage's own parse rule the value was 2, and
the implementer was right to refuse to corrupt the artifact to make the criterion green.) When the
measurement cannot be made at authoring time, write the invariant, never a guessed constant.
**Absolutes — "zero", "always", "never", "every" — are measurements too.** Measure them, or write
the bounded criterion a correct implementation can satisfy. (Logged, same plan: the brief promised
"measured nodata count is ZERO for both sources"; one city sits on a water cell in one of the two
rasters, which the implementer had to discover and handle.)

**2. A criterion you have not RUN is not a criterion — dry-run it against TWO fixtures.**
Hand-build the smallest artifact carrying the shape the stage will produce; a few lines of JSON is
enough.

```text
1. run the EXACT criterion string against the good fixture   → observe exit 0
2. break the fixture in the specific way the criterion exists to catch
3. run the EXACT same string again                           → observe a non-zero exit
```

Passes both or fails both = not discriminating = dead weight (Realizability gate 5). Record the
fixture and both observed exits in the plan prose, the way the baseline rule records an observed
gate baseline. One run against a three-line fixture would have caught rule 3's first example.

**3. jq and shell hygiene inside `acceptance`** (the mechanics that made that criterion possible):

```text
# ❌ the pipe rebinds `.` to the id array, so `.cities` indexes an array and jq ERRORS (exit 5)
[.countries[].months[] | .lowCityId, .highCityId] | unique - ([.cities | keys[]]) | length
# ✅ bind the root FIRST, cross-reference through it, and let -e decide the exit code
jq -e '. as $d | (([$d.countries[].months[] | .lowCityId, .highCityId] | unique) - [$d.cities | keys[]] | length) == 0' out.json
# ❌ prints `false` and exits 0 — a criterion that can only ever pass
jq '.x == 1' out.json
```

- **`.` is rebound by every `|`.** An expression touching two parts of one document binds the root
  before the first pipe (`. as $d | ...`). Cross-referencing after a pipe is silent until executed.
- **One assertion per criterion.** Two simple criteria beat one clever pipeline: a compound
  expression that fails does not say which half broke.
- **Never negate a search over a command's output.** `! <command> | rg -q <failure text>` passes whenever the command dies with any other message, and `loom plan verify` warns on it. Run the command for its own exit status; when only some failures count, have the tool expose a mode for that and test the mode's exit status.
- **Every expression decides its own exit code** — `jq -e`, or a numeric comparison on the output.
- **Prefer a checked-in script, or a case in the repo's own suite, to a clever YAML one-liner.**
  Code in the repo gets review, tooling, and its own failure message; a one-liner in YAML gets none
  of those. Reach for jq in `acceptance` only for a one-line shape check you have dry-run.

**4. A number stated twice must agree with itself.** Before STOP, list every number the plan states
— counts, thresholds, versions, indices — and confirm each appears with ONE value throughout; for
each derived number, name the command that produced it. (Logged: the same plan gave 197 joined / 40
without a city in one section and 198 / 39 in another, and the implementing agent had to re-derive
both.)

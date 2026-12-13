# Priority Fixes Delivery

> Trust anchors, routed env, state writers, retired hooks, parser sweeps

## A Trust Proof Was Anchored on Something the Session Can Write

**What happened:** the operator-token proof for the in-process commit found its state root by walking up from the cwd, so a planted nested `.loom/work` forged it; the plan's design pinned that resolution.
**Why:** the session can create any file below its worktree.
**Prevention:** anchor a trust proof on something the session cannot write (here, the repository git resolves).
**Fix:** `commit/operator_proof.rs` reads the token through the main state root; a forged git dir or a `git` wrapper on `PATH` remain accepted residuals.

## Path Classification Looked Below the Trusted Boundary First

**What happened:** `host_route` checked stage-worktree and `.git` rules together, nearest ancestor first, so a `.git` or planted state below a stage worktree chose the route. A second slip left stage worktrees discovered on the premise that only the sandboxed session commits there, while the operator's in-process commit runs hooks on the host through the session-writable `.git` file.
**Why:** the precedent in `verify/review/observer.rs` (outermost stage wins) was not followed, and the caller list was taken per function, not per path into it.
**Prevention:** over session-writable trees, apply the trusted outer rule across all ancestors before looking at anything below it; before exempting a route as sandbox-only, list every entry that reaches it, operator modes included.
**Fix:** `outermost_stage` then `refuse_nested_git`; `with_user_git` pins the operator path.

## Rerouting a Shared Entry Ignored What Its Callers Put in the Environment

**What happened:** routing every runner call through `WorktreeGit::discovered` overrode a caller's `GIT_DIR`, so a planted identity in a confined run's base checkout ran its filter on the host.
**Why:** routing was added at an entry that accepts an environment without reading its callers' environments.
**Prevention:** a routed entry that takes env honours a caller's `GIT_DIR`; search for `GIT_DIR` across callers when rerouting a shared entry.
**Fix:** the runner skips routing when the env names `GIT_DIR`.

## A Neutralising Flag Was Outranked by Repository Config

**What happened:** the design relied on `-c protocol.allow=never` to stop `ext::` remotes; a repository `protocol.ext.allow=always` outranks it and ran the helper.
**Prevention:** test each neutralised key against a config that re-permits it.
**Fix:** `GIT_ALLOW_PROTOCOL=file` in `git/runner/defaults.rs`.

## A New Allow Path Was Placed Ahead of the Deny Rules

**What happened:** the skill-file exemption in `worktree-file-guard.sh` exited 0 before the capability-token rule, so a skills root symlinked into shared state exposed the tokens.
**Prevention:** put a new exemption after the shared-state rules, and test it against a root that resolves into `.loom/work`.

## A State Write Lived in a Process That Cannot Write

**What happened:** the dropped-stop review harvest was called only from sandboxed client processes, where writing the round store fails and was logged at debug, while the gate stopped listing the reviewer. The tests ran unsandboxed and passed.
**Why:** the design did not name which process runs the write.
**Prevention:** for any new writer of `.loom/work`, name the process that runs it and check that process may write there; state writes belong to the daemon or an unsandboxed hook helper.
**Fix:** `loom hook relay` sweeps before writing a check or completion entry, and the reviewer gate requires a recorded round.

## A Size Budget Measured a Different Encoding Than the Cap

**What happened:** the pass-cache name budget counted raw bytes while the 32 KiB record cap measures escaped JSON, so escaped names left a pass uncached.
**Prevention:** test a size limit with control-character input.

## A Shared Reader Started Requiring a Ledger Field

**What happened:** `started_workers` began dropping a `starts.jsonl` row with no `ts`, and two fixtures written without one stopped blocking; one surfaced only at integration-verify.
**Prevention:** when a shared reader starts requiring a field, search every fixture that writes that ledger.

## Retiring a Hook Script Missed Its Pins in Other Test Files

**What happened:** the pinned-test table of the hook removal missed a launch test that registered the retired script, which went red.
**Why:** the sweep listed rows by file and searched only some launch test files.
**Prevention:** when retiring a hook script, search its file name across all of `loom/src` and `loom/tests` and classify each hit as a registered script or a sample path.

## A Block Case Passed on the Unfixed Code

**What happened:** a credential-guard symlink fixture one level under the temporary root could not separate the lexical from the physical `..` reading, and a skill-trigger ledger case printed bad bytes as the ledger PATH, which another check already catches. Both cases passed without the defect.
**Prevention:** confirm each new block case fails before the fix; a ledger-read case puts the bad bytes in the file the reader opens, and a symlink-escape link sits deep under the temporary root.

## A Byte Trim Rewrote a Phrase an Earlier Stage Checks

**What happened:** shortening `skills/loom-orchestration/SKILL.md` under its size cap changed a sentence an earlier stage's criterion searches for; review caught it. A brief also asked for a lowercase assert that the capitalised production sentence could not match.
**Prevention:** before shortening doctrine text, search the plan and tests for each phrase being changed, and copy assert strings from the settled sentence.

## A Reachable Entry Needed Bare-Name Calls the Briefs Did Not Ask For

**What happened:** a codex chain called `churn::failed` module-qualified, and the stage's `reachable` checks failed because the source graph binds no edge through a qualified call into a `#[path]` module.
**Prevention:** every brief whose functions a `reachable` entry names requires a `use` import and a bare-name call.

## A Parser Relaxation Was Designed Without a Differential Sweep

**What happened:** relaxing one lexer refusal (`#` inside `[[ ]]` parentheses) opened command-hiding paths in three review rounds, and further rounds found comments in `<(..)`, backticks and single quotes inside `${..}` that bash runs.
**Why:** the design modelled bash from the lexer's own tokens and the pinned tests covered only listed forms; raw-text contexts that bash reads before parsing were never enumerated, and quoting was treated as fixing both extent and expansion.
**Prevention:** when a parser stops refusing a shape, require a generated differential sweep against real bash (markers on fd 3) in the first brief; list every context bash reads as raw text; probe extent and expansion separately, and probe the unquoted form before reusing the quoted rule. A heuristic over a multi-meaning punctuator (division or regex `/`) is tested with a second `/` on the same line, and a shell working-directory rule with a `cd` on each side of every separator.

## A Probe Log Went to the Scratch Root

**What happened:** a probe agent redirected a build log into the scratch root, where the relay tickets live, although probes write only under its `probe/` subdirectory.
**Prevention:** in a probe brief, point every log at `$LOOM_SCRATCH_DIR/probe/`.

## A Stripper and Its Detector Used Different Predicates

**What happened:** `grants_knowledge_write` matched any docs root while `apply_knowledge_access` stripped only the configured one, so an authored grant for another root made the emitters drop the read-only deny.
**Prevention:** a filter that removes grants and the check guarding it use the same predicate.
**Fix:** a read-only session strips every `names_knowledge_dir` grant.

## Per-Process Test State Was Trusted to `#[serial]`

**What happened:** the confined-spawn observer slot was process-wide, so `#[serial]` host-verify tests captured spawns of concurrent non-serial tests.
**Why:** `#[serial]` excludes only other serial tests.
**Prevention:** test state that alters spawns is thread-scoped or runs in a re-executed copy of the test binary.

## Subagents Shared One Log File Name

**What happened:** workers share `TMPDIR`, so a generic log name such as `t.log` was overwritten by a sibling mid-read.
**Prevention:** brief each worker with its own log file name.

## A Probe Command Tripped the Isolation Hook

**What happened:** a logic-probe fixture needed a `.worktrees` directory and a scratch repository, and the worktree-isolation hook blocked any Bash command text holding that path or a `git -C` to a repository that did not exist yet.
**Prevention:** put such a fixture in a script under `$LOOM_SCRATCH_DIR/probe`, create the repository before any `git -C` at it, and test operator-only commands with a unit test.

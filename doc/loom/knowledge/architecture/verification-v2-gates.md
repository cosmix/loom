# Verification V2 Gates

> Gates

## Verification v2 Gates: Order, Owners, and What Each Gate Reads

Every v2 gate reads `stage.plan_version == 2` (a `Stage` field, default 1, set through
`PlanIdentity` in `Stage::from_definition`); none re-reads the plan file for the version. A v1 stage runs
none of them.

**Completion order.** The static gates run first (see "Child Run"), then acceptance, then `verify/completion/mod.rs::run_checks`: goal-backward checks, then `verify/completion/complete_verification_v2.rs::run_v2` for v2 stages, then `after_stage`, unwired and duplicate checks, and the aggregated integration check. The command module `commands/stage/complete.rs` (`run_verification_checks`, `print_event`) prints operator guidance. The host child calls the same service; daemon gates defer integrity and review checks until the daemon applies the result. The preserved test file `commands/stage/complete_verification_v2_tests.rs` is loaded through its command wrapper and tests the shared v2 service.

**No gate has a verifier subagent.** Integration-verify: the orchestrator and reviewers may run the full suite through `loom check integration-verify [--criterion <n>]` (`orchestrator/signals/cache.rs::INTEGRATION_VERIFY_OVERRIDE`). A covered request joins the live host job, an uncovered check from the same session waits behind it in the pending slot, completed passes are reused from the cache, and callers wait for the result. Its acceptance criteria are the full gate, and `loom stage complete` can reuse valid cached passes. Beyond that check, the orchestrator runs only what completion does not: functional
checks, markdownlint, flake-check, Cargo.lock and ledger diffs, and clippy, fmt and maintainability checks first.
Standard stage: the orchestrator runs `loom check <stage-id>` once (`ORCHESTRATOR_GATE`,
`orchestrator/signals/cache/blocks.rs::ORCHESTRATOR_GATE`), a fix round runs `loom check <stage-id> --criterion <n>`, and the
loom-code-reviewer round judges the diff against each criterion's intent. Completion runs once per final tree. After a fix round it runs the criteria that failed or never ran, every criterion that is not a test-runner criterion (the pass cache serves an unchanged tree), the completion checks with the impact-selected tests, and the test-runner criteria the impact gate does not vouch for; it accepts the other test-runner passes of the check ([Kept Passes](#kept-passes-ledger-and-completion-phases)).

**Zero-test guard** (`testrun::registry::recognize`, called from `verify/criteria/runner.rs`). After a v2
criterion runs, an adapter that recognises the command and parses `executed == Some(0)` fails it with
`selected zero tests (<adapter>)`. Recognition runs on the command with variables expanded and `setup`
excluded, in the stage working dir; otherwise `cargo build` or `cd` in setup would be recognised before the
criterion's own runner. The flag lives in `CriterionContract` (part of the cache digest) and the certified
verdict records `tests_executed`, so a v1 pass of a zero-test run never certifies for a v2 stage.

**Wiring v2** (`verify/goal_backward/wiring_v2.rs`, `definition_sites.rs`). A `source` containing `*`, `?` or `[`
is a glob relative to `working_dir`; the check passes when any readable match holds the pattern, skips
unreadable files, and reports the first read error only when none could be read. Glob matches are
canonicalised and read relative to the canonical working dir. `literal: true` escapes the pattern, and
`validate()` skips the regex-compile check for it. Definition-site exclusion: a match counts as a definition,
not a consumer, only when it holds at least one occurrence of a name defined in that file on that name's
definition line and no occurrence of a defined name anywhere else (whole-identifier match through
`context::lexical::whole_term_ranges`, re-exported `pub(crate)`). Coverage `Full` and `Partial` count as
checked; `LexicalOnly`, `Oversized` and `ParseError` are unchecked and produce a stderr warning when a pass
rests only on them.

**Reachable** (`verify/goal_backward/reachable.rs`, `GapType::Unreachable`): resolves `symbol` and `from` by
exact name, preferring symbol-level nodes over `File` nodes (a `File` node takes its stem as its name, so
`from: main` would otherwise make everything in `main.rs` reachable), walks `impact_with`, passes when any
symbol node is reached from any `from` node. That is a false-pass risk for bare names such as `run`; use a
distinctive name. `has_any_goal_checks` counts `reachable` and `regression_test`, so a stage whose only goal
check is `reachable` runs it at completion. A field added to `declares_goal_checks` also needs a
subsection in `signals/format/sections/goal_backward_section.rs`, or the signal emits an empty
`## Goal-Backward Verification` header.
The worktree graph (`context/worktree_graph.rs`, `build_for_worktree`) is in-memory and read-only: newest base
layer that is an ancestor of HEAD, plus files changed by `git diff-index --name-only -z <base> --` and
`ls-files --others --exclude-standard` (plumbing: porcelain `git diff` can write the index and reports
renames as the new path only). With no base layer it extracts every supported tracked and untracked file
under `working_dir` and diffs against HEAD.

## Verification v2 Gates, Continued: Integrity, Change Fingerprint, Review Gate

**Test integrity** (`verify/integrity/`): events `TI-decl-<lang>`, `TI-assert-<lang>`, `TI-edit-<path>`,
`TI-ratchet-<path>`. `TI-edit` compares assertion STATEMENTS, not lines (below). Counts read unchanged base files from the
worktree and only changed ones through `git cat-file`. `ratchet_files` entries are exact checkout-root-relative
paths (no glob); `TI-ratchet` fires only when the ledger loosens (below). The gate reads
`reviews/<stage>/integrity.json` and accepts an event no worse than accepted; acceptance is an upsert by
event id because `gate::shortfall` reads the FIRST record per event. The evidence snapshot filed with the
dispute is what an accept records, not a re-scan.

**Statements, not lines** (`verify/integrity/statements.rs`, `edits.rs::statements_of`). An assertion is the statement that starts at an assertion-regex match (`testrun/languages.rs`) and ends at the first `;` or line break at bracket depth zero outside string literals, or at a closing bracket that would take the depth below zero; a trailing backslash continues it and comments are dropped. The scanner lexes with `verify/lexical` (per-language comment, quote and regex rules), so a match that starts inside a comment or a literal is no statement. For Kotlin and Scala, whose infix matchers such as `x shouldBe 1` match mid-line, the statement starts at the first non-blank character of the match's line, or at the end of an earlier statement on that line when that is later, so the subject stays in it. `edits::normalize` still normalizes each statement. A file's lost assertions are its base statements less its head statements, as multisets (`edits::unmatched`), so deleting one of two identical assertions is caught, while a reflow, a multi-line assert and a rewrap inside a hunk that also holds a real edit raise nothing; a changed or deleted statement still raises `TI-edit`. The count events `TI-decl` and `TI-assert` are unchanged. A statement extractor reads a span as one statement across later tests when a bracket stays open, so a test added in the MIDDLE of such a span changes that statement: add new tests in a new child test file declared at the top of the test module, or at a point no extracted statement spans.

**Moved tests cancel across files** (`verify/integrity/moves.rs`, `moves_collect.rs`). A lost statement cancels against an added statement in another changed or new test file only when both sit in a function node the source-graph extractor (`context::extract`) finds in both files with the same name and an identical identity (`moves.rs::identity`, cached per function node): the normalized text of its decoration prefix, the line-head text before the span on its first line (which carries wrappers such as `it.skip(`), and its body. The prefix is the contiguous lines directly above the span that are decorations: trimmed text starting `#[`, `#![`, `@`, or a bare `[Attr]` line; walking upward, a line that closes a bracket opened earlier pulls in every line up to the one that opens it, so a multi-line `#[cfg_attr(..)]` or a black-formatted `@pytest.mark.parametrize(..)` is wholly in it, and blank and comment lines between attributes and the function do not end it (stricter than the original brief, which ended the prefix there; kept for Rust attributes separated by comments). A test that gains `#[ignore]`, `@pytest.mark.skip`, `it.skip`, `[Ignore]` or a body-level skip therefore does not cancel, and an anonymous callback has no named node and never cancels. A destination file cancels only when the runner collects it at head, whether or not it existed at base (`Collector::collected`): in Rust when `verify/contracts/collection/rust::chain_problems` finds a plain `mod` chain reaching it, or a file that declares it with `#[path = "<rel>"]` (`collection/rust/path_mods.rs`, a tree-sitter parse, so a declaration in a comment, string, macro body or inline `mod` block does not count); elsewhere when the file name matches the runner's default collection (pytest's `test_` prefix or `_test` suffix, vitest and jest `.test.` or `.spec.` infixes, other languages the profile's test globs). Collection reads the head tree through a `FileSource` built from the scan's pinned repository, never the process's current directory. Languages without a grammar (Kotlin, Scala, Swift, Elixir, Dart), parse errors and oversized files get no cross-file cancellation. Cancellation is recomputed from the base on every scan and never stored.

**Ratchet direction** (`verify/integrity/ratchet_diff.rs::ratchet_loosens`). A ratchet file parses only when every non-comment, non-blank line ends in an unsigned integer: the rest of the line, whitespace collapsed, is the key and the integer a ceiling. A new key or a higher value loosens and raises `TI-ratchet`; a removed key or a lower value does not. One line without an integer last token makes the file unparsable, and an unparsable, new or deleted ratchet file raises on any change (so `check-baseline.txt` still raises on every change). A ledger whose numbers are floors (coverage) must not end its lines in a bare integer.

**The accept pin covers the partners** (`edits.rs::pinned_sha256`, `gate.rs`). An accepted edit or ratchet event stays pinned: to the file's sha256 for an event with no cross-file cancellation, and to one digest of the file's sha256 and every cancelling partner's path and sha256 otherwise, so a later edit of a partner reopens the event. A deleted partner enters the digest with the literal `deleted` as its own sha256. The recorded reason is in [planner-ui-repair](../mistakes/planner-ui-repair.md).

Impact-selected tests have their own section below.

**One observer for the change fingerprint** (`verify/review/observer.rs`, `verify/review/fingerprint.rs`,
`daemon/server/observer.rs`). Both the review gate (comparing a round's fingerprint with the current one) and
the test-integrity gate (comparing counts derived from it) need one value computed the same way at both ends.
A sandbox's view of the tree differs from the host's: a sandbox mounts `/dev/null` over root dotfiles the host
does not have (`git/tool_artifacts.rs`), masks git's global config, and runs with its own `HOME`, so two
processes computing the fingerprint for identical content disagree (see mistakes/sandbox-state-channels.md,
"The Same Value Computed in Two Filesystem Views Never Matches"). The loom daemon that owns
the worktree is the one observer: `fingerprint::compute` asks it over `Request::ObserveChanges` on
`.loom/work/orchestrator.sock`, naming only the stage id, and the daemon resolves the worktree, target branch
and fingerprint itself (`fingerprint::compute_local`, git pinned to the stage's registered git directory via
`WorktreeGit::pinned` so the worktree's own `.git` file cannot pick the configuration). `compute` computes
locally itself only when `worktree` names no stage worktree, or when nothing answers on the socket AND the
daemon's singleton lock proves no daemon runs (`DaemonServer::proven_stopped`, an unheld `flock`-able regular
file). Every other outcome is the typed `DaemonUnreachable` error, and the caller fails closed rather
than falling back to its own view. `loom stage review status`/`review integrity` may fall back to a locally
computed value labelled as such, for display only, never for a value recorded or compared.

A stage session cannot reach the daemon socket (its sandbox denies `AF_UNIX`, or, under `allow_all_unix_sockets`, masks the daemon socket, which `daemon/rpc.rs` classifies the same way), so a session's `loom stage complete` relays the completion and computes neither gate itself. The daemon runs both gates (`daemon/server/observer.rs::check_completion_gates`, wrapped by `host_verify/gates.rs::refusal`) twice: before it queues a completion job (`orchestrator/core/inbox_drain/complete.rs`, and the verdict sweep, see [adjudication-lifecycle](adjudication-lifecycle.md#retirement-and-fresh-session-boundary)), so a stage a gate refuses spends no job of minutes, and again when it applies the finished job, because the tree or the review can change while the job runs. Both give the same `completion gates: <error>` text; the early refusal reaches the session in full, while a post-job rejection checkpoint shows its first line. The gates run outside the session lock since both only read.

**Scoped rounds** (`verify/review/store_scope.rs`, `commands/hook/review_harvest_scope.rs`). A `scope` list of worktree-relative changed files in the `loom-review` block records a round for those files alone, provided none of them changed while the reviewer ran, so a finished unit can be reviewed while others are being written. Its findings open like any other; its `resolved` closes only findings whose `file` equals a scope entry byte for byte; it never satisfies the gate (`ReviewRound::counts_for_gate`), never blocks the one full check or a codex start, and `loom hook reviewer-model` does not count it as the first round.

**Review gate and harvest** (`verify/review/`, `commands/hook/review_harvest.rs`,
`commands/hook/review_transcript.rs`). The `loom-code-reviewer` ends its report with a fenced `loom-review`
JSON block, in the `message` of its last `SubagentHandback` tool call or, if it hands back nothing, its final
assistant text; if both parse and disagree, the hand-back wins and the disagreement is logged.
`loom-hooks/subagent-stop.sh` pipes `{stage_id, session_id, agent_id, transcript_path}` to the hidden
`loom hook review-harvest`, which for a v2 stage reads the block from the transcript tail, asks the daemon
for the current fingerprint (sha256 over base sha plus sorted `<path>\t<sha256|deleted>` lines for every path
changed versus the merge base; commits do not change it), and writes
`.loom/work/reviews/<stage>/round-<n>.json`. Each suggestion becomes a `Suggestion` memory entry, written
with `fs::memory::append_entry` against the explicit work dir. An unparseable block records the round as
`malformed`. The gate passes when the latest well-formed UNSCOPED round's fingerprint equals the daemon's current one
and every finding and carried finding is closed (listed `resolved` by a later round, or ruled `dismiss` or
`defer` in `rulings.json`; `uphold` does not close). A malformed round newer than a matching well-formed one
does not fail the gate; it is quoted only when the gate fails for another reason. `loom stage review status`
diffs against the latest well-formed round, not `rounds.last()`; a malformed round has a valid fingerprint and
zero findings and would tell the next reviewer nothing changed. Review order: one `loom check` beside the final
review, one fix worker for every finding and failed criterion (failed criteria re-checked with `--criterion <n>`),
one re-review on the follow-up model, complete. After the final round a code edit, formatting included, needs another
round unless `gate::covers_review` accepts the tree (or `gate::round_covers`, which adds the merge-base-move rule below; `loom stage review status` uses it too): `covers_review` accepts a round whose fingerprint differs only by whole-line comments, blank lines and prose markdown: same base,
and equal non-empty `behaviour` maps (`verify/review/prose.rs`, which keeps pragma comments and markdown under `skills/`,
`agents/`, `commands/`, `loom-hooks/`, tests and fixtures in the hash). An empty map never passes through this exemption.
Known limit: a comment-prefixed line inside a multi-line string literal counts as a comment.

**Frozen-file exemption** (`verify/review/frozen_cover.rs`, called from `gate::stale_review`). On the same base, a round still covers a tree whose only changed paths are frozen files whose current digest equals the stage's freeze record (`only_intact_frozen`; the record is read with `frozen_digests`, keyed under the stage's `working_dir`). The daemon's write of an accepted contract replacement produces that state, so the dispute no longer stales the review. An agent's own edit of a frozen file does not match the record and keeps the round stale; a deleted file, an empty change set, a missing or unreadable record and a `working_dir` that is absolute or contains `..` give no coverage. `loom stage review status` shows "the only change is an accepted replacement of a frozen file". After a merge-base move the `base_move` rule applies instead. Open gaps: [stage-exits-and-guards-followups](../concerns/stage-exits-and-guards-followups.md).

**A merge-base move** changes the fingerprint value, which hashes the base, so a merge of the target into a stage makes every round differ. `gate::stale_review` calls `verify/review/base_move.rs` when the exact match and the same-base prose rule both fail and the two bases are set and differ. The round must first hash: its per-path digests must hash to its fingerprint (`fingerprint::fingerprint_value`, the one place that hashes a value), else the round is stale. Then each path is judged from committed objects only. A path the stage still changes keeps the reviewed digest, and the target branch must not have changed it between the two bases (one `git diff --name-only` between them). A reviewed path that left the stage's diff counts only when the new base's blob hashes to the reviewed digest (`git ls-tree` entry matched on name, mode and size checked; a missing path is `deleted`; symlinks, submodules, directories and oversized blobs are never accepted). Any other path makes the round stale: a different digest, a path the review never saw, a reviewed change dropped for the target's version, or reviewed bytes kept over a target change. Git runs pinned to the stage's registered git directory (`stage_service::observer::stage_worktree_and_target`), bases must be full hex object ids, and any failure (a garbage-collected base) is stale with the cause named. The stale message reads `the base commit moved from X to Y; changed since: a, b; also changed on the target branch: c`. `covers_review` stays pure and reads no git. Unprotected prose (`prose::is_prose`, the definition the same-base exemption uses) is never judged on a base move: both per-path loops in `base_move::unproven` skip it, so a docs-only change on the target branch, or a prose edit beside the merge, leaves the round covering. Protected markdown and code follow the per-path rules above. Generated output proven by a passing criterion is not exempt: a rebuilt bundle makes the round stale. An exemption needs a plan field that declares the generated paths and their proving criterion, and criterion results bound to the exact tree passed into the gate.
`STATE_READ_DIRS` (`sandbox/settings.rs`) gains `contracts` and `reviews`; it is `#[rustfmt::skip]` on one
line to stay at the ledgered 445 lines, and two `sandbox::settings::tests` pin the exact allow list.

**Aggregated wiring in integration-verify** (`run_aggregated_check`) re-reads every completed stage's `wiring`
from the plan file and re-runs it on the merged tree, and re-verifies every v2 stage's `reachable`. It returns
early for any other stage type. Each gap prints as `<stage>: [wiring n] ...` (`verify/completion/aggregated.rs`), and
integration-verify disputes it with `loom stage dispute-criteria <iv> --field wiring --owner-stage <stage>
--criterion-index n`: the daemon admits it only from an integration-verify stage, for a `Completed`, merged owner, with each
index inside the owner's list, and an accepted verdict amends the owner's wiring and re-queues integration-verify.
`loom check` does not run this re-verification; only `loom stage complete` does. A stage that moves a call another
stage's wiring pins must dispute or amend that wiring, leave the call in place, or name it in a comment at its new site
([pinned literals](../mistakes/pinned-literals-ledgers-and-wiring.md)); pin wiring to the entry module or use `reachable`.

## Impact-Selected Tests: Selection, Base Comparison, Observed Record

**Impact-selected tests** (`verify/impact_tests.rs`, `verify/impact_tests/`): tests reaching the changed nodes
through `ImpactOptions::impact_from` (`context/resolve/impact.rs`), run per adapter through the criteria runner (300 s, certified cache). A test selects only
when every step of its path is a bound edge (`impact_tests/reach.rs`); one reached only through an ambiguous call's
candidate set is a namesake note, never run. The selection set is every node in a file the
stage changed since its merge base with the target branch (`git merge-base HEAD <target>`, via
`verify/impact_tests.rs::merge_base_changes` over `git/changes.rs::{merge_base, changes_since}`), not since the nearest published graph base; the graph itself
is still layered on that base, and a commit that lands on the target after the stage branched is not a stage change.
The reverse walk is multi-source: `walk_tests` gathers every node of the changed files as starts and walks once, and `reached_test_nodes` does two walks per selection (selected: `min_confidence` `UNIQUE_NAME_CONFIDENCE`, no candidates; namesakes: default options), each building the node map and reverse adjacency once. `impact_with` is the single-start case. Starts are never hits, and a hit's depth counts from its nearest start.
A runner's package comes from project detection, which skips `fixtures` directories, so test-data manifests are no
packages. The gate names no language: each adapter declares what it needs and how it selects
(`TestRunnerAdapter::required_environment`, `selection_names`). The JS adapters need `node_modules` when the
package declares dependencies (an unreadable or unparsable manifest counts, per
`skills::project::probe::declares_dependencies`), pytest and unittest need `.venv` beside a `uv.lock`; a package
missing it in its directory and every ancestor up to the root (`impact_tests/runs.rs::missing_environment`) is a
note, as is any runner run that exits 127,
and so is every error the runner returns (E2BIG on an exec of thousands of names, for one; no length bound is configured,
exec reports the OS limit): `run_group` names only its root cause. Notes cut the command at 200 bytes and list 10 names.
Exit 127 cannot tell a missing runner from a suite that itself exits 127. Yarn PnP packages declare dependencies and
have no `node_modules`, so they get the same note. It also selects the nodes of changed
test files, since a walk never returns a start node, but skips every test inside a contract FILE,
so non-contract tests placed in a contract file run nowhere before integration-verify. Cargo targets are
`Function` nodes named by a libtest path derived from `mod` declarations, `#[path]` included
(`impact_tests/libtest.rs`); which files are crate roots is the cargo adapters' Cargo layout rule
(`SelectionNames::LibtestPaths { is_crate_root }`, `testrun/adapters/cargo_test.rs::is_crate_root`). The Rust
extractor records a call inside a macro that evaluates its arguments (`assert*`, `matches`, `vec`, the formatting macros, `dbg`, `panic` and its kin: `context/extract/rust/macro_calls.rs::EVALUATING_MACROS`, reached through the `QueryHarness::call_symbol` hook of `context/extract/treesitter/`) as an edge, so a test whose only use of the changed code
sits inside `assert_eq!(...)` is selected. A call under `stringify!`, `concat!`, `cfg!`, an attribute or a project's own macro yields no edge, and neither do the failure-message arguments of an assertion, which a passing assertion never evaluates. No selection,
a timeout or no `select_command` is a note, not a failure.

**Cargo selections run per target.** For a runner that selects by libtest path, `TestTarget.file` is the crate root the libtest path starts at (`impact_tests/libtest.rs`), so tests in a `#[path]`-declared test module scope correctly. `impact_tests/scoped.rs::select_command` resolves each crate root with `contracts::collection::rust::target_scope` (manifest-aware, memoised per root) and asks the adapter's `TestRunnerAdapter::scoped_select_command` (`testrun/mod.rs`) for one command per target: `cargo test --lib -- --exact a::t && cargo test --test it -- --exact flow`. The default returns `None`, which means the runner cannot name a target, so the runner keeps one command over every test (`cargo-nextest` does). A test whose target is not certain stays in a plain `cargo test -- <names>` group. The groups form one `&&` chain inside one selection command, so a package selection stays one `IT-<runner>:<package>` failure (disputes, accepted records and the base re-run key on that id); a failing first group stops the chain, as cargo stops at the first failing test binary. The base re-run goes through the same `Site::run_selection` (`impact_tests/runs.rs`; its name is unique on purpose: a `reachable` check drops a call whose method name has more than `MAX_CANDIDATES` (8) definitions, functions and modules alike, so a `dyn`-trait call through a shared name breaks the path).

**What the run vouches for** (`ImpactOutcome::vouched`, `impact_tests/report.rs::Selection::vouched`). The field is an `Option<BTreeSet<String>>`: the checkout-relative changed files whose tests ran and passed, or `None` when the run is not conclusive. `None` and an empty set differ: an empty set says the run was conclusive and vouched for nothing, while `None` makes the kept-pass phase run every kept criterion ([kept-pass-reuse](kept-pass-reuse.md)). A run is `None` when the selection is incomplete (a degraded graph, a failed merge-base listing, a selected test whose package has no detected runner or whose libtest path cannot be derived, an inconclusive group), when no group ran, or when any group failed, accepted, pre-existing and waived failures included. A changed file is vouched for through a witness that ran. `impact_tests/reach/vouch.rs::vouchable` maps each changed file to the functions of other test files that reach it through bound edges (a file or module node of a test file is no witness, since an `Imports` edge starts at the importing file), and the file is vouched only when the adapter's `passed_tests` names one of its witnesses in the output of its group (`runs.rs::unambiguous_passes` drops a name two targets share or no target selected, and a group whose command has an unscoped part, `scoped::has_unscoped_part`, keeps no names). An adapter that answers `None`, a group served from the pass cache, an ignored test and a helper function (the graph cannot tell it from a test, and it matches nothing under `--exact`) leave the file out. A changed test file is vouched by its own functions, each witnessed by its own name. `vouch.rs::classify` never vouches for contract files, a file without symbol-level graph coverage, a language without a test profile, prose, manifests, lockfiles, configuration and fixtures (no graph role), or a deleted file; a source file holding inline tests or assertions, defining a macro, holding a case-generating attribute (`rstest`, `test_case`), invoking a macro outside `EVALUATING_MACROS` at item level (column 0) or being a crate's `build.rs` is `InlineOrUnknown`, and so is every file whose reverse walk reaches such a source file.

**Runner answers for kept passes** (`testrun/mod.rs`, `TestRunnerAdapter`). Three defaulted methods let an adapter take part: `passed_tests` (the test names a finished run reports as run and passed, in the form `select_command` takes; default `None`), `selection_equivalent(argv)` (whether the gate's own command stands in for the criterion: same build configuration, environment and test set; default `false`) and `selection_closed(argv, dir)` (whether every test the command runs belongs to code the gate's graph binds; default `false`). Only the cargo test adapter implements them: `selection_equivalent` allows only flags that select targets or tests, and `cargo_test/closed.rs::selection_closed` requires a readable manifest with a `[package]`, no path dependency (`[patch]`, `[replace]` and `[workspace.dependencies]` entries included) and either a `[workspace]` that lists no member but the package (absent, empty or `.` members) or no workspace manifest above it. Every other adapter keeps the defaults, so its criteria run at every completion. A kept pass binds the same execution identity the pass cache does (`execution_digests`).

**Judging an impact failure** (`impact_tests/{report,accepted,base,failure}.rs`). A failed selection is
`IT-<runner>:<package>` (`failure::failure_id`; no runner name holds `:`, so the first one splits the id whatever the
package path holds, and `check_failure_id` refuses any other shape, at the CLI and in the daemon). An accepted dispute
(`reviews/<stage>/impact.json`) notes it only while it fails exactly as accepted: the same `FailureKind` (variant and
count or exit code) over the same selection (`AcceptedImpact::standing`): the record matches on id, kind and `selection_digest`, a sha256 over the sorted distinct `(file, name)` targets (`failure.rs::selection_digest`), because a record lists only 64 display names; a record without a digest matches nothing, and `AcceptedFailure.tests` is display-only. A smaller count is judged again,
since the accepted record is the stage session's unauthenticated report. Otherwise it is re-run in a shared clone of
the merge base in a scratch directory (`base.rs::BaseCheckout`; it writes nothing into the repository's git directory,
a linked worktree's included). The base checkout holds tracked files only, so the plan's provision entries run first through the confined provision runner (`base/prepare.rs::provision_base`), filling a build cache of the comparison's own (`base_cache`: a `StageCache` under the comparison's scratch directory, removed with the checkout; the stage's worktree cache is never read, and the worktree's own selections run without a stage cache, `impact_tests.rs::criteria_config`). `BaseCriteria::probe_config` hands the base run that same cache. A failed provision is an environmental impediment: one note, `base not runnable: <reason>; <full suite>`, naming no selection (a deliberate exception, frozen by `base_contract_tests.rs`), while a base whose own run ends on a sandbox or network refusal (`Run::Inconclusive` environment) waives each failure with a note naming its id and kind. Whether output means the environment failed is decided in one place, `verify/environment.rs` (the markers; `criteria/output.rs` and `impact_tests/runs.rs::judge_parsed` read it): a failing run the adapter cannot parse whose output prints a denial is `Inconclusive`, not `Unparsed`. Residual: an unparsed failing run whose own test output prints `EPERM` or `operation not permitted` becomes a note instead of a failure (integration-verify is the backstop), and `judge_incomplete_capture` keeps a failing run with a denial as `Unparsed`, unlike `judge_parsed`. Only `fails` with a known count at both, the stage's no higher, is pre-existing and a
note (`FailureKind::covers`, used only for this comparison of two runs the gate made). The comparison is by count
only: an untracked fixture missing from the base checkout can inflate the base count. A selection that does not build,
or whose output or count the adapter could not read, stays a failure with the base result in its message even when
the base ended the same way: the base checkout holds tracked files only and often cannot build, which would hide a
compile error the stage made. Each remaining failure fails the gate with `ImpactTestsFailed`, naming
`loom stage dispute-criteria <stage> --field impact-tests --test <id>` for the first 32; the message names the ids past
that as not disputable after this run. Each failure's line (`ImpactFailure::line`) names the failed tests when the
runner's output names them (`TestRunnerAdapter::failed_tests`, read from the whole output before it is cut to its
tail; readers in `testrun/failed.rs` for libtest, nextest, go, pytest, vitest and jest), else the first 10 selected
tests followed by the last 15 non-blank lines of the recorded output, so a failure never needs the job's files opened.

**The observed record** (`verify/impact_tests/observed.rs`, `reviews/<stage>/impact-observed.json`) holds the failures the
stage's latest failing completion run reported, each bounded and stripped of control characters
(`ImpactFailure::bounded`: 32 failures, 64 test names, 4 KiB output tail keeping `\n` and `\t`, 1 KiB texts). A
dispute names ids only and the daemon copies its evidence from this record (see
[adjudication-lifecycle](adjudication-lifecycle.md#dispute-kinds-criterion-findings-contract-integrity-impact-tests)),
so the filing agent's request adds nothing to `impact.json` or the judge's evidence. The record is not authenticated.
The host job that runs a completion writes it after a failing run (`host_verify/child_complete.rs::record_failed_impact`),
and an operator's own completion writes it directly. Either run executes the stage's own code, so every field carries
that code's output. The adjudicator is the trust gate: its prompt labels every field as reported by the stage session
and tells it to re-run each disputed selection in the worktree, and the base in a separate checkout, before accepting
(`orchestrator/adjudication/prompt/impact.rs`). The prompt's replay command is derived again from the checkout's graph (`impact_tests/replay.rs::ReplayPlan`) and shown only when its `selection_digest` equals the one the failure reported; the prompt lists at most 64 selected tests without saying the list was cut. An accepted forgery excuses only the exact failure it claims. A failing
run replaces the record; a passing run leaves it, and the adjudicator's re-run judges any stale failure again.

## Host Verification Jobs

> Daemon-run host jobs for completion, checks and freezes: state, child, apply

A stage's completion, its gate check and its contract freeze run as host jobs. The session relays a request, the daemon queues a job, and a child process that the daemon starts on the host does the work under loom's own confinement. The session follows the job through the state directory. The daemon applies the finished job, and that application is the only step that changes stage state.

## Job Records and State

Records live under `<state root>/verification/<stage>/` (`host_verify/store.rs`): `current.json` holds the stage's current record and `pending.json` holds its waiting check. Each job has a directory with its record copy, `progress.jsonl`, the result, logs and a `groups` file of criterion process groups. Two files outlive the jobs: `kept.json` ([Kept Passes](#kept-passes-ledger-and-completion-phases)) and `history.jsonl` ([Gate Run History](#gate-run-history)).

- Kinds (`JobKind`): `check` runs the stage gate and changes no state; `complete` runs the completion and is applied as a completion; `freeze` runs the contracts for [Contract Phase](contract-phase.md).
- States (`JobState`): `queued` and `running` leave; `passed`, `failed`, `cancelled` and `interrupted` are terminal.
- Every record change is a compare-and-set under the stage lock (`submit.rs`, `runner.rs`): the record is reloaded and changed only while it is still this job in the expected state.

A covered check joins the live job whatever its session (`submit.rs::covers`); a job answers or absorbs a request only when its policy is at least as strict (`Use` < `Refresh` < `Bypass`; a waiting job that absorbs one takes the stricter), and a merge resolver's request is `Bypass` (`inbox_drain/check.rs::apply_check`), so it joins only a job that reads no pass cache; an uncovered check of the same session, head and tree waits in the pending slot (`submit.rs::waits_behind`); a check behind a live completion, freeze or verdict-completion job is refused; any other request supersedes the live job and cancels the waiting one. Waiting selections are unioned with each other, not with the running selection; a full selection covers all, and a no-cache request makes the waiting job no-cache. The job copy is written before the slot and wins if they differ. Slot changes hold the stage lock.

## Components

- `commands/stage/complete_relay.rs`: the session side of completion. It relays a `complete` request, follows the job, then follows the daemon's application. A legacy session is refused; an operator's shell completes locally.
- `orchestrator/core/inbox_drain/complete.rs`, `check.rs`, `freeze.rs`: the daemon queues a relayed request as a job and settles the ticket at once with the job id. A relayed `complete` first passes `host_verify/gates.rs::refusal`; a refusal settles the ticket as refused with the full `completion gates: <error>` reason (the ledger line holds up to `MAX_LEDGER_LINE_BYTES`, 4096) and queues nothing.
- `orchestrator/core/host_jobs.rs`: the runner's tick, the startup recovery and the apply retries. The runner is `host_jobs: Option<HostJobRunner>` on `Orchestrator` (`orchestrator/core/orchestrator.rs`); the `OrchestratorResult` type lives in `orchestrator/core/orchestrator_result.rs`.
- `host_verify/runner.rs`: starts each queued job as a `loom stage verify-host` child, polls it with `try_wait`, and ends it on cancellation, deadline or output cap. The tick blocks on a child only while retiring it, for at most the process cleanup grace.
- `commands/stage/verify_host.rs`, `host_verify/child.rs`, `child_complete.rs`, `freeze.rs`: the child run.
- `host_verify/apply.rs`, `apply_rejection.rs`, `freeze.rs`: the daemon's application of a finished job.
- `host_verify/wait.rs`, `wait_state.rs`, `wait_report.rs`: the session's follow. Check wait state is keyed by criterion selection and cache flag; selections are sorted and deduplicated by `commands/verify.rs::normalized_criteria`. A call with no matching request state relays a ticket and returns at once; a call that finds one waits inside its budget. Both exit 0 while nothing is decided, because Claude Code runs the relay and heartbeat hooks only after a Bash call that exits 0.
- `host_verify/submit.rs` queues, joins, waits or supersedes requests; `pending.rs` promotes and cancels waiting checks, and `store/slots.rs` persists current and pending slots and job copies. `signals.rs`, `digest.rs` and `store_fs.rs` handle process signalling, tree digest and no-symlink access under the state root.

## Child Run

- Paths come from the state root (`JobTree::resolve`). A stage's checkout is its worktree. A knowledge stage runs in the repository root with no worktree root, so a `working_dir` below the root does not grant the whole repository. The child reads the repository through `WorkDir::main_project_root` and `resolve_acceptance_dir`; it does not call `acceptance_runner::resolve_knowledge_execution_paths`.
- Caching follows the record, which carries a `CachePolicy` (`use`, `refresh`, `bypass`; `host_verify/child_policy.rs::check_cache_policy` forces `Bypass` for a merge resolver). The child sets the cache directory under the state root and passes `Refresh` or `Bypass` explicitly to the contract and impact-test runs; `Use` leaves those on the daemon environment's default. `--no-cache` means `Refresh`: every criterion runs and verified passes are stored. `LOOM_ACCEPTANCE_CACHE=0` is the operator's bypass, read and never written.
- A knowledge stage's child creates the completion attestation key first (`handoff::attestation_key`), because its confinement binds over the state root's secret files.
- The static gates run before acceptance (`child_complete.rs::run_static_phase`, `verify/completion/static_gates.rs::run_static`): knowledge, goal-backward wiring and reachable, unwired files, duplicate symbols and the frozen-file hashes. Every gap is recorded as an outcome (passes record nothing; frozen drift is labelled `frozen-files` and takes the contracts route in the block guard), then a gap ends the run with `acceptance not run: fix the static gaps first`. A `wiring` entry whose source file does not exist yet is deferred, and `artifacts` stay after acceptance, because a build can produce them. A knowledge stage runs none.
- Acceptance runs next (`child_complete.rs::run_completion_acceptance`); an eligible completion runs it in two phases and decides its kept test-runner criteria after the completion checks ([Kept Passes](#kept-passes-ledger-and-completion-phases)). The completion checks (`verify/completion/mod.rs::run_checks`) then each run on the final tree, even after an earlier failure, so one run names every failing check. Test integrity and the review gate are not run by a completion child; the daemon runs them before it queues the job and again at apply.
- `loom check <stage-id> --static` (`commands/verify_static.rs`) runs the same gates in the calling process, with no host job and no relay, so the check timing refusals do not apply; it adds test integrity and reports the review gate's state for information.
- A full check (no `--criterion`) of a stage the gates cover runs the test-integrity gate last, as the `test-integrity` outcome (`daemon::check_integrity_gate`, the integrity half of `check_completion_gates`), so an unaccepted event fails `loom check` while the stage can still revert or dispute it. The review gate stays with completion, since review rounds follow the checks.

## Cancellation and Restart

- Takedown, retirement, handoff, stall requeue, park and contract hand-off cancel through `take_down_agents` (`orchestrator/core/event_handler/stage_takedown.rs::cancel_host_job`). Cancel paths also cancel the waiting job; superseding a current check cancels its waiting job.
- A cancellation is a state write. The runner kills a child whose record is no longer `running` on its next tick.
- A cancelled job that no runner retired is found at restart by its child: the child still runs, and its command line names the job (`signals.rs::stop_children`). Elapsed time does not decide it.
- The runner promotes a waiting job when the current job ends, even when all execution slots are busy. Restart leaves the waiting job for promotion on a later tick.
- Stage reset snapshots live current and waiting job IDs together under the host-job lock before retiring agents, then cancels those identities in either slot. Promotion during reset is covered. A replacement from another session or tree submitted afterward survives; a check that waits behind a captured job afterward is cancelled with it, because `submit::cancel_if_id` cancels the waiting slot when the captured current matches. `merge --resolved` treats a live waiting job as busy.

## Escalation Hold

`orchestrator/monitor/hung_latch.rs::host_job_holds_session(work_dir, stage, session_id, now)` holds a session's escalation while the session's relayed job is unfinished and within its deadline, counted from its start or, while it waits for a slot, from its queueing. A record that cannot be read holds nothing. `host_job_holds_escalation(work_dir, stage, now)` keeps its three-argument signature, is test-only, and judges `stage.session`; the hung latch calls `host_job_holds_session` with the session it judges.

## Reading The Tree

- The tree digest (`host_verify/digest.rs`) runs through `WorktreeGit::read_isolated` (`git/worktree/pinned.rs`) on both sides. A session reads its checkout as discovered; the child and the daemon read it pinned to the stage's registered git directory, so the worktree's `.git` file cannot name a git directory that runs a command.
- `checkout_git` and `local_git` (`verify/review/observer.rs`) pin to the OUTERMOST stage worktree among a directory and its ancestors, not the nearest, because a stage can lay out a nested `.git` beside its own worktree. Deliberate limit: a repository nested inside a stage worktree is read through the enclosing stage's git. Revisit if a host process must read a loom project kept inside a stage worktree.

## Application

`host_verify/apply.rs::apply_finished` runs for each finished record, and on startup for each terminal record with no `applied` marker. The `applied` marker is written last, so a crash between the transition and the marker repeats the step, and the session's waiter reads the marker before it reads the stage.

- Passing `complete`: `check_outside_lock` checks ownership and runs the gates again through `gates::refusal` (`daemon::check_completion_gates`, `daemon/server/observer.rs`: test integrity and the review gate, against the change fingerprint), since the tree or the review can change while the job runs. The gates then run a second time at the transition itself: `apply::complete_stage` and `verdict_complete::complete_held` call `apply_binding::with_gates_held`, which runs `gates::refusal` under the stage's reviews lock, so no review writer (they take only that lock) can change the review state between the check and the transition. The order is sessions lock or dispute claim, then `reviews/<stage>`, then `stages/` (`update_stage`). The gates never run inside `update_stage`: `check_completion_gates`' `load_stage` takes a shared flock on `stages/`, and flock descriptors of one process conflict. The cost is that the sessions lock is held for the seconds the gates take, once per completion; every closure under the reviews lock touches only `reviews/` files and the memory journal, so there is no cycle. Then `bind_and_complete`, under the stage lock, requires that the stage is still `Executing` with the same session, that the run passed at the record's head, that the committed content and the check-definition hash still match the run, and then sets `completed_commit` to the run's head. A knowledge stage is also marked merged; any other stage waits for the merge flow. The session is retired and its acceptance receipt is written.
- A binding or gate refusal writes a rejection checkpoint (`apply_rejection.rs`).
- Failing `complete`: a failure checkpoint and attempt evidence come from the failed result.
- Cancelled or interrupted `complete`: nothing is written. A checkpoint would replace the latest attempt a block reads and spend the session's evidence.
- `check`: changes no stage state.
- `freeze`: `freeze::apply_freeze_result` freezes the contracts only while the binding holds; otherwise it records the refusal in `contracts/<stage>/refused.json` for the `dispute_refused_freezes` tick step to file as a freeze-refusal dispute (see [Refused Freezes Are Disputed](contract-phase.md#refused-freezes-are-disputed)). An interrupted or daemon-stopped run, or unreadable reports or binding, records a first problem starting `infrastructure:`.
- An application that fails with an I/O or state error is retried at each later tick, up to `MAX_APPLY_ATTEMPTS` (`orchestrator/core/host_jobs.rs`). The last failure writes the marker as `apply failed: <error>`, so it is never retried again.

A failed run is charged once: `RetryBounds` keeps a capped `applied_orders` list (32), so a job replayed after a restart, or applied newest-first behind a newer one, neither double-charges nor overwrites the newer fingerprint; a job at or below the recorded submission order charges nothing. A completion charge and a passing-run clear accept `Executing`, `WaitingForInput` and `NeedsAdjudication`; `charge_check` stays `Executing` only (`host_verify/churn.rs`, `models/stage/retry_bounds.rs`).

## Host Job Budget Binding

`verify/budget.rs` sums acceptance timeouts and fixed allowances for goal checks, frozen contracts, and impact selection with saturating arithmetic. Check and completion jobs take wiring, dead-code, and regression counts from the active plan definition; completion also takes `after_stage` timeouts from that definition. The persisted stage copy is insufficient for these deadlines. The runner brackets its budget read with the effective policy hash, passes it in `LOOM_VERIFY_BUDGET_POLICY`, and the child checks it after loading its stage and plan inputs before executing those commands. The host runner adds the named 1800-second completion margin and retires an expired child. The monitor uses the shared stage command sum for its separate session silence allowance.

## A Merge Resolver's Check

A live resolver of a stage in `MergeConflict` or `MergeBlocked` may relay `loom check`, so its criteria run on the host. The check is never landing evidence. `host_verify/child_policy.rs::check_cache_policy` gives it `CachePolicy::Bypass`, which neither reads nor stores the pass cache, and landing acceptance (`verify/completion/resolved.rs`) reads no pass cache either. Each landing therefore reruns the criteria and blocks the daemon tick for as long as they take.

Gates and a check must not share a worktree. `--resolved` (after its worktree refusal) and the resolver-exit landing call `orchestrator/core/host_jobs.rs::stop_running_check`, which cancels the job and settles it with `HostJobRunner::settle_held`, starting no other job; a child still held refuses the landing. The operator's `--resolved` refuses a live job while a daemon runs. With no daemon it cancels a queued job and continues, and cancels a running one and asks for a rerun, since `child_watchdog` stops the orphan asynchronously.

`loom knowledge sync` in a capsule can exit non-zero after writing `INDEX.md`: `--structural-only` skips only the semantic reconcile, and the catalog publish to the denied `.loom/cache` still runs and is not tolerated. `loom knowledge check`'s output is the proof there.

## Check Timing Refusals in Stage Sessions

`commands/verify_timing.rs` refuses a mistimed `loom check` from the lead session of a standard or integration-verify stage, before a request ticket is written, with exit 3 and the reason on stderr.

A standard stage runs one full `loom check <stage-id>`, beside the final review round. The other cases are refused:

- **A worker is out.** Any selection except `--at-base` is refused while `subagents/<stage>/starts.jsonl` holds a start for this session whose `agent_type` is not `loom-code-reviewer` and `lifecycle.jsonl` holds no terminal record for it, or while a native Codex worker is outstanding (`native_worker/gate.rs`). A reviewer being out refuses nothing.
- **A review round is recorded.** A full check (no `--criterion`, `--contracts`, `--at-base`) is refused once the stage holds a well-formed round with no `scope` (`verify_timing.rs::rounds_refusal`, `store::has_unscoped_round`); scoped and malformed rounds do not count, and an unreadable round store also refuses, fail closed (the text names the read error and `--force`). Fix rounds use `--criterion <n>` and `--static`; the full gate then belongs to the completion, which runs again the criteria that failed or never ran, every criterion that is not a test-runner criterion, the completion checks and the test-runner criteria the impact gate does not vouch for, and accepts the check's other test-runner passes ([Kept Passes](#kept-passes-ledger-and-completion-phases)); the command is `loom stage complete`.

An integration-verify stage runs its full gate once, after its review, on the tree the completion verifies. It keeps no passes and its pass cache answers only an unchanged tree, so a full check before the fix round is run again. Only its full check (no `--criterion`, `--contracts`, `--at-base`) is refused, in this order (`verify_timing.rs::refusal`):

- **A worker is out**, by the rule above.
- **A reviewer is out** (`reviewer_refusal`). Parallel reviewers each record their own round, so one clean round does not end the review.
- **No review round is recorded** (`iv_review_refusal`), where the completion's review gate covers the stage (`gate::covers`): no well-formed round without a `scope` exists.
- **A finding is open** (`store::open_findings`: own and carried, rulings applied). The message lists up to ten ids.

Its selected runs are never refused: its subagents run `--criterion <n>` themselves, and a calling subagent counts as out, so a full check from a subagent is always refused. The round's fingerprint is not compared; the completion's review gate owns freshness. An unreadable round store refuses nothing.

`--force` overrides every refusal. A call that finds its own pending request (the wait or join call) is never refused. Operator shells, knowledge stages and merge resolvers are outside the guard. After a result the check prints a `Next:` line naming the following step and, on failure, the exact `--criterion` re-check. A standard stage's passing full check's line says the passes are stored for this tree and that the completion runs again what a change since can affect; the exact rule is the completion phases, where every non-test-runner criterion goes back through the runner and the pass cache decides. An integration-verify stage's line names `--static`, the commit and `loom stage complete`.

Limits: a dropped stop event, an unparsable lifecycle row, or a start row of an earlier attempt under the same session id refuses a check that should run; rounds carried from an earlier attempt refuse the first full check of a standard stage's retry; an integration-verify finding under a filed dispute stays open until its verdict and refuses the full check. `--force` is the way out of each.

## Logic Probe: Step 0 of the Review Loop

The review gate of a v2 `standard` or `integration-verify` stage renders a "Logic probe" bullet
(`LOGIC_PROBE_BULLET`, `orchestrator/signals/v2_section_review.rs`) telling the orchestrator to spawn one
`loom-logic-prober`. It is doctrine only: `verify/review/` and the `loom-review` schema do not know the
prober, and no gate checks that it ran. Version 1 plans and knowledge stages get no bullet. The
procedure is `skills/loom-orchestration/references/logic-probe.md`:

- **Order:** once every worker that writes a logic-risk file has returned (workers on other files may
  still be out), before the first review round and the one `loom check`; never on a re-review. The report
  goes to the first reviewer that covers those files, scoped or not.
- **File list:** a standard stage gives `git diff --name-only "$(git merge-base HEAD <target>)"` plus
  `git ls-files -o --exclude-standard`; integration-verify gives the files its description names, else
  the standard stages' `files:` entries, and the brief says which source was used.
- **Snapshot and restore:** the stage's work is uncommitted, so the orchestrator hashes the files in the
  prober's scope (the files its brief lists, never empty) and archives those that differ from `HEAD`,
  verifies the archive and the recomputed dirty list, and after the probe restores each changed path from
  the archive, from `HEAD`, or by removal. Gitignored output and files outside the scope are outside the
  snapshot. An incomplete snapshot means no spawn.
- **Failure:** a prober that fails, stalls or returns no report never blocks the review and is not
  respawned; the first reviewer brief carries `## Probe Report` with `none: <reason>`. A prober still
  running after watch exit 2 or 6 is stopped before the restore.
- **Recovery:** memory notes `logic-probe: started` and `logic-probe: done` or `failed: <reason>` bracket
  the run; a resumed session never reruns it and passes a `none:` report on.
- **Paste rule:** the whole report goes into exactly one first-round `loom-code-reviewer` brief, so one
  probe becomes one finding; that brief does not name the prober's type, because `loom usage` resolves a
  prompt naming two types to `unknown`. The prober's own brief does name it.

One measured integration-verify run: 41 tool uses, about 84k subagent tokens, 7.7 minutes; it ran 64
targeted tests and byte comparisons, reported one confirmed and one unconfirmed result, and left the
tree unchanged. Open gaps: [logic-probe-followups](../concerns/logic-probe-followups.md).

## Gate Run History

The daemon appends one line per ended gate job to `verification/<stage>/history.jsonl` (`host_verify/history.rs::record_ended`): terminal `check`, `complete` and verdict-completion jobs that are neither contracts-only nor base runs. A completion that ended before acceptance (static gap, tree mismatch) is written too, with no criteria. A line holds job id, kind, state, times and per-criterion label, result, duration and origin: no command text, path or output. Job directories are pruned to three per stage, so this file is what the plan statistics read ([Finished-Plan Statistics](plan-lifecycle-and-fields.md#finished-plan-statistics-and-the-plan-overview)); `history::read` keeps one run per job id.

- **Writers.** Both places that observe a job end call it (`orchestrator/core/host_jobs.rs`): `tick_host_jobs` and `settle_host_jobs`, which reaps a check stopped before a merge landing (`settle_held` drops each job once settled, so it is seen once). The retried-apply path (`apply_pending`) records nothing.
- **Not recorded**, so statistics undercount: jobs interrupted by a daemon restart or cancelled at shutdown (`stop_host_jobs`), jobs cancelled while queued, `retry_runner`/`fail_queued` failures, jobs that ended with no daemon running, the operator's local completion, and runs past the spool's 1 MiB cap.

## Kept Passes: Ledger and Completion Phases

A `check` or `complete` job of a version 2 standard stage under cache policy `Use` records the passes of its acceptance criteria with the stage change set they ran on (`host_verify/kept.rs`, `child_kept.rs`; the ledger is `kept.json`). A check removes the pass of every criterion it selects before it runs, and stores new passes only when its tree did not move. A completion runs, in order, the criteria with no kept pass, the kept criteria that are not test-runner criteria, the completion checks (including the impact-selected tests), and last the kept test-runner criteria; it accepts one of those without a run only when its execution identity is unchanged and the impact gate vouches for every file changed since the pass. While any phase fails, the kept criteria not yet run are held, not run. Detail: [kept-pass-reuse](kept-pass-reuse.md).

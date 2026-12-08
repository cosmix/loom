# P: `loom knowledge context` without a prompt in every authoring scope

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/delegation-doctrine/common.md` first; D8 is
final. Permission rules are security-sensitive: make the checks below and record each result. Locate
anchors by symbol or quoted text, never by line number; stage `chat-guidance` merges first and shifts lines.

## Files you own

- `loom/src/plan_session/sandbox/permissions.rs`
- `loom/src/plan_session/sandbox/mod.rs` (inside the stage's `files:` glob; the contract session
  registers the frozen contract module there, and any module you add is registered there too)
- `loom/src/plan_session/sandbox/tests_scope.rs`
- `loom/src/plan_session/sandbox/tests_kinds.rs`
- `loom/src/plan_session/sandbox/tests_kinds_fixture.rs`
- `loom/src/plan_session/sandbox/tests_hosted.rs`
- `loom/tests/plan_redesign_contracts.rs` (the `KICKOFF_ASKS` constant only)
- `doc/product/feat-planner/section_12.md`

Read `loom/src/plan_session/sandbox/knowledge_context_contract_tests.rs` first. It is frozen, you never
edit it, and it must pass. For team scope, kickoff scope (confirmed and unconfirmed) and a hosted
session: `allow` has `Bash(loom knowledge context *)` and `ask` has no `Bash(loom knowledge *)`; and for
every subcommand name the clap `knowledge` command defines except `context`, `ask` has
`Bash(loom knowledge <name>*)`. A subcommand added later is asked automatically; the contract fails
only if the helper stops reading clap. The contract also asserts: no ask rule prefix-matches the
command `loom knowledge context --query q` (strip `Bash(`, `)` and a trailing `*` from each ask and
test `starts_with`); every knowledge subcommand has no alias and the root CLI has no global argument;
and `knowledge_asks` over a synthetic command with subcommands `context` and `future-sub` returns
exactly `["Bash(loom knowledge future-sub*)"]`.

## What chat-guidance will already have changed

- `permissions.rs`: `AUTHORING_READ_ONLY_BASH` is `[&str; 4]`, with `"Bash(loom plan refs*)"` after
  `"Bash(loom plan check*)"`. The tests: a `Bash(loom plan refs*)` assert beside each `Bash(loom plan
  check*)` assert in `tests_scope.rs`, and the entry after `Bash(loom plan check*)` in the whole-JSON
  snapshots (`expected_permissions` in `tests_kinds_fixture.rs`, `pressure_whole_json_snapshot`).
- `section_12.md`: `Bash(loom plan refs*)` in the allow text block and the settings example, and the
  sentence "Every authoring scope keeps `loom plan verify`, `loom plan check`, `loom plan refs` and `loom
  map` pre-allowed."

## Today (`permissions.rs`, 369 lines; the production cap is 400)

- `:45` `const KNOWLEDGE_BASH: &str = "Bash(loom knowledge *)";`. `:54-59` `KICKOFF_WRITER_ASKS: [&str;
  4] = [KNOWLEDGE_BASH, "Bash(loom plan summary seal*)", "...brief*)", "...release*)"]`, under the comment
  "Ask rules take precedence over allows, so summary status must stay outside this list." `:68`
  `AUTHORING_DOC_WRITER_BASH: [&str; 2] = [KNOWLEDGE_BASH, SUMMARY_BASH]`, used for Open authoring
  (`:133`) and as the pressure allow (`:191`).
- `authoring()` (`:111`) has one `match (build.hosted, &build.scope)`: `(false, Open)` allows
  `AUTHORING_DOC_WRITER_BASH`; `(false, Team { .. })` allows `SUMMARY_BASH` and does
  `ask.push(KNOWLEDGE_BASH)`; `(true, _) | (_, Kickoff(_))` allows `SUMMARY_STATUS_BASH` and does
  `ask.extend(KICKOFF_WRITER_ASKS)`. Its comment: "A hosted session's writers would write `doc/loom/`,
  which no grant covers and layer 1 denies it, so it gets the kickoff rules".
- So `Bash(loom knowledge *)` asks in team, kickoff (confirmed or not) and every hosted session; Open
  authoring and pressure allow it. `summary()` has no knowledge rule (default mode denies an unlisted
  command) and `findings_sort()` denies `Bash` outright.
- An ask outranks an allow (the `:54` comment; `section_12.md`: "an ask rule outranks an allow rule").
  An allow for `context` beside the broad ask would change nothing: the broad ask must go.

## The change

1. Names come from clap. The enum is `KnowledgeCommands` in `loom/src/cli/types_memory.rs` (variants
   `Update`, `ReplaceSection`, `DeleteSection`, `Annotate`, `Context`, `Eval`, `Telemetry`, `Sync`,
   `Bootstrap`, `Check`), reached as `Commands::Knowledge` in `loom/src/cli/types.rs`. The helper is
   `fn knowledge_asks(cmd: &clap::Command) -> Vec<String>` in `permissions.rs`, visible to the sandbox
   module's tests (`pub(super)`). It returns `Bash(loom knowledge <name>*)` for every subcommand of
   `cmd` except `context`, in the order `cmd.get_subcommands()` yields (names such as
   `replace-section`). Production passes the `knowledge` subcommand of `crate::cli::Cli::command()`
   (`clap::CommandFactory`, `.find_subcommand("knowledge")`). `loom/tests/layering_contracts.rs`
   restricts only `crate::commands`, and other modules import `crate::cli` already. Never call
   `.build()`: it adds a generated `help` subcommand, and the frozen test reads the unbuilt tree.
2. One ask `Bash(loom knowledge <name>*)` (no space before `*`, like `Bash(loom plan check*)`) per name
   other than `context`, from that one helper. Two named constants:
   `const KNOWLEDGE_CONTEXT_BASH: &str = "Bash(loom knowledge context *)";` for the allow, and the
   filter word `context` in one named constant. A wiring check needs the literal `loom knowledge
   context` in `permissions.rs`, which `KNOWLEDGE_CONTEXT_BASH` holds.
3. The allow joins in the arms that ask today: beside `SUMMARY_BASH` in the team arm, beside
   `SUMMARY_STATUS_BASH` in the kickoff and hosted arm. The helper's asks replace `KNOWLEDGE_BASH` there;
   `KICKOFF_WRITER_ASKS` keeps only the three `loom plan summary` writers. Order feeds the snapshots:
   `WebFetch`, the knowledge asks in clap order, the summary writers, then `file_tool_asks`.
4. Unchanged: Open authoring (broad `KNOWLEDGE_BASH` allow, no `context` rule added), pressure, summary,
   findings sort.
5. If `permissions.rs` would pass 400 lines, trim comments you own first. A new module is registered in
   `sandbox/mod.rs`, which you own.

The stage's logic prober checks `permissions.rs` against this INVARIANTS line: "in team, unconfirmed
kickoff, confirmed kickoff and hosted scopes allow holds Bash(loom knowledge context *) and ask holds
one rule per knowledge subcommand other than context; open and pressure scopes are unchanged; no
subcommand that asks today is allowed in any scope."

## Security checks you must make and record

State each result in your report with `path:line`.

- A top-level flag ahead of the subcommand. `Cli` has `-v/--version` only and the `Knowledge` variant
  takes no argument of its own; confirm with `rg -n 'global *= *true' loom/src/cli` and by running the
  built binary with `loom knowledge --help`. A rule is a prefix match on the command text. Claude Code's
  permission docs state what other spellings do: an ask or deny rule matches past a leading variable
  assignment, so `FOO=1 loom knowledge update x` still asks; an allow rule does not match past an
  assignment outside the safe set, so `FOO=1 loom knowledge context ...` goes to the classifier, which
  is harmless; the `timeout`, `time`, `nice`, `nohup` and `stdbuf` wrappers are stripped before
  matching; `env`, `sh -c` and an absolute path to `loom` are not, as with the broad ask before.
- Aliases. `rg -n 'alias' loom/src/cli/types_memory.rs` shows only the `--alias` flag of `annotate`;
  `get_all_aliases()` is empty for every knowledge subcommand, and the frozen contract pins that, so an
  alias cannot dodge an ask.
- A name starting with `context`. The allow has a space (`context *`), so `context-foo` is not allowed;
  the asks have none, so an ask for a future `context-foo` would match it. No other current name is a
  prefix of `context`, so no ask matches a `context ...` command (the frozen contract tests it).
  `Bash(loom knowledge context *)` also matches a bare `loom knowledge context`, which is harmless
  because `--query` is required.
- Other read-only subcommands. `check` ("never opens the context store"), `telemetry` and `eval` read
  without writing the knowledge tree. D8 leaves them asking, on purpose: name them and do not widen the allow.
- What `context` writes. Read `context` in `loom/src/commands/knowledge/context.rs`, `capture` in
  `loom/src/context/retrieve/capture.rs`, `resolve_catalog` in `loom/src/context/retrieve.rs`,
  `refresh_snapshot` in `loom/src/context/refresh.rs`, `emit_context_pulled` in
  `loom/src/commands/knowledge/telemetry.rs`. `context` is not write-free: it writes a derived cache
  under `.loom/cache/` (`context-v1`; a failed write is tolerated; section 12 "Commands") and one
  telemetry event, both best-effort and write-denied in planning sessions, and never the knowledge
  tree. Confirm nothing under `doc/loom/knowledge/` is written and that `--stage` only reads. Anything
  else: stop and report.
- Compound commands. Claude Code splits a command at `&&`, `||`, `;`, `|`, `|&`, `&` and newlines. An
  allow needs every part allowed; an ask or deny applies when any part matches, also inside a subshell or
  command substitution. So `loom knowledge context ... && loom knowledge update ...` still prompts.
- Accepted residual. A quoted subcommand word or a doubled space (`loom knowledge "update" x`) matches no
  per-subcommand ask and reaches the permission classifier instead of an ask. It
  applies to non-hosted team and kickoff sessions only: hosted sessions are write-denied on the docs tree
  by the OS. `loom knowledge help` also reaches the classifier and only prints help. State both in
  `section_12.md` beside the sentence on spellings that match no rule.

## Tests to update

- `tests_scope.rs`
  - `:87-93`: `open_allow.retain(... "Bash(loom knowledge *)" ... "Bash(loom plan summary *)")`,
    `kickoff_allow.retain(... "Bash(loom plan summary status*)")`, then `assert_eq!(kickoff_allow,
    open_allow)`. Kickoff now also holds the `context` allow: remove it in the kickoff `retain`.
  - `:112` (open) stays; add: open `ask` has no knowledge rule, `allow` lacks the `context` rule.
  - `:136`, `:164` (unconfirmed, confirmed kickoff) and `:182` (team): the
    `assert!(!allow.contains("Bash(loom knowledge *)"))` lines stay true; add `allow` has `Bash(loom
    knowledge context *)` and `ask` lacks `Bash(loom knowledge *)`.
  - Add a test that the clap `knowledge` command still defines `context`, so the allow cannot go stale.
- `tests_kinds_fixture.rs`: `expected_permissions` (`:137`, Open allow) keeps `Bash(loom knowledge *)`.
  `scope_cases` (`:170` team, `:180` kickoff) holds the whole expected `ask` list that `tests.rs`
  `authoring_ask_rules_match_each_scope` compares: replace `Bash(loom knowledge *)` with the per-subcommand
  rules in the order your assembly emits.
- `tests_kinds.rs`: `pressure_whole_json_snapshot` (`:190`) keeps its broad allow; only the earlier
  stage's `plan refs` entry changes. Leave `findings_sort_whole_json_snapshot` alone.
- `tests_hosted.rs`: `WRITERS` (`:18-23`) holds `Bash(loom knowledge *)` and is asserted in `ask` by
  `hosted_authoring_offers_no_doc_writer_command` (`:91-94`). Split it: the three summary writers, plus the
  derived knowledge asks; assert `allow` lacks `Bash(loom knowledge *)` and holds the `context` rule. `:141`
  (solo Open) stays.
- `loom/tests/plan_redesign_contracts.rs` (`KICKOFF_ASKS`, `:25-30`, asserted in `ask` by
  `kickoff_writers_ask_the_holder`) pins the old ask. It is a contract test of an earlier plan and
  the plan's INTEGRITY line names this one edit: `KICKOFF_ASKS` becomes a literal `[&str; 12]`: the
  nine knowledge asks in clap order (`update`, `replace-section`, `delete-section`, `annotate`, `eval`,
  `telemetry`, `sync`, `bootstrap`, `check`; confirm with `loom knowledge --help`), each as
  `Bash(loom knowledge <name>*)`, then the three summary writers already there. The loop that reads it is
  unchanged, and the file gains no clap import. Change nothing else in that file.

## Spec

`doc/product/feat-planner/section_12.md` today:

- `:222-224` (Kickoff): "`loom knowledge *`, `loom plan summary seal*`, `brief*` and `release*` ask the
  holder through explicit ask rules (see "Commands")." `:230-231` (Team): "`loom knowledge *` asks the
  holder through an explicit ask rule." Both must say that `loom knowledge context` runs without a prompt
  and every other `loom knowledge` subcommand asks. `:205-206` (Open) is unchanged.
- `:342-348`: "Every authoring scope keeps `loom plan verify`, `loom plan check`... pre-allowed... each gets
  an explicit ask rule. The rules sit in the `ask` list beside `WebFetch`..." and the table `:350-354`
  ("Team | `Bash(loom knowledge *)`", "Kickoff | `Bash(loom knowledge *)`, ..."). Add
  `Bash(loom knowledge context *)` to what team, kickoff and hosted sessions keep pre-allowed. In both
  table rows replace `Bash(loom knowledge *)` with one `Bash(loom knowledge <subcommand>*)` per knowledge
  subcommand other than `context`, generated from the CLI's subcommand list. Below the table say why (an
  ask outranks an allow), that a later subcommand is covered without an edit, and that a hosted session
  takes the Kickoff rules (no spec sentence says so today; the source is the comment above the `match`). Add the accepted
  residual of the security checks there too, as a sentence beside the spellings that match no rule
  (the absolute-path case: `section_12.md` has no sentence on it today, so state both: an absolute path
  to `loom`, `env` and `sh -c`, and a quoted subcommand word or a doubled space, reach the classifier).
- `:534`, the Open settings example: unchanged. Current truth only; never write the literal `(My call`
  in new text.

## Checks you may run

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox::
cargo clippy --manifest-path loom/Cargo.toml --lib --tests -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml -- --check loom/src/plan_session/sandbox/permissions.rs
web/node_modules/.bin/markdownlint-cli2 doc/product/feat-planner/section_12.md
```

Not the whole suite. Record mistakes and decisions with `loom memory`. Record this stale knowledge
(find the heading holding `KNOWLEDGE_BASH` with `rg -n 'KNOWLEDGE_BASH'
doc/loom/knowledge/architecture/planning-session-sandbox.md`; today it is `## Rules the builder keeps`):
`loom memory note "stale-knowledge: architecture/planning-session-sandbox.md#<heading holding
KNOWLEDGE_BASH> claims the team scope asks on KNOWLEDGE_BASH; permissions.rs asks per knowledge
subcommand and allows context. Correction: <text>"`.

## Report

Files changed; the asks and allows your assembly emits for team, unconfirmed kickoff, confirmed kickoff,
hosted open and hosted team; each security check's result with evidence; the line count of
`permissions.rs`; each command with its result and counts; the test outside your files that needs an
owner; anything unresolved.

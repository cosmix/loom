# W4: the `loom plan refs` CLI wiring, the permission and the pinned lists

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` first. You run
in the second wave, after W1 has written `loom/src/commands/plan/refs.rs` with
`pub fn execute(target: &str, json: bool) -> Result<()>`. Confirm that function exists before
you start; never create or edit W1's files.

## Files you own

- `loom/src/cli/types_ops.rs` (the `PlanCommands::Refs` variant)
- `loom/src/cli/dispatch.rs` (`fn dispatch_plan`; the file is not split)
- `loom/src/plan_session/sandbox/permissions.rs`
- `loom/src/plan_session/sandbox/tests_scope.rs`, `tests_kinds.rs`, `tests_kinds_fixture.rs`
- `loom/src/completions/dynamic/tests/tests_commands.rs`
- `README.md`
- `doc/product/feat-planner/section_02.md`
- `doc/product/feat-planner/section_12.md`

The permission change is one allow rule for a read-only command; that is why this brief sits on
the codex lane.

## CLI wiring

- `loom/src/cli/types_ops.rs`: `PlanCommands` holds `Hook`, `Verify`, `Check`, `Summary` and
  `Findings`. Add `Refs` directly after `Check` (before `Summary`):
  `PlanCommands::Refs { target: String, #[arg(long)] json: bool }`, with the doc comment
  `/// List the documents that depend on a planning document or one of its headings` and the
  target's doc comment `/// Repo-relative path, optionally with #<anchor>`. The file is at 381
  of 400 lines: keep the `Refs` variant with its doc comments to about 10 lines.
- `loom/src/cli/dispatch.rs`, `fn dispatch_plan`: add the arm directly after the
  `PlanCommands::Check` arm (before `PlanCommands::Findings`):
  `Some(PlanCommands::Refs { target, json }) => crate::commands::plan::refs::execute(&target, json),`.
  The `pub mod refs;` lines in `loom/src/planning/mod.rs` and `loom/src/commands/plan/mod.rs`
  belong to W1 (both modules already hold a `findings` entry); do not touch them.
- `loom/src/completions/dynamic/tests/tests_commands.rs` `test_complete_subcommands_plan` reads
  the plan subcommands from the clap tree and pins `["check", "findings", "summary", "verify"]`:
  insert `"refs".to_string()` between `"findings".to_string()` and `"summary".to_string()`. Change
  nothing else in that test. Editing that `assert_eq!` raises a test-integrity event that the
  main agent disputes; it is expected, report it.

## Permission

- `permissions.rs`: `AUTHORING_READ_ONLY_BASH` becomes `[&str; 4]` with
  `"Bash(loom plan refs*)"` after `"Bash(loom plan check*)"`. The authoring scopes and the
  pressure scope both extend their allow lists from this array. Leave the findings-writer rules
  (`Bash(loom plan findings set *)`, `Bash(loom plan findings add *)`) and `KNOWLEDGE_BASH` as
  they are.
- `tests_scope.rs`: beside each existing `assert!(allow.contains(&json!("Bash(loom plan
  check*)")));` (four of them, in `open_authoring_allows_doc_loom_writers`,
  `unconfirmed_kickoff_authoring_prompts_for_doc_loom_writers`,
  `confirmed_kickoff_authoring_prompts_for_doc_loom_writers` and
  `team_authoring_allows_summaries_and_prompts_for_knowledge_writes`) add the same assert for
  `"Bash(loom plan refs*)"`.
- `tests_kinds_fixture.rs` `expected_permissions` (the whole-JSON authoring snapshot) and
  `tests_kinds.rs` `pressure_whole_json_snapshot` list every allow rule in order: insert
  `"Bash(loom plan refs*)"` right after `"Bash(loom plan check*)"` in each. In
  `expected_permissions` the rules sit several to a line (`"Bash(loom plan verify *)",
  "Bash(loom plan check*)", "Bash(loom map *)",`, after the two findings rules); keep that layout.
  Change nothing else in either file.

## README and product spec

- `README.md`, "Plan Commands": add `loom plan refs <path>[#anchor] [--json]` to the code block
  beside `loom plan check [--json]`, and one sentence after the paragraph that starts
  "`loom plan check` prints the six-step checklist": `loom plan refs <path>[#anchor]` lists the
  documents that link to a planning document or heading, name it in `Covers:` or `Implements:`,
  or hold its stub. Match the surrounding format.
- `doc/product/feat-planner/section_02.md`, `## Command line`: in the `text` block of
  `loom plan` forms, add `loom plan refs <path>[#<anchor>] [--json]` after the
  `loom plan check [--json]` line. After the paragraph that starts "`loom plan check [--json]`
  prints the project checklist" add the paragraph: "`loom plan refs <path>[#<anchor>]` lists the
  documents that link to a planning document or heading, name it in `Covers:` or `Implements:`,
  or hold its stub. It reads only files and needs no running server. Section 09 owns it."
  Never write the literal `(My call` there (common.md D5a); the existing markers stay
  as they are.
- `doc/product/feat-planner/section_12.md` lists the authoring allow rules twice: the `text`
  block before "Every authoring scope keeps `loom plan verify`, `loom plan check` and
  `loom map` pre-allowed." and the `"allow": [...]` list of the settings example. Add
  `Bash(loom plan refs*)` after `Bash(loom plan check*)` in both, and make the sentence read
  "Every authoring scope keeps `loom plan verify`, `loom plan check`, `loom plan refs` and
  `loom map` pre-allowed." Never write the literal `(My call` (common.md D5a).

## Checks you may run

`cargo build --manifest-path loom/Cargo.toml` and
`cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`. Do not run tests;
the sandbox snapshot tests build temp trees, and the orchestrator runs them after you finish.

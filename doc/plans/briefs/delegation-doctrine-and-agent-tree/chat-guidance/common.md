# Planner chat guidance: shared context for every worker

Read this file in full, then your own brief. This is the `chat-guidance` stage of
`PLAN-delegation-doctrine-and-agent-tree`. Paths are relative to the repository root. Line
numbers in the briefs are indicative: locate every anchor by symbol or quoted text (`rg -n`,
`loom map --find-all <symbol>`), never by line alone.

## What the stage fixes

Four planner complaints from the user:

1. The agent ends the chat while the user's request is unfinished. Typical case: the user
   asks to "address all open items in this section"; the agent settles a few, files the rest
   under `## Open questions` on its own judgment, emits the `loom-done` fence and the chat
   closes.
2. The agent does not end a chat whose work is done; it asks "anything else?" instead.
3. After a change, the agent checks other product sections and plans only when it happens to
   look. Nothing tells it which documents depend on a heading, and nothing asks it to report
   what it checked.
4. Users usually open a section chat with "address all open items for this section"; the chat
   should offer that as a suggestion pill.

## Causes found in the tree

- `loom/src/planning/guidance/text/common_brief.md`, `## Ending the chat`: "End the chat when
  the work the user asked for is finished ... First write ... every point still open under
  `## Open questions`". Nothing ties "finished" to the set of items the user named, and nothing
  forbids an "anything else?" turn.
- `plan-plugin/skills/brainstorming/SKILL.md` (the paragraph starting "Get the user's
  approval"): "End when the discussion settles, with decisions recorded and remaining questions
  under `## Open questions`". This invites ending with items still open. Its opt-out sentence
  also ends with "... in the document each binds, and end."
- `doc/product/feat-planner/section_09.md`, `## The plugin`: the brainstorming skill "ends when
  the discussion settles, with no hand-off to `writing-plans`".
- The ripple duty lives only in `plan-plugin/skills/refine/SKILL.md` step 4 ("Carry the change
  into every document that states the same thing") and the section skill's re-read of the
  vision. `loom plan check` validates links only. The data to list dependents exists in
  `Project` (`docs[..].references`, `feature.metaplans[..].covers`, `implements`,
  `feature.vision_rows`, and the plan text for `Implements (stage:<id>):` lines) but no command
  prints it.
- The section chat starts as `AuthoringStart::Message` with an empty opening; the pills are
  `web/src/plan/chat/context-prompts.tsx` `PROMPTS`.

## Decisions (authoritative; the plan's YAML wins only on file lists and commands)

- D1. The fix for complaints 1 and 2 is guidance plus tests that pin it. The bridge's agent-end
  path (`loom/src/plan_session/bridge/done_fence.rs`, `transcript/done_fence.rs`) does not
  change.
- D2. New read-only command `loom plan refs <path>[#<anchor>] [--json]`. It lists every document
  that depends on the target: Markdown links and `doc/` path tokens that resolve to it, the
  `Covers:` lines, the bare `Implements:` line and the `Implements (stage:<id>):` lines that name
  it, and its stub (a section's vision row, a plan's metaplan entry). Planning sessions may run
  it without a prompt. `About:` lines of a findings ledger (`doc/plans/<feature>/findings.md`)
  are not listed; the trace already marks a finding whose evidence no longer matches as stale.
- D2a. Anchors match by span. A reference matches an anchored query when it names no anchor
  (it cites the whole document or section), names the same anchor, or names a heading whose
  span contains, or lies inside, the queried heading's span. A `##` heading's span holds its
  `###` subsections (`loom/src/planning/sections.rs`, `HeadingSection::span`). An anchor that
  resolves to no heading of the target matches only by equality.
- D2b. A renamed or removed heading is `loom plan check`'s case: a link naming a heading that
  no longer exists resolves to no target (`loom/src/planning/xref.rs`, `resolve`), so
  `loom plan refs` cannot list it.
- D3. The ripple pass: after a turn changes what a document decides, the agent runs
  `loom plan refs` for each changed heading, runs `loom plan check` after renaming or removing
  a heading, also searches the feature's documents for plain-text mentions, reads each hit,
  corrects or records conflicts, and puts one line in the reply, before any question and before
  the `loom-done` fence:
  `Checked <n> documents; changed: <paths or none>; conflicts recorded: <paths or none>.`
  `plan-plugin/skills/findings/SKILL.md` gets no separate dependents check; this rule covers it.
- D4. The open-items pill reads "Address all open items in this section" on a section page and
  "Address all open items in this plan" on a plan page. It shows first in the row, and only when
  the viewed document has open items: list items under its `## Open questions` or My call
  markers. A click fills the composer and sends nothing, like every other pill. A standalone
  plan (`doc/plans/PLAN-<slug>.md`) has no feature trace, so there the pill counts only its open
  questions.
- D5. "Open items" of a document means the list items under its `## Open questions` heading and
  every My call marker in it.
- D5a. No document this stage writes under `doc/` gains the literal text `(My call`. The trace
  counts the lowercased substring `(my call` anywhere in a document
  (`loom/src/planning/trace/build/docs.rs`, `my_calls`), backticks included, so a spec sentence
  that quotes the marker adds a phantom open item. Write "My call markers" without the
  parenthesis in product specs and the design record. Skills and the session brief are not
  planning documents and may quote it.

## The pinned interface of `loom plan refs` (W1 and W4 build it, W2a and W2b write against it)

```text
loom plan refs doc/product/<feature>/section_03.md#retention
loom plan refs doc/plans/<feature>/PLAN-<slug>.md --json
```

- The target is a repository-relative path, never relative to the working directory,
  optionally followed by `#<GitHub anchor>`. A leading `./` is stripped; an absolute path under
  the repository root is made relative after the same canonicalization the root gets
  (`crate::git::revision::toplevel`); an empty anchor after `#` means no anchor.
- Exit 0 when the target exists, also when nothing depends on it. Exit 2, with a
  `loom plan refs: ...` line on stderr and nothing on stdout, when the path is not a document
  under the project's docs root (`doc/` by default), the anchor is not a heading of it, or the
  working directory is not in a git repository. The error text prints the configured docs root
  name (`project.tree.docs_root.name()`; see `DocTree` in `loom/src/planning/discover.rs` and
  `loom/src/fs/docs_root.rs`), never a hard-coded `doc/`.
- Human output: `No documents depend on <target>.` or `<n> references to <target>:` followed
  by one line per reference: two spaces, then `<path>:<line>`, `<kind>` and `<text>` separated
  by two spaces, with a space and `(locked)` appended for a locked document. Every printed path
  and text, the `<target>` in both header lines, and the stderr line go through `inline_safe`
  (`loom/src/context/untrusted.rs`); it turns a backtick into `ˋ`, so a metaplan heading prints
  as `ˋPLAN-alpha.mdˋ`. Its 200-character cut is accepted for human output; JSON is not cut.
- JSON output: `{"target": "<path>", "anchor": "<anchor>" | null, "refs": [{"path", "line",
  "kind", "text", "anchor", "locked"}]}`; `kind` is one of `link`, `covers`, `implements`,
  `stub`; `line` is 1-based; `anchor` is the anchor the reference names, `null` for the whole
  document. A `covers` ref's `line` is its metaplan entry's heading line; an `implements` ref's
  `line` is the line of its `Implements:` line; a `link` ref's `line` is the line holding the
  link.
- A plan target's metaplan entry is listed once, as `stub`; the backticked plan filename on the
  same heading line is not listed again as `link`. A vision row that also links to its section
  is listed once, as `stub`, by the same rule.

### Contract fixture

The frozen refs contract's `section_01.md` has `### Window` under `## Retention`, and
`section_02.md` links `[d](section_01.md#window)`. A query for `#retention` must list `[d]`; a
query for `#window` must list the `#retention` link. The contract also pins the 1-based `line`
of the link, covers and implements refs, and exit 2 outside a git repository.

## Workers

| Worker | Lane | Wave | Brief | Files owned |
| ------ | ---- | ---- | ----- | ----------- |
| W1 | codex sol | 1 | `w1-refs-command.md` | `loom/src/planning/refs.rs`, `loom/src/planning/refs/tests.rs`, `loom/src/planning/mod.rs`, `loom/src/commands/plan/refs.rs`, `loom/src/commands/plan/mod.rs` |
| W2a | codex terra | 1 | `w2a-brief-and-chat-skills.md` | `loom/src/planning/guidance/text/common_brief.md`, `plan-plugin/skills/brainstorming/SKILL.md`, `plan-plugin/skills/refine/SKILL.md` |
| W2b | codex terra | 1 | `w2b-step-skills-and-spec.md` | `plan-plugin/skills/section/SKILL.md`, `plan-plugin/skills/vision/SKILL.md`, `plan-plugin/skills/plan/SKILL.md`, `plan-plugin/skills/metaplan/SKILL.md`, `doc/product/feat-planner/section_09.md` |
| W3 | codex terra | 1 | `w3-open-items-pill.md` | `web/src/plan/chat/context-prompts.tsx`, `web/src/plan/chat/context-prompts.test.tsx`, `web/src/plan/ui/DESIGN.md`, `doc/product/feat-planner/section_08.md` |
| W4 | codex terra | 2, after W1 | `w4-cli-and-permission.md` | `loom/src/cli/types_ops.rs`, `loom/src/cli/dispatch.rs`, `loom/src/plan_session/sandbox/permissions.rs`, `loom/src/plan_session/sandbox/tests_scope.rs`, `loom/src/plan_session/sandbox/tests_kinds.rs`, `loom/src/plan_session/sandbox/tests_kinds_fixture.rs`, `loom/src/completions/dynamic/tests/tests_commands.rs`, `README.md`, `doc/product/feat-planner/section_02.md`, `doc/product/feat-planner/section_12.md` |

Another stage of the same plan (`delegation-doctrine`) runs after this one. It adds a section
`## Finding out how the code works` to `common_brief.md` and changes the `Bash(loom knowledge *)`
ask rules in `permissions.rs`. Nothing here forbids that work; the bans below bind only this
stage's workers.

## Rules for every worker

- Code limits: files at most 400 lines, functions at most 50 lines, tests included. A test file
  near 400 lines gets a sibling file.
- No placeholders, no TODOs, no stubs.
- No git, no `.loom/` paths, no edits outside your owned files. Report a needed edit elsewhere.
- Markdown: every fenced block names its language. Plain sentences; no marketing words.
- Never edit any existing `*contract_tests.rs` or `*.contracts.test.tsx` file. The contract
  files of this stage are written and frozen before you start; make them pass.
- D5a binds every edit under `doc/`: never write the literal `(My call` there.
- The stage description carries an INVARIANTS line and a `loom-logic-prober` checks W1's files
  against it: "an anchored query lists a reference only when it names no anchor, the same
  anchor, or a heading whose span contains or lies inside the queried heading's span; every
  dependent is listed once per line; every exit 2 path prints nothing on stdout; a reference
  anchor that resolves to no heading matches only by equality."

# W2a: ending rules and the dependents check in the session brief, brainstorming and refine

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` first:
decisions D1, D3 and D5 are binding, and `loom plan refs` behaves as its pinned interface says
(W1 builds it in parallel; write against the interface, do not wait for it). W2b writes the
other four step skills and the product spec section 09 in parallel; you do not touch them.

## Files you own

- `loom/src/planning/guidance/text/common_brief.md`
- `plan-plugin/skills/brainstorming/SKILL.md`
- `plan-plugin/skills/refine/SKILL.md`

The contract file `loom/src/planning/guidance/ending_contract_tests.rs` already exists and is
frozen. Read it first; your text must satisfy it. It compares after collapsing every whitespace
run to one space, so line wrapping is free, but the words are not. A later stage of the plan
(`delegation-doctrine`) adds a section `## Finding out how the code works` to `common_brief.md`;
the rule below that you add no `##` heading binds only you.

## Constraints from existing tests

- `loom/src/planning/guidance/tests.rs` `common_brief_orders_all_seven_parts_before_the_starting_point`
  pins the order of the brief's `##` headings. Add no `##` heading to the brief; edit inside the
  existing sections.
- `tests.rs` `common_brief_keeps_background_turns_from_pressing_a_waiting_question` and
  `the_turn_end_duty_checks_conventions_and_leaves_summaries_to_the_app` pin phrases in
  `## Questions and background work` and `## The turn-end duty`, including their line breaks
  (`Do not ask\n  a waiting question again ...`, `the turn\nmade out of date`): leave those two
  sections unchanged.
- `tests.rs` `closing_message_matches_product_spec_with_continuation_indent` compares
  `## The closing message` with `section_09.md` (the block from `loom plan is ending this session`
  to `decision this conversation settled and for each point it left open.`): leave the section
  unchanged. `common_brief_quotes_product_writing_conventions_verbatim` and
  `common_brief_carries_all_write_limits_and_the_writing_plans_prohibition` pin
  `## What the writing sessions keep to` and `## What this session may write`: leave both
  unchanged.
- The brief is a template: `{{DOCS}}` stands for the docs root, and
  `no_rendered_text_keeps_a_docs_placeholder_and_each_names_the_root` renders it with another
  root. Write a docs path in the brief as `{{DOCS}}/product/<feature>/`, never as a literal
  `doc/...`.
- The brief names none of `loom-plan:summary`, `loom-plan:overview`, `summary status`.
- `brainstorming/SKILL.md` keeps its MIT license block byte for byte
  (`loom/tests/planning_guidance_contracts.rs`) and must not contain `docs/superpowers`,
  `writing-plans` or `git commit`. It also keeps the words `product level` and never contains
  `Cite current code`.
- `refine/SKILL.md` keeps `## Open questions`, `loom plan check` and `Do not rebuild summaries`,
  and names none of `loom-plan:summary`, `loom-plan:overview`, `summary status`.
- Wrap Markdown at 100 columns like the surrounding text. Every fenced block names a language.

## 1. `common_brief.md`, `## The documents are the truth`

Append this paragraph at the end of the section (after the link-lines paragraph that ends
"`Implements (stage:<id>): section_NN#<anchor>, ...` in the plan's prose."):

```markdown
When a turn changes what a document decides, check the documents that depend on it before you
reply. Run `loom plan refs <path>#<anchor>` for each heading whose meaning changed, or
`loom plan refs <path>` for a whole document: it lists every document that links to it, every
`Covers:` and `Implements:` line that names it, and its stub. After you rename or remove a
heading, run `loom plan check`. Plain-text mentions carry no link, so also search the feature's
documents under `{{DOCS}}/product/<feature>/` and `{{DOCS}}/plans/<feature>/` for the section
number and the decision's key terms. Read each hit.
Correct a statement the change makes untrue and a stub whose scope moved; when the correction is
itself a product or planning choice, record it under that document's `## Open questions` and
ask. A locked document stays as it is: record the conflict in the editable document it concerns.
Put one line in the reply, before any question and before the `loom-done` fence: `Checked <n>
documents; changed: <paths or none>; conflicts recorded: <paths or none>.`
```

Common.md D3 fixes the position of that line: before any question (a question ends the reply)
and before the `loom-done` fence (the fence is the reply's final block), so the sentence must not
say "end the reply with" the line. The pinned words are
`Checked <n> documents; changed: <paths or none>; conflicts recorded: <paths or none>.`; keep
them exactly, and keep `loom plan refs <path>#<anchor>` on one line (the plan's wiring check
greps for it).

## 2. `common_brief.md`, `## Ending the chat`

Replace the section's first paragraph ("End the chat when the work the user asked for is
finished: ... in the document it concerns.") with the text below. Keep the fence paragraph, the
`loom-done` fence and "Never use the fence while asking the user anything." as they are.

```markdown
End the chat when the user's request is done, and only then. Judge it by what the user asked
for, not by what one turn covered.

- A request that names a set of items, such as "address all open items in this section", is
  done when every item in the set is settled with the user or the user chose to leave it open.
  Work through the items one at a time and ask about each. Never move an item to
  `## Open questions`, or leave it there, on your own judgment and then end the chat.
- A question you asked that the user has not answered keeps the chat open.
- When the request is done (the documents are written, `loom plan check` is clean, no question
  waits on the user, and no background agent you started is running), end the chat in that same
  reply. Do not ask whether there is anything else, offer more work, or wait for thanks: the
  user starts a new chat for new work.

Before ending, write every decision the conversation settled into the documents and every point
the user chose to leave open under `## Open questions` in the document it concerns. The fence's
`questions` list holds only those points.
```

The rewritten section must no longer contain the phrase `every point still open under` (the
old text had it, on the line "every point still open under `## Open questions` in the document it
concerns"); the frozen contract asserts its absence.

## 3. `brainstorming/SKILL.md`

Both sentences below wrap across lines in the file, so locate each by its first words. In the
paragraph starting "Get the user's approval of the written understanding" (near the end of
the file), replace the sentence that starts "End when the discussion settles" and ends "each with
options and a recommendation." (it reads "End when the discussion settles, with decisions
recorded and remaining questions under `## Open questions`, each with options and a
recommendation.") with:

```markdown
The discussion is settled when every point the user raised or asked you to work through is
decided or the user chose to leave it open. Record the decisions, and put the points the user
left open under `## Open questions`, each with options and a recommendation. Whether the chat
then ends is the session brief's `Ending the chat` to decide.
```

Also find the opt-out sentence, the one starting "If they opt out," in the paragraph that begins
"If the user did not ask for a discussion" ("If they opt out, state significant choices plainly,
record the known intent and your proposals in the document each binds, and end.") and change "and end" so it returns to the
step skill instead of ending the chat; the brief's rule decides the end. Keep "Make no hand-off
to a plan-writing skill; return to the step skill that loaded you." in the final paragraph. The
closing-message paragraph at the end of the file stays as it is.

## 4. `refine/SKILL.md`

- Replace the first sentence of step 4 ("Carry the change into every document that states the
  same thing in the same turn.") with: "Carry the change into every document that states the same
  thing in the same turn. Find them with the session brief's dependents check: run
  `loom plan refs <path>#<anchor>` for each heading whose meaning changed, search the feature's
  documents for plain-text mentions, and read every hit." Keep the rest of step 4.
- Add a step 8 at the end of the numbered list (after step 7, the `(My call.)` marker step):

```markdown
8. When the user asks you to address the open items of a document, the items are the list items
   under its `## Open questions` and every `(My call` marker in it. Name them, with their count,
   in your first reply, then take them one at a time: give the options and your recommendation,
   ask, record the answer in the document, remove the item or the marker, and go on to the next.
   An item the user chooses to leave open stays, with the user's reason. The chat ends only as
   the session brief's `Ending the chat` says: not while an item is unanswered.
```

## Check you may run

`cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::` (no fixture
repositories; it reads embedded assets and temp directories). Report its result. W2b's files may
still be mid-edit when you run it; a failure that names only a W2b file is theirs, not yours.

# W2b: the dependents check in the step skills, and product spec section 09

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` first:
decisions D1, D3, D5 and D5a are binding, and `loom plan refs` behaves as its pinned interface
says (W1 builds it in parallel; write against the interface, do not wait for it). W2a writes the
session brief, the brainstorming skill and the refine skill in parallel; you do not touch them.
Your spec text describes what W2a writes: the brief's dependents check, the ending rule and the
refine skill's open-items procedure.

## Files you own

- `plan-plugin/skills/section/SKILL.md`
- `plan-plugin/skills/vision/SKILL.md`
- `plan-plugin/skills/plan/SKILL.md`
- `plan-plugin/skills/metaplan/SKILL.md`
- `doc/product/feat-planner/section_09.md`

The contract file `loom/src/planning/guidance/ending_contract_tests.rs` already exists and is
frozen. Read it first; its `every_step_skill_runs_the_dependents_check` needs `loom plan refs` in
each of the four skills. It compares after collapsing every whitespace run to one space.

## Constraints from existing tests

- `loom/src/planning/guidance/tests.rs` `step_skills_carry_their_target_and_document_conventions`
  and `every_step_skill_checks_conventions_and_leaves_summaries_to_the_app` keep these words in
  the four skills: `vision` has `doc/product/<feature>/index.md` and `Specification sections`;
  `section` has `doc/product/<feature>/section_<nn>.md` and `## Open questions`; `metaplan` has
  `doc/plans/<feature>/index.md` and `## Follow-ups`; `plan` has `Implements:` and
  `loom-plan-writer`; each has `loom plan check` and `Do not rebuild summaries` and names none
  of `loom-plan:summary`, `loom-plan:overview`, `summary status`. Edit only inside the section
  named below.
- `product_level_skills_leave_technical_choices_to_planning` keeps `## Deferred to planning`,
  `` `(My call.)` `` and `## Planning notes` in `metaplan` and `plan`, and `product level` in
  `section`.
- `closing_message_matches_product_spec_with_continuation_indent` compares the block in
  `section_09.md` from `loom plan is ending this session` to `decision this conversation settled
  and for each point it left open.` with the brief's closing message: leave that block unchanged.
- No other test reads `section_09.md` through `product_block`; touch only the places listed in
  section 2 below.
- Wrap Markdown at 100 columns like the surrounding text. Every fenced block names a language.
- D5a: the literal `(My call` is already in places of `section_09.md`; add none. Write "My call
  markers" without the parenthesis.

## 1. `section`, `vision`, `plan`, `metaplan` skills

At the end of each skill's `## Settled documents` section (the section that comes before
`## Close the session` or `## Finish the turn`; append after its last paragraph), add this
paragraph, the same text in all four:

```markdown
After a turn that changes what this document decides, run the session brief's dependents check:
`loom plan refs <path>#<anchor>` for each changed heading, a search of the feature's documents
for plain-text mentions, and the `Checked <n> documents; ...` line in the reply.
```

## 2. `doc/product/feat-planner/section_09.md`

Bring the product spec in line, current truth only, plain product wording:

- `## The plugin`, the paragraph about `skills/brainstorming/SKILL.md`: it says the skill "ends
  when the discussion settles, with no hand-off to `writing-plans`". Rewrite the clause so the
  skill ends no chat itself: the discussion is settled when every point the user raised is
  decided or left open by the user, the session brief decides when the chat ends, and the skill
  makes no hand-off to `writing-plans`. Keep the licence sentences after it unchanged.
- `## The common brief`, item 2: add one sentence saying the body also asks for the dependents
  check of D3 after a turn that changes what a document decides, with the
  `Checked <n> documents; ...` line in the reply (state its position as D3 does: before any
  question and before the `loom-done` fence; do not say "end the reply with" it). Item 6 (the
  closing message) stays; the brief's ending rule is described under "Recording as you go" below.
- The level-3 heading of `loom-plan:refine` ("refining any document"): add that it runs the dependents check with `loom plan refs`, and that a request to
  address a document's open items (D5) is worked one item at a time with the user.
- `### Stubs, link lines and settled documents`: add a bullet **Dependents.** naming
  `loom plan refs` and the four kinds it lists (links, `Covers:`, `Implements:`, the stub).
  Place it after **Implements.** and before **Findings.**
- `## Recording as you go, and the closing write`: replace the sentence "When an agent judges its
  work complete, it writes settled decisions and every open point under `## Open questions` in
  the documents, then ends its final assistant text with a fenced `loom-done` block ..." with
  the D1 rule: the agent ends the chat when the user's request is done; a request naming a set
  of items is done when every item is settled with the user or the user chose to leave it open;
  it never files an item under `## Open questions` on its own and then ends; a finished request
  ends in the same reply, with no "anything else?" turn; the fence's `questions` holds only the
  points the user left open. Keep the sentences about the fence (`{"decisions": [...],
  "questions": [...]}`, only the final block of the last assistant text counts), Stop,
  background agents and the queued message unchanged, and leave the closing-message block and the
  paragraph after it as they are.
- After the level-2 section "Checking conventions: `loom plan check`", add a level-2 heading
  "Finding dependents: `loom plan refs`" (before `## Models and effort`) describing the command as
  common.md pins it: the target (a repo-relative path, optionally `#<anchor>`), the four kinds
  (link, covers, implements, stub), the match by heading span, the locked marking, the exit codes
  (0 also when nothing depends on the target; 2 with nothing on stdout for a path that is not a
  document, an anchor that is not a heading, or a directory outside a git repository), that it
  is read-only, that it takes `--json`, and that planning sessions may run it without a prompt.

## Check you may run

`cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::` (no fixture
repositories; it reads embedded assets and temp directories). Report its result. W2a's files may
still be mid-edit when you run it; a failure that names only a W2a file is theirs, not yours.

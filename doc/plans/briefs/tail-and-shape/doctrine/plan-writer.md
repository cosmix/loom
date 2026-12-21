Read doc/plans/briefs/tail-and-shape/common.md first.

# doctrine / plan-writer

## Problem

The plan-writer skill teaches fewer stages and fewer subagents, a stage-merging test, a token-only worker-merging rule, luna on request only, a once-beside-the-review check, a wait on `loom stage verdict` after every dispute with no word on a refused filing, and a grouping warning that `loom plan verify` no longer prints. Decisions E1, E2, E3, E4, E5 and E6 of common.md replace each; E7 reaches this skill only through the plan-template and bookend references, which the signal-blocks worker writes. This worker rewrites the plan-writer skill and its references. Every replacement text is below; the worker reads each range again before editing, because the sibling plan agy-support changed the same files first (it added the agy lane, the file references/agy-implementers.md and agy words in several sentences). Anchor every edit by its sentinel phrase, never by a line number.

The text names behaviour the five code stages build and that exists in the merged tree: the daemon starts the stage's gate when the last worker returns, `loom check --rerun`, one `loom stage verdict <stage-id> --wait 540` after the filings that confirms each filing reached loom, reports a refused one with the command to rerun and prints the verdict, the deleted grouping warning, and `loom plan verify` printing the plan's depth, width, `loom run -p` value and the `(why: <reason>)` warning. The installed `loom` predates this plan and lacks `--rerun`, so never read help text from it. Read each spelling from the worktree's own build: `cargo run --quiet --manifest-path loom/Cargo.toml -- check --help`, and the same with `plan verify --help`, `stage dispute-criteria --help` and `stage dispute-contract --help`. A spelling that differs is corrected in the text and reported.

## Files you own

skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/grounding-protocols.md, skills/loom-plan-writer/references/verification-rules.md

plan-template.md, bookend-stages.md and v2-contracts.md belong to the worker signal-blocks (their pins sit beside its tests); never edit them.

Read only: doc/plans/briefs/tail-and-shape/common.md, doc/plans/briefs/tail-and-shape/doctrine/blocks.md. Never edit CLAUDE.md.template, skills/loom-orchestration/**, any test file or anything under loom/.

## Edit table

Find each sentinel with `rg -nF "<sentinel>" skills/loom-plan-writer`. The stage base's hits are listed per file. After the edit, run the same search again: a retired sentinel must have no hit in skills/loom-plan-writer (the exceptions are named in the rule). Replacement texts are in the next section by id.

| ID | Sentinel | Files holding it at the stage base | Rule |
| --- | --- | --- | --- |
| P1 | STAGES ARE EXPENSIVE | SKILL.md (Section 5), references/authoring-detail.md (Section 5) | SKILL.md: delete the two blockquote banners of Section 5 ("STAGES ARE EXPENSIVE" and "AS FEW SUBAGENTS AS POSSIBLE") and put R-SHAPE and R-WORKERS in their place as plain paragraphs, in that order. authoring-detail.md: delete its two banners ("STAGES ARE EXPENSIVE" and "BIAS TOWARD AS FEW SUBAGENTS AS POSSIBLE") and put R-POINTER in their place. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P2 | the table under the banners (header cell ">~6 worker tasks?") | SKILL.md | Replace the table with R-TABLE. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P3 | ### Stage Necessity Test | SKILL.md; mentioned in references/grounding-protocols.md and references/authoring-detail.md | SKILL.md: delete the whole subsection, from its heading through the paragraph that ends "compile-order dependency." (the one that starts "EVERY non-bookend stage MUST name"). The next heading, "### Subagent file exclusivity (CRITICAL)", stays. The two references are P8 and P9. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P4 | Sizing rubric — group by cost | SKILL.md (Section 4) | Replace the whole paragraph (it contains "Merge task B into worker A" and "1.25 times") with R-SIZING. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P5 | Tier every row downward. | SKILL.md (Section 4) | The sentence "Every row of a worker table starts at ..." lists the floor. The floor list becomes `haiku` (`loom-software-developer`), `codex terra`, `codex luna` or `agy helium`. Keep the sibling's "moves to `sonnet`, `codex sol` or `agy neon` only when ..." sentence. Append R-WHY to the end of the paragraph. The three pinned phrases "Tier every row downward.", "Bundle within a tier, split across tiers." and "A haiku brief settles four things." stay word for word. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P6 | Put ALL the companions in ONE | SKILL.md | The row list becomes "`haiku`, `codex terra`, `codex luna` or `agy helium` row". Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P7 | Implementation lanes. | SKILL.md; references/codex-implementers.md (several places) | Apply L and N of blocks.md. SKILL.md: replace "Use gpt-6-luna only when the user or the plan asks and gpt-6.3-astra likewise only on request." with "gpt-6-luna takes mechanical work only (scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes) and is a floor lane beside terra; use gpt-6.3-astra when the lower GPT tiers fail the piece, or when the user or the plan asks." Replace "Use tier `codex terra` or `codex sol`, with `codex astra` or `codex luna` only on request." with "Use tier `codex luna` for mechanical work, `codex terra` or `codex sol` otherwise, with `codex astra` when the lower tiers fail or on request." Keep the sibling's agy sentence after it. In the sentence "Codex writes first implementations only: a failing test, failed criterion or review finding in code codex wrote goes to a Claude fix worker, never back to codex." apply the N section form (paste the N section form of blocks.md byte for byte: a unit's own failed attempt goes one rung up on its own provider (luna, terra, sol, astra); a failure found in returned work goes to a Claude fix worker). In the agy sentence the clause "first implementations only, fixes to a Claude worker" takes the N short form. codex-implementers.md has five mentions; in each, gpt-6-luna leaves the on-request list and takes the mechanical pieces only, gpt-6.3-astra stays reachable only after a lower tier failed or on request: (a) the Codex-lane bullet: "gpt-6.1-terra (implementation, ...)" gains "gpt-6-luna for mechanical work only (scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes)," before it, and "or `gpt-6.3-astra` or `gpt-6-luna` only when the user or the plan explicitly asks for it" becomes "or `gpt-6.3-astra` when the lower tiers fail the piece or the user or the plan asks for it"; (b) the stage-description example ("1. In each codex stage's description"): the model list gains `gpt-6-luna` (mechanical pieces) and "or, only on explicit request, `gpt-6.3-astra` or `gpt-6-luna`" becomes "or `gpt-6.3-astra` after a lower tier failed or on explicit request"; (c) the paragraph "CODEX UNITS NAME ANCHORS": "`gpt-6.1-terra`, `gpt-6.2-sol` or, on request, `gpt-6.3-astra` or `gpt-6-luna` with a shell" becomes "`gpt-6-luna`, `gpt-6.1-terra`, `gpt-6.2-sol` or `gpt-6.3-astra` with a shell"; (d) the checklist line "Every codex unit names an absolute brief path": the same change as (b); (e) the fix bullet ("the work is a fix: a failing test, failed criterion or review finding in code codex wrote goes to a Claude fix worker"): add "found after its unit returned" and keep the Claude fix worker; a unit's own failed attempt goes one rung up on its own provider (luna, terra, sol, astra), pasted as the N section form of blocks.md. The phrases "gpt-6.3-astra" and "`medium` for a terra unit" stay (loom/tests/routing_guidance_contracts.rs pins them). Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P8 | Stage Necessity Test | references/grounding-protocols.md (Protocol "Owned", item 2) | The sentence "Use a foundation step within one stage for compile-order dependencies; a separate stage needs the Stage Necessity Test." becomes "Write the export or adaptation in the skeleton stage (`SKILL.md` Section 5), so the consumers in later stages start side by side." |
| P9 | compile-order | references/authoring-detail.md ("Classic mistakes" and "Merge vs. separate stages"), references/grounding-protocols.md | authoring-detail.md: replace the "Classic mistakes" list with R-MISTAKES. Replace the "**Merge vs. separate stages**" paragraph (Section 10) with R-MERGE. The paragraph "**Sequential stages when files overlap**" keeps its YAML example; its first sentence becomes R-SEQ. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P10 | Pre-STOP checklist bullets "Smallest complete scope chosen" and "Every row starts at haiku" | SKILL.md | Replace the first with R-CHECK1 and the second with R-CHECK2. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P11 | add ONE serial wiring stage | SKILL.md (Section 3) | Append to that sentence: "(the skeleton stage of Section 5 is that stage when the plan has one)". Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P12 | two sentinels: Group small tasks into ONE subagent, and Bundle short tasks | SKILL.md and authoring-detail.md (both inside P1 and P4); references/stage-sizing.md; references/codex-implementers.md | stage-sizing.md: replace the paragraph that starts "**Size Claude assignments by cost.**" with R-SIZING2. codex-implementers.md: in the "Work per spawn" table row, the clause "Bundle short tasks by the cost rule in ..." becomes "Put independent pieces in separate workers (`SKILL.md` Section 4)". Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P13 | then `loom check` for the gate; commit. | references/stage-sizing.md (GOOD example) | Replace "then `loom check` for the gate; commit." with "then read `loom check <stage-id>` (the daemon starts the gate itself); commit." Keep "Spawn ONE loom-software-developer (haiku) subagent" and keep `loom-software-engineer` out of that line (routing_guidance_contracts.rs pins it). Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P14 | Run `loom check` for the gate, then commit yourself. | references/codex-implementers.md | Replace with "The daemon starts the gate when the last worker returns; read `loom check <stage-id>`, then commit yourself." Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P15 | `loom check` is the gate | references/parallelization.md | The sentence sits inside a fenced block and is hard-wrapped ("The main agent's single" ends one line, "`loom check` is the gate — a coordinator's scoped check never substitutes" is the next, "for it." the third): find it with `rg -nF "is the gate" skills/loom-plan-writer/references/parallelization.md` and replace across the line breaks. Replace "The main agent's single `loom check` is the gate — a coordinator's scoped check never substitutes for it." with "The stage's full check is the gate; the daemon starts it when the last worker returns, and a coordinator's scoped check never substitutes for it." Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P16 | worked tables with a Tier column | references/authoring-detail.md (two tables), references/parallelization.md (one table) | Every Tier cell above the floor gains a reason: `sonnet` becomes `sonnet (why: <reason>)`, `lead (opus)` and `lead (sonnet)` become `lead (opus) (why: <reason>)` and `lead (sonnet) (why: <reason>)`. Reasons, in table order. authoring-detail.md table one: W1 "the token-refresh edge cases are open decisions the brief cannot settle", W2 "the log sink choice against the existing config is open". Table two: L1 "the export store layout is undecided and three files share it", W1 "the settings page state handling needs iteration on failing tests". parallelization.md: Coordinator A and B "the handler layout is shared and undecided", A4 and B4 "fixture-backed test convergence". Every `haiku` and `codex terra` cell stays exactly as it is; every table keeps a `haiku` row (routing_guidance_contracts.rs). Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |

| P19 | so the orchestrator's one `loom check` covers them | references/verification-rules.md | Replace "so the orchestrator's one `loom check` covers them and a fix round re-runs only `loom check <stage-id> --criterion <n>`" with "so the gate the daemon starts covers them and a fix round needs no extra command". |

| P22 | then waits with `loom stage verdict` | SKILL.md (Section 9, first paragraph; the v2-contracts.md copy is row V22 of the signal-blocks brief, written from the same texts DS, H1 and H2 of blocks.md) | Replace "files every dispute it has, then waits with `loom stage verdict <stage-id> --wait 540` (in the foreground, with a shell-call timeout longer than the wait; again while it prints `pending`) and continues with what it prints; a session that ends its turn instead is replaced" with DS. Then, in the same sentence of both files, apply H1 and H2: "lets the daemon complete the stage without a session when the committed tree" and "a failing rerun starts a fresh session with the verdict" no longer describe the merged tree, because the daemon keeps the session that waited. The sentence "lets the daemon complete the stage without a session" was pinned by tests_doctrine_v2.rs; the worker signal-blocks moves that pin to "while the session that waited keeps waiting", so the new text must carry that phrase word for word. After the edit `rg -nF -e "without a session" -e "starts a fresh session with the verdict" skills/loom-plan-writer` prints nothing. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P23 | names every contract with the same cause | SKILL.md (Section 9); references/v2-contracts.md | Replace the clause with "`dispute-contract` takes each changed frozen file as a `--replacement` and names that file's contracts itself". The text teaches `dispute-contract` without `--contract` when a replacement is filed: the CLI accepts that (decision A1 and the dispute-fast-path stage). `--contract <id>` stays in the text only for a contract disputed without a replacement. v2-contracts.md carries no sentence that tells a filing to list contract ids at the stage base, so it needs no edit for this row. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P24 | loom run -p | none at the stage base | Section 5 and the Pre-STOP list name the command through R-SHAPE and R-CHECK1 only. |
| P25 | four or more | SKILL.md (Section 4, paragraph "Bundle within a tier, split across tiers."; Section 5, paragraph "A `Files owned` cell holds paths only.") | Decision D3 deleted the warning. Section 4: delete the sentence "One row for the companions also keeps the table clear of the warning for four or more single-path rows." Section 5: "It also warns when two workers claim one path, and when four or more rows each own exactly one path (group them)." becomes "It also warns when two workers claim one path. It reads the Tier column too: a row above the floor lanes whose Tier cell has no `(why: <reason>)` warns, and the output ends its worker summary with the count of rows on the floor lanes and of rows above them." The Section 4 sentence is hard-wrapped over two lines ("One row for the companions also keeps the table clear of" ends one line and "the warning for four or more single-path rows." starts the next): find it with the short sentinel `four or more` and delete across the line break. After the edit `rg -nF "four or more" skills/loom-plan-writer` prints nothing. Sibling: the agy plan's stage agy-lane-guidance edits this file before this plan runs; find the sentinel again and keep the sibling's text. |
| P26 | A lead counts as one subagent toward the | references/authoring-detail.md (the Lead engineer rows section) | The sentence is wrapped: "A lead counts as one subagent toward the" ends one line and "`>~6 worker tasks?` column;" starts the next. R-TABLE renames that column, so replace the span with "A lead counts as one worker toward the more-than-about-6-workers count;". |
| P27 | Terra, then sol | references/codex-implementers.md (Escalation row of the lane table, and the two Availability sentences) | The Escalation row cell "Terra, then sol, then Claude at the tier the piece needs." becomes "A failed unit goes one rung up on its own provider: luna, terra, sol, astra; then Claude at the tier the piece needs." The two sentences that read "reroutes terra- and sol-tier work to sonnet" (the Availability row and the paragraph near the end of the Codex section; find both with `rg -nF "terra- and sol-tier" skills/loom-plan-writer`) become "reroutes terra-, luna- and sol-tier work to sonnet". |
| P28 | Per-stage gate coverage | references/verification-rules.md (the paragraph "**Per-stage gate coverage — the producing stage gets its own signal.**" and rule 6, "The full suite runs once, in integration-verify"); SKILL.md (Section 6, the bullet "**The full suite runs once, in integration-verify.**") | Decision E6 reverses the rule "Copy the repo's FULL canonical gate VERBATIM" and the sentence "Each stage's `acceptance` must include every repo-wide gate". Replace those two sentences and the "Scoped subsets ... under-cover the stage's own files" sentence with A of blocks.md; keep the first and last clause of the paragraph's lead ("the producing stage gets its own signal"; a defect deferred to a downstream stage surfaces where it was not written) and its example about a shared test file, rewritten to say the stage's scoped command runs every test in that file. Rule 6's cargo-only examples (`cargo test --lib <module>::`, `cargo test --test <target>`) gain the TypeScript, Python and Go forms of A; its "Reserve the unfiltered run for the integration-verify stage" gains "and the repository's unscoped lint, typecheck and build". SKILL.md's bullet ("**The full suite runs once, in integration-verify.**", Section 6) keeps its bold lead and its closing clause about the `loom plan verify` warning; the sentence between them is replaced by A of blocks.md byte for byte (A carries the phrases the contract tests read and the Rust, TypeScript, Python and Go examples). Rust names stay in the acceptance examples beside the other three. A of blocks.md ends with the sentence "A scoped command covers every file the stage owns"; it stands in both files (tests: contract 7). The tree at the stage base holds no such sentence, so it comes from A. No code check is added for lint or build commands: `loom plan verify` already warns on an unfiltered test command outside integration-verify for the supported runner adapters, and loom cannot know every tool's scope. |
| P29 | at least three ecosystems | references/verification-rules.md, SKILL.md (Section 6 bullet "A criterion whose paths are disjoint") | Search both files for acceptance, lint and test examples that name one toolchain (`rg -nF -e "cargo " -e "clippy"` over them): each such example gains two more from the A text. Report every example you could not extend. |
| P30 | Request logging added to handler | references/authoring-detail.md (Section 10, the sequential-stages example) | Decision D4. After the closing fence of the example whose last line is `description: "Request logging added to handler"`, add a blank line and this paragraph: "A chain that makes the plan deeper than two states its reason in the stage key `dependency_why`, a map from a dependency's id to one sentence: `dependency_why: { api: "the docs build reads the registry the api fills" }`. `loom plan verify` warns on a missing or blank reason and on a key that is no dependency of the stage, and `--strict` fails the warning." R-SEQ edits the sentence above the example; this row adds below it. |

## Replacement texts

### R-SHAPE (decision E1; plain paragraphs)

```text
PLAN FOR THE SHORTEST CRITICAL PATH. A plan's wall-clock is its longest chain of stages plus the slowest worker in each. A stage that waits for another stage waits for that stage's whole life: contracts, implementation, review, gate and merge. Shape the plan so stages run side by side and workers start together.

One stage when the whole change fits one session (Section 4).

More than one stage: skeleton first. The first implementation stage is the skeleton stage. It writes and merges, in a tree that compiles, every new or changed public signature with a stub body, every shared type, and every line in a file that more than one later stage would touch: module declarations, route and command registrations, schema entries. Its contracts pin registrations (a command resolves, a route is mounted, a module is reachable), never behaviour. A skeleton stage is the one place where a body may be a stub. A stub fails loudly when called, never returns a plausible value, and names the stage that replaces it (`todo!("replaced by stage <id>")` in Rust, `raise NotImplementedError("replaced by stage <id>")` in Python, `throw new Error("replaced by stage <id>")` in TypeScript). The plan's integration-verify lists a check that no stub remains: a search of the plan's source files for `replaced by stage` that finds nothing. Every other implementation stage depends on the skeleton stage alone, owns bodies and tests in its own files, and runs beside the others.

A stage depends on another implementation stage only when it needs that stage's finished work: behaviour its own tests call, or output its own text quotes. A dependency that makes the plan deeper than two states (a stage that waits for a stage that itself waits for another) carries a reason in the stage key `dependency_why`: a map from the dependency's id to one sentence naming what the dependent stage needs from the dependency's finished work (behaviour its tests call, or output its text quotes). `loom plan verify` warns on a missing or blank reason and on a key that is no dependency of the stage, prints the reason beside the edge, and `--strict` fails the warning; the remedies are to state what the stage needs or to move the shared file or type into the skeleton stage. A shared file, a shared type or an import is never the reason: it belongs in the skeleton. A file two stages would both edit after the skeleton goes to one of them.

A change too large for one stage (Section 4) is split by territory into stages that run side by side behind the skeleton, never into a chain.

A stage owns one checkout and everything a project keeps in it (installed dependencies, build output, caches, test data), and its workers share that. Add a worker when pieces can share a checkout. Add a stage beside it when they would fight over it (a port, a test database, a generated file).

State the plan's depth, its width and the `loom run -p` value in the overview. `loom plan verify` prints all three.
```

### R-WORKERS (decision E2; plain paragraph)

```text
ONE WORKER PER INDEPENDENT PIECE. Pieces that can run at the same time each get a worker. Put two pieces in one worker only when they must run in order, when they edit one file, or when one is the mechanical companion of the other (a registration line, a fixture, a doc line). A spawn costs about 28,000 tokens of boot and a brief; that is small beside a stage's total and is never the reason to make one worker do two independent pieces in turn. Split a worker expected to run past about 30 minutes. Keep each under about 400,000 tokens. Past about six workers in one stage, add a stage beside it behind the skeleton: the workers of a stage share one checkout and one main agent. This shapes stages; loom sets no limit on how many subagents a session runs.
```

### R-TABLE (Section 5 table)

```text
| Files overlap? | Inter-agent comms needed? | More than about 6 workers? | Solution |
| -------------- | ------------------------- | -------------------------- | -------- |
| NO | NO | NO | Same stage, **one parallel worker per independent piece, all started together** |
| NO | NO | YES | A stage beside it, behind the skeleton (the shape rule above); a **2-level hierarchy** only where one stage must hold them |
| NO | YES | Any | Same stage, **agent team** (wide/exploratory only) |
| YES | Any | Any | **One owner for the file**: the skeleton stage when several stages need it, otherwise one worker; stages that edit one file run in dependency order only when neither can own it |
| ≳10 homogeneous units, wide exploration past one context window, multi-perspective adversarial review, or best-of-N generation | — | — | **`ultracode: true`** — check every parallel-stage group against this row before adding more stages |
```

### R-SIZING (SKILL.md Section 4 paragraph)

```text
**Sizing rubric — one worker per independent piece.** About 400,000 tokens is a Claude worker ceiling, not a target. Measured sonnet workers peak at a median of 86,000. A spawn costs about 28,000 tokens of boot and a brief: small beside a stage, and never the reason to make one worker do two independent pieces in turn. Bundle pieces that must run in order, that edit one file, or that are the mechanical companion of another; keep independent pieces in separate workers. Split a worker expected to run past about 30 minutes. Assign implementation to subagents within orchestration Rule 7's small-change rule.
```

### R-SIZING2 (stage-sizing.md paragraph)

```text
**Size Claude assignments by independent piece.** About 400,000 tokens is a ceiling, not a target. Measured sonnet workers peak at a median of 86,000. A spawn costs about 28,000 tokens of boot and a brief: small beside a stage, and never the reason to make one worker do two independent pieces in turn. Pieces that can run at the same time each get a worker; two share a worker only when they must run in order, edit one file, or one is the mechanical companion of the other. Split a worker expected to run past about 30 minutes. Send all findings of one review round to ONE fix worker before one re-review. Past about six workers in one stage, add a stage beside it behind the skeleton; a stage that must hold more uses a hierarchy (`SKILL.md` Section 5), so their reports do not crowd the stage agent's context. Codex job sizing uses the measured model rates, context and deadline in `codex-implementers.md`.
```

### R-WHY (end of the "Tier every row downward." paragraph)

```text
The Tier cell of a row above the floor carries the reason after the tier, written `(why: <reason>)`, for example `sonnet (why: the retry budget against streaming callers is open)` or `lead (opus) (why: the store layout is undecided)`. `loom plan verify` warns on a row above the floor without one, so `--strict` fails it, and ends its worker summary with the count of floor rows and of rows above.
```

### R-POINTER (authoring-detail.md, in place of its two banners)

```text
The shape rule and the worker rule are in `SKILL.md` Section 5; this section holds examples.
```

### R-MISTAKES (authoring-detail.md "Classic mistakes" list)

```text
- A chain of stages in which each waits for the last because it imports a signature the first could have merged as a stub → one skeleton stage, then stages side by side.
- 4 stages each editing an independent config file, when the whole change fits one session → 1 stage with one worker per file territory.
- A change too large for one stage split by layer (schema, then runtime, then doctrine) so that each layer waits for the one before → split by territory behind a skeleton instead; the layers' shared signatures and registrations are the skeleton's.
```

### R-MERGE (authoring-detail.md Section 10, first paragraph)

```text
**Merge vs. separate stages** — independent file changes that fit one session belong in ONE stage with one worker per independent piece (worktree + session + merge ×1). A change too large for one session is split by territory into stages that run side by side behind a skeleton stage (`SKILL.md` Section 5), never into a chain. A compile-order dependency (B imports a type A writes) is settled by the skeleton, not by a dependency edge.
```

### R-SEQ (authoring-detail.md, first sentence of "Sequential stages when files overlap")

```text
**Sequential stages when files overlap** — give a file two stages would both edit to one of them, after the skeleton has merged the shared lines. When both must change it, in order, chain them with `dependencies` so loom serializes the worktrees (no merge conflict):
```

### R-CHECK1 (Pre-STOP bullet)

```text
- Smallest complete scope chosen; the plan states its depth, its width and the `loom run -p` value; every dependency edge that makes the plan deeper than two states carries a `dependency_why` reason naming what the dependent stage needs from the other's finished work (behaviour its tests call, or output its text quotes); every stub body names the stage that replaces it and integration-verify lists a check that none remains; no speculative features, wrappers, dependencies or configuration.
```

### R-CHECK2 (Pre-STOP bullet)

```text
- Confirm lanes once per the lane reference. Every row starts at haiku, codex luna (mechanical work only), codex terra or agy helium; a row above that states its reason in the Tier cell as (why: <reason>). A stage with mechanical work has a haiku, terra, luna or helium row.
```

## Pins that change with the text

| Test | What it pins | Change |
| --- | --- | --- |
| loom/tests/routing_guidance_contracts.rs | The three phrases of P5, "gpt-6.3-astra" in SKILL.md and codex-implementers.md, "`medium` for a terra unit", a `haiku` row in every worked table, the "Spawn ONE" line of the GOOD example | None. Read-only; the edits keep every pin. |
| loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs | The lead rule "share a design decision" in SKILL.md and authoring-detail.md, the retired lead wordings, "waves of at most three" in parallelization.md | None. Read-only. Do not touch the Lead engineer paragraph or the "Lead engineer rows" section. |
| loom/src/orchestrator/signals/tests_doctrine_v2.rs | "while the session that waited keeps waiting" in SKILL.md and v2-contracts.md (signal-blocks moves the needle from "lets the daemon complete the stage without a session"; H1 of blocks.md carries the new phrase); `## 5. What completion enforces in v2` with "assertion statement", "loosens", "loom hook reviewer-brief"; bookend-stages.md "performance" and "build/test/sandbox" and no "test coverage" | signal-blocks moves the first needle; keep every other pin. |
| loom/src/orchestrator/signals/tests_doctrine_commands.rs | Every `loom` command in SKILL.md and the references resolves in the CLI tree | None. The new text names `loom check`, `loom run`, `loom plan verify` and `loom stage verdict`, which resolve. |
| loom/src/assets/tests/skill_references.rs | Every references/*.md file SKILL.md names exists | None. Do not rename or delete a reference file. |
| loom/src/orchestrator/signals/tests_doctrine.rs | BLOCK_B does not appear in SKILL.md; retired phrases are absent from SKILL.md | None. Do not paste orchestration Rule 7 text into SKILL.md. |
| loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs (created by the sibling stage agy-lane-guidance) | In SKILL.md: `references/agy-implementers.md`, `agy helium`, `agy neon`, "no lane is first or default"; in agy-implementers.md: "loom agy status", "loom agy login" | None. Read-only. The P5 and P6 floor lists keep `agy helium` and `agy neon` with the backticks. |

New tests: the contract file loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs (written before this worker starts, read-only) asserts that SKILL.md carries R-SHAPE and R-WORKERS and that none of SKILL.md, authoring-detail.md, grounding-protocols.md and stage-sizing.md carries a retired phrase. Never edit it.

## Byte ceilings

No byte ceiling pins a plan-writer file. Report `wc -c skills/loom-plan-writer/SKILL.md` before and after.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_v2
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_commands
cargo test --manifest-path loom/Cargo.toml --lib assets::
cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests
rg -nF -e "STAGES ARE EXPENSIVE" -e "Stage Necessity Test" -e "AS FEW SUBAGENTS" -e "1.25 times" -e "Merge task B" -e "four or more" -e "returns its verdict" skills/loom-plan-writer
web/node_modules/.bin/markdownlint-cli2 skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/*.md
```

The `rg` command must print nothing for your files; a hit in plan-template.md, bookend-stages.md or v2-contracts.md is the signal-blocks worker's, who runs beside you: report it, never fix it. Test commands that name a module other workers also change may fail inside a file you do not own: report that failure, never fix it.

## Traps

- doc/loom/knowledge/mistakes/doctrine-and-acceptance.md, "After Landing a Doctrine, Grep for the Phrasing It RETIRES": run the `rg` above and a second search for "as few", "fewer stages" and "ONE stage with" across the directory; a restatement in prose that this table does not list is reported, not guessed at.
- Commit 6228f0f98 added the line `Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.` to SKILL.md Section 5 (after the sentence `Use parallel subagents and skills to maximize performance.`) and to references/plan-template.md, and a closing sentence naming the agent-team line to the bullet "The stage description must let the contracts be written first." in references/v2-contracts.md. No row above edits or deletes those paragraphs: P3 deletes only the Stage Necessity Test subsection, and P22 and P23 edit other bullets of SKILL.md; the signal-blocks worker's rows V17 to V24 (plan-template.md, bookend-stages.md, v2-contracts.md) are not yours. After the edits, `rg -nF "Contract session: write the contracts as an agent team" skills/loom-plan-writer` still hits SKILL.md and plan-template.md, and `rg -nF "agent-team line for the contract session" skills/loom-plan-writer` still hits v2-contracts.md.
- The sibling plan added "no lane is first or default" and agy words to SKILL.md; keep them.
- Section 4 of SKILL.md keeps "Plan every stage to finish in ONE session under 500,000 tokens" and the 90-minute estimate. Only the stage-merging advice goes.
- Do not add a new reference file. `loom plan verify` is the only place the shape block is described; do not describe its format.
- Plain declarative sentences; no stock phrases. Every fenced block names its language.
- Paste a replacement text that the brief gives as one line as one line, and when you must wrap a line, never let the text outside backticks start a line or follow an odd backtick with the word `loom`: `loom/src/orchestrator/signals/tests_doctrine_commands.rs` (read-only) reads inline code line by line and resolves every `loom` command it finds against the CLI, so a wrapped span is read as a command that does not exist.

## Report

Files changed; every sentinel with a hit this table does not list; every spelling you corrected after reading the worktree build's help text; the SKILL.md size before and after; whether the markdown lint passed.

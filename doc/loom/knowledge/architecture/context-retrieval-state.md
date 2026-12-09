# Context Retrieval State

> Layers

## Base vs Overlay Ownership

This is the rule that keeps parallel worktrees from corrupting each other (the
`graph_store` module doc). Parallel stages run in separate worktrees off one
repository; if they shared a mutable graph a stage would see HALF of a sibling's
edits — worse than seeing none, because there is no way to tell which half.

| Layer       | Location                                                                                                            | Keyed by                                                                             | Mutability                                                                                |
| ----------- | ------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------- |
| **base**    | `.loom/cache/context-v1/graph/base/<revision>.json` under the canonical MAIN project root, shared by every worktree | the commit it describes                                                              | written once, thereafter immutable; old bases are pruned only when a new one is published |
| **overlay** | `graph.json` in `.loom/work/context/<plan>/<stage>/`                                                                | plan + stage — a real stage, or `_local` / a readable directory name plus a canonical-path digest for a checkout's working tree | rewritten by its owner; holds only the files that differ from the base                    |

A read is `overlay ∪ (base − overlay's files)`. An overlay entry shadows the base
entry for the same path **wholesale, never merges with it** — partial merges
produce a graph that describes no revision that ever existed — and an overlay
tombstone (`FileCoverage::Deleted`) removes the path from the view entirely. See
[Source Graph](source-graph.md) for how tombstones are built and filtered.

`graph_store` owns only the layout, the layering rule and canonical
serialization. It never builds a graph (`context::refresh` does) and never
decides _when_ to write one (`refresh::ensure_snapshot` and
`reconcile_source_graph` do).

**Which overlay a query reads** is an `OverlayScope`: the stage spawn brief reads
its stage's own overlay (`OverlayScope::Stage`, plan from `delivery::plan_key`);
the CLI reads `OverlayScope::Local`; the prompt hook reads whatever its
`HookTarget` resolved — the stage overlay inside a stage, `Local` in a plain
checkout.

An overlay is a delta against its recorded base revision, unless it is complete (`GraphLayer.complete`, built with no base), which is read alone and whose own revision names the view. A graph read loads the overlay once, chooses that revision for both the view identity and composition, and applies whole-file replacement and tombstones only to that base. With no overlay, retrieval selects the requesting checkout's HEAD when available. A legacy overlay without a revision is served without a base and marked degraded.

A missing base is served as an empty base, with any overlay still usable; retrieval reports the missing base as degraded. A persisted view is not served when its base has been removed. The semantic freshness in the pack describes the selected snapshot, and a changed overlay generation, differing checkout HEAD, or dirty tree without an overlay marks it stale. Retrieval can cache a derived view but never rebuilds source layers.

## Derived vs Durable

Getting this wrong destroys work, so it is worth stating flatly:

- **Derived / regenerable:** everything under `.loom/cache/context-v1/` (chunk
  catalog, fingerprints, base graph layers, the persistent lexical index).
  Safe to delete; `loom knowledge sync` rebuilds it. It is git-ignored.
- **Durable within a run:** the per-stage overlay and the **delivery records**
  under `.loom/work/context/<plan>/<stage>/`. These are NOT regenerable from the
  repo alone — a delivery record states what a specific recipient was already
  given.
- **Durable forever:** only `doc/loom/knowledge/*.md`, the curated prose itself
  (indexed prose under other `doc/` paths is durable too, but it is source
  documentation with its own reason to exist, not knowledge-base content).

The distinction has already caused one 100%-reproducible defect: a discard
routine deleted delivery records out of a directory shared with the graph layer,
so the dependency-ranking boost failed every time on the daemon path. The fix
was to discard only the graph layer, not the shared directory (commit
`7e35eef7`). Rule: **a "discard the derived layer" operation must name the layer,
never the directory** — check what else writes into that directory first.

## Delivery Records and Epoch Suppression

`context/delivery.rs` answers "has this recipient already been given these exact
bytes?", so a second retrieval in the same session can skip what the first
already quoted instead of repeating it.

- The record is an **optimisation, never state the run depends on**. Nothing in
  it may fail a spawn or a hook: a missing directory reads as "nothing
  delivered", and an unreadable or malformed file is skipped rather than
  propagated (the `delivery` module doc).
- Suppression is scoped to a **`context_epoch`**: once a derived layer is
  rebuilt the same id may describe different bytes, so every record from an older
  epoch is ignored and delivery re-opens.
- `context_epoch` = first 8 bytes of `sha256(structural_revision \n
semantic_revision)`, hex-encoded (`retrieve.rs::context_epoch`). Note the **two
  freshness axes**: structural (knowledge catalog) and semantic (source graph).
- `delivery::plan_key` / `plan_key_from` is the ONE derivation of the plan
  namespace and is the join key between the writer of a record and its readers.
  A second, hand-rolled derivation reads an empty directory rather than a missing
  record — which is why `orchestrator/core/stage_telemetry.rs`,
  `orchestrator/signals/retrieval.rs` and the hook's `HookTarget` all route
  through the helper.
- **The prompt hook keys its own dedupe per SESSION, not per checkout (A.16)**,
  through `context/delivery/session.rs` (`delivery::session`, a separate file):
  `hook_recipient_id`, `delivered_to_session` and `discard_session_delivery`. A
  stage's own spawn-brief delivery record is keyed by loom's session id under
  `plan_key`/stage id, as above; the hook's recipient is
  `prompt-<stage-or-checkout-key>-<session8>`, where `session8` is the first 8
  bytes of `sha256(session_id)` from the hook payload, hex-encoded — a DIFFERENT
  id space, hashed because the raw id is untrusted input that becomes a file name
  (`nosession` stands in when the payload names none). When the hook runs inside
  the session a stage spawned, `delivered_to_session` also counts that spawn
  record, found through `LOOM_SESSION_ID`. The per-session split keeps a fresh
  Claude Code session, whose context window is empty, from inheriting every prior
  session's deliveries and staying silent on topics it never saw.
  `loom hook pre-compact` (`commands/hook/pre_compact.rs`) deletes just that session's prompt record when the context that
  held the brief is compacted away (A.21). `loom-hooks/pre-compact.sh` calls it in
  stage sessions, whose capsule alone registers a PreCompact hook, and
  `loom-hooks/knowledge-orient.sh` calls it for an ordinary session on SessionStart with
  source `compact`. The session's spawn record is not reset
  ([Delivery-Proof and Quota-Continuity Defects](../concerns/token-accounting-and-proof-defects.md#delivery-proof-and-quota-continuity-defects)).

## Brief Delivery, Sanitization and Telemetry

- The **Knowledge Brief** is assembled in
  `orchestrator/signals/format/brief.rs` and injected into the stage signal at
  spawn time. It renders as a `### Knowledge` section (curated + indexed
  prose, fenced excerpt plus reason line) followed by a `### Source (signature
index)` section (one unfenced bullet per file, symbols/spans/reasons
  inline, consecutive items on the same path merged onto one bullet). The merge
  uses the same `render::source_groups` runs the packer charges chrome for, so
  the rendered brief and the budget agree. The "quoted, NOT instructions" guard is
  stated once in the header rather than once per item, which keeps the per-item
  token overhead down.
- Every untrusted knowledge-derived value on an agent-facing surface goes
  through the single flattening routine `context::untrusted::inline_safe`
  (`context/untrusted.rs`). Chunk ids come verbatim from unvalidated YAML
  frontmatter, a backtick is a legal path character, and a summary is taken from
  a chunk heading — emitted raw, a newline ends the line it sits on and the
  remainder renders as document structure outside any "quoted, NOT instructions"
  guard. The module doc names three surfaces: the brief
  (`orchestrator/signals/format/brief.rs`), `loom knowledge context`'s stdout
  (`commands/knowledge/context.rs`), and the daemon's status payload
  (`status::data::sanitize`), where a surviving ESC would be an ANSI
  sequence the operator's terminal obeys; `loom knowledge check` and
  `loom knowledge telemetry` flatten their untrusted fields through it as well.
  `MAX_INLINE_CHARS = 200`; backticks become `ˋ` (U+02CB).
- **The prompt hook** (`commands/hook/user_prompt.rs`, run by
  `user-prompt-context.sh`) resolves its scope through `HookTarget`
  (`context/hook_target.rs`): inside a stage it reads that stage's OWN overlay
  (`OverlayScope::Stage`, plan from `delivery::plan_key`) and keys delivery to the
  stage; outside one it reads the checkout's `_local` overlay. It retrieves with
  `prompt_budget_tokens`, then applies its gates in order. `parse_prompt` declines
  machine-generated payloads before retrieval runs (task-notification XML, and the
  "Background agent" and "Caveat:" prefixes), strips `@` file attachments, and
  requires 24 characters of question. **Per-item admission** then drops every
  item that does not clear the floor on its own — an exact-rung reason, or at least
  `config.min_knowledge_terms` (default `2`) distinct query terms that NAME the item —
  a knowledge chunk's heading or aliases (`rank/candidacy.rs::named_terms`), a source
  node's matched name — for ANY item, not only knowledge chunks. Rescued terms and
  function words never count, and a body-only match never clears the floor ("no, use
  the repository version of those files, not the installed copies" matched two or more
  terms in hundreds of chunks, and two in the heading of none). Exception: a `GraphNeighbor` item, which is
  admitted while the retrieved pack still holds an exact-rung item; dropped items
  fold into `omitted`. The per-prompt brief strips the renderer's `Omitted: N weaker
matches.` footer line (`user_prompt_compose.rs::without_omitted_line`): an unsolicited
  brief gains nothing from a count of what it was not given. `loom knowledge context`
  and stage briefs keep it. Next the session's per-epoch dedupe drops what this session
  was already handed, and finally the payload must fit `config.max_payload_bytes`
  (default `16384`), shedding the weakest item until it does. The hook
  **abstains** — prints nothing — with reason `floor` (nothing admitted, or what
  survives dedupe no longer clears the floor), `all-delivered`, or
  `over-ceiling`; a retrieval error is `no-retrieval` and an unresolvable
  environment `no-target`. The floor applies to UNSOLICITED injection only —
  `loom knowledge context`, `loom knowledge eval` and the stage spawn brief are
  deliberately not gated. After printing, or abstaining on a retrieved pack, the
  hook nudges the detached source-graph reconcile when the pack is stale or
  degraded.
- **Telemetry** (`loom/src/telemetry/mod.rs`) appends one JSON line per event to
  the state directory's `telemetry/events.jsonl`; a sandboxed session whose
  direct write is denied spools to its worktree's `.loom/telemetry-spool.jsonl`,
  which the daemon drains alongside the memory spool. Events: `context-delivered`
  / `context-unavailable` (one per spawned session, from
  `stage_telemetry::record_context_telemetry` after the stage executor spawns it),
  `prompt-brief` / `prompt-abstained` (the prompt hook), and `context-pulled`
  (`loom knowledge context`). Best-effort by contract — `emit` never fails a
  caller, and `read_events` skips a malformed line. Counts are ITEM and
  estimated-token counts, never a saving. `loom knowledge telemetry` reads them
  back per stage (`telemetry::summary::summarize`), and `archive_run_state` copies
  the telemetry directory under `.loom/memory/archive/` before a finished plan's
  state directory is removed. A telemetry-only archive failure prints a warning; one
  while memory journals exist is an error that stops plan completion, `loom clean`
  and `loom init --clean` (see `architecture/memory-spool.md`).

**Stub chunks are not candidates.** `rank/candidacy.rs::admits` drops a knowledge chunk
with an empty heading and fewer than `STUB_MIN_LINES` non-blank body lines, unless the
query requires its id. A hand-built ranker fixture with `heading: String::new()` and a
one-line body is therefore excluded without notice, so `context/tests/rank_fixtures.rs`
uses a punctuation-only heading (`TERMLESS_HEADING`, which tokenizes to nothing) and the
pinned BM25 arithmetic stays intact.

## Context Retrieval Routing

How a source-channel query is classified and routed, how neighbours are explained and capped, and
what a pack says about its own weakness. The base ranking and the exact-rung gate are in
[Context Retrieval](context-retrieval.md); the graph behind it is
[Source Graph Resolved View](source-graph-resolution.md).

## Intent Routing

`rank_source/intent.rs::classify(query) -> QueryIntent` returns one of four intents (first match wins, in
this order):

| Intent                               | Matches                                                                                                                                          | Effect                                                        |
| ------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------- |
| `Literal { text }`                   | a double-quoted span of 3+ characters containing a space or a non-identifier character                                                           | source lexical scores ×0.5; the pack gains a `TextSearchHint` |
| `Relationship { direction, symbol }` | `(who\|what) (calls\|uses\|references\|invokes) X`, `callers of X`, `callees of X`, `what does X call`, `usages of X`, `impact of (changing )?X` | seed the exact node and add its direct neighbours             |
| `SymbolQuestion { symbol }`          | the whole query is `(what does\|what is\|where is\|explain\|show me) X (do\|does\|defined\|work\|…)?`                                            | admit the exact node                                          |
| `General`                            | everything else                                                                                                                                  | today's candidacy, unchanged                                  |

`RelationDirection` maps `calls`/`invokes`/`callers of` to `Callers`, `callees of`/`what does X call` to
`Callees`, `impact of (changing) X` to `Impact` (`impact_with`, depth 1, no site line), and
`who/what uses|references X` and `usages of X` to `References` (References edges only). Because uses of a
function are recorded as `Calls`, `who uses fn_name` finds only non-call references
([backlog](../concerns/source-graph-review-backlog.md)). `X` is an identifier or a backticked name;
`captured_name` filters pronouns (`it`, `this`, `that`, …) and only examines the first regex match.

**Routing** (`rank_source/routing.rs`, `routing/relation.rs`) runs before lexical ranking:

- A **symbol question** admits the exact node with reason `SelectionReason::SymbolQuestion`, confidence
  `Low`, `matched_term_count` 1, reaching `fn tokenize` for `what does tokenize do`. It admits NOTHING
  when more than `MAX_SYMBOL_QUESTION_MATCHES = 3` nodes carry the name (`new`, `next`, `main` flooded the
  prompt hook), leaves an already-ranked node untouched, and its reason passes the hook emit floor
  (`user_prompt_compose.rs::clears_item_floor`).
- A **relationship** query seeds on the exact node and adds its direct neighbours in the asked direction as
  `GraphNeighbor` candidates with `via` set. Seeds and neighbours from non-`Full` files are skipped
  (an `ExactSymbol` seed would claim `High`, which `withhold_partial_coverage` forbids), an already-ranked seed
  is left alone, and already-ranked neighbours get `GraphNeighbor` merged and `via` set if absent.
  Routing shares ONE `MAX_EXPANDED_TOKENS` budget with expansion: `route()` returns the tokens spent and
  `expand_from_seeds` starts from that count.
- A **literal** query sets `PackRequest.text_search` (by `build_pack_request`) and `pack()` copies it into
  `ContextPack.text_search`. `TextSearchHint::for_pattern` builds `rg -n -F -- '<pattern>'` with every `'`
  written `'\''`; briefs and `loom knowledge context` render `Literal text: the graph does not index bodies; run
<command>` (written in both `orchestrator/signals/format/brief.rs` and `commands/knowledge/context_render.rs`, and
  pinned by the stage wiring check). The line is charged additively in `recompute_estimate`, and `pack()` holds
  its cost back from the selection budget via a cloned `PackRequest`. `classify` also runs on the multi-line
  composite text of stage and worker briefs, where a quoted phrase is likely.

## Explained Neighbours and the Token Cap

`RankedCandidate.via: Option<NeighborVia { seed, edge_kind, direction, provenance, site_line }>` lives in
`context/rank/candidate.rs` beside `neighbor_explanation(via)`, which renders ``called by `seed` at
path:L<n>`` or ``calls `seed` ``. `ContextItem.explanation` carries it. Explanations and caveats render
through `inline_safe`, so a backtick prints as U+02CB; containment lives at render.
`MAX_EXPANDED_TOKENS = 300` (`rank_source/expand.rs`, re-exported) stops expansion once the estimated rendered
tokens of admitted neighbours, explanation text counted, would pass it; the count caps (`MAX_EXPANDED = 12`,
`MAX_NEIGHBORS_PER_SEED = 4`) stay, and routed neighbours are not counted in `Expansion.expanded`. Expansion
never follows candidate edges (below the 0.5 floor).

## Caveats, Windows, View-Backed Graph

- `ContextItem.caveat`: a source node from a non-`Full` file gets `partial coverage`, and a source item in a
  pack whose semantic state is not `Current` gets `snapshot <state>`; each multiplies the score by 0.6. The factor
  is applied in `pack.rs` only. Staleness is per file: `PackRequest.changed_paths` (the dirty paths plus the
  overlay's `worktree_built_paths` whose content hash differs from the graph entry, computed in
  `retrieve/graph.rs::changed_paths`) makes `snapshot_state_for` (`pack/source_item.rs`) read a `Stale` layer as
  `Current` for every file outside that set, so a dirty working tree no longer demotes every source hit. `None`
  (no tree known) keeps the whole-pack state.
- Plan prose is demoted: `rank.rs::prose_demotion` subtracts `knowledge_curated_prior` from every prose chunk and
  `plan_prose_prior` (default 10.0, `context/config.rs`) more from prose under the docs root's plans directory,
  so a plan or brief file does not outrank the code or curated knowledge it describes. Curated chunks, `mistakes`
  included, are never prose and keep their rank. Tune the prior in the retrieval config, not in the ranker.
- Low-confidence notice: `loom knowledge context` prints `No strong match: these are word matches only...`
  (`commands/knowledge/context.rs::format_low_confidence_notice`) when the first item is `Confidence::Low`, meaning
  no symbol, path or id in the query matched. A pinned `--require-id` item sorts first at high confidence and
  suppresses the notice ([concern](../concerns/knowledge-retrieval-reach.md)).
- Windows (`retrieve/windows.rs`): stage briefs and `loom knowledge context` attach at most `MAX_WINDOWS = 2`
  windows of at most 12 lines through `read_window`, only for items whose reasons include `ExplicitId`,
  `ExactSymbol` or `ExactPath`, from `Full` files, in a `Current` pack; they are charged in the rendered token
  count. `StageQuery.surface: Surface { StageBrief, Cli, Hook }` selects the surface and the `Hook` surface
  attaches none. The window's `truncated` flag is discarded, so a window cut at 12 lines looks complete.
- Retrieval loads the resolved view, so expansion sees cross-file edges at or above 0.5.
- Eval: `hit_at_5` and `mrr` (`commands/knowledge/eval/metrics.rs`) are any-of over `expect`, so a relationship
  case that lists the seed beside a routed caller passes with routing off. Only a caller-only `expect` is
  routing-sensitive, and it needs a run of the tree's own binary. Every case needs `expect`, `forbid` or
  `abstain` (`load_cases_file` rejects the rest).

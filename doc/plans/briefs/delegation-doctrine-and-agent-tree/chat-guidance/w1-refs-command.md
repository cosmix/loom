# W1: the `loom plan refs` core and command module

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` first: decisions D2, D2a,
D2b and "The pinned interface of `loom plan refs`" are binding. Implement the dependents
computation and the command module, and unit-test them. W4 wires the CLI variant, the dispatch
arm and the permission in a second wave; you do not touch those files.

## Files you own

- `loom/src/planning/refs.rs` (new) and `loom/src/planning/refs/tests.rs` (new)
- `loom/src/planning/mod.rs` (add `pub mod refs;` in alphabetical order, between `project` and
  `resolves`; the module list also holds `findings`, which stays)
- `loom/src/commands/plan/refs.rs` (new) and `loom/src/commands/plan/mod.rs` (add `pub mod refs;`
  between `hook` and `serve`; the list also holds `findings`, which stays)

The contract file `loom/tests/planning_refs_cli_contracts.rs` already exists and is frozen; read
it before you start, never edit it. It passes once W4 has wired the CLI.

## Read first (locate by symbol; ranges are indicative)

- `loom/src/planning/project.rs`: `ProjectDoc` (`references`, `lock`, `sections`), `Feature`
  (`vision_rows: Result<..>`, `metaplans: Vec<(PathBuf, Vec<MetaplanEntry>)>`), `Project`
  (`docs: BTreeMap<PathBuf, ProjectDoc>` keyed by repo-relative path, `features`, `tree`,
  `implements`) and `Project::text(&Path) -> Option<&str>` (`pub(crate)`).
- `loom/src/planning/xref.rs`: `RefForm { RelativeLink, PathToken, PlanFile }` and
  `Reference { form, raw, line (0-based), target: Option<(DocId, Option<String>)> }`. `raw` is
  the destination or token as written. `resolve` returns `None` for an anchor that is not a
  heading of the target (it searches `headings`, not `DocSections::find`), so such a link never
  reaches you.
- `loom/src/planning/kinds.rs`: `DocKind::{Vision, ProductSection { feature, number },
  Metaplan, Plan { slug, feature, .. }}` and `DocId`.
- `loom/src/planning/metaplan.rs`: `MetaplanEntry { heading, anchor, slug, line (0-based, the
  heading line), covers: Vec<SectionRef> }`.
- `loom/src/planning/implements.rs`: `ImplementsLine { line: Option<usize> (0-based), .. }` and
  `claims()`, one `SectionRef { number, anchor: Option<String> }` per claim of the plan's first
  bare `Implements:` line.
- `loom/src/planning/trace/tokens.rs`: `pub fn stage_lines(text: &str) -> Vec<StageLine>`, with
  `StageLine { stage, refs: Vec<SectionRef>, bad, line (0-based) }`, one per
  `Implements (stage:<id>):` line.
- `loom/src/planning/vision.rs`: `VisionRow { number, name, line (0-based) }`.
- `loom/src/planning/sections.rs` (about lines 30-83): `Span { start_line, end_line, hash }`,
  `HeadingSection { level, title, anchor, span }`, `DocSections { headings, .. }`. A heading's
  span runs to the line before the next heading of the same or a shallower level, so a `##` span
  holds its `###` subsections. `DocSections::find(anchor)` also resolves the reserved anchors
  `""`, `loom-metadata` and `stage:<id>`, which are not headings: look headings up in
  `headings` by `anchor`, as `xref.rs` `resolve` does.
- `loom/src/planning/problems/plans.rs`: how a plan slug maps to its path and feature
  (`project.tree.plan(slug)` gives `plan.path` and `plan.feature`).
- `loom/src/commands/plan/check.rs` `execute`: root discovery (`toplevel`), `Project::load`,
  exit code 2 and `inline_safe` on every stderr line. Copy its error handling.

## The core: `loom/src/planning/refs.rs`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefKind { Link, Covers, Implements, Stub }

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependent {
    pub path: PathBuf,          // repo-relative
    pub line: usize,            // 1-based
    pub kind: RefKind,
    pub text: String,
    pub anchor: Option<String>, // the anchor the dependent names; None = whole document
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefsError {
    UnknownDocument { path: PathBuf, docs_root: String },
    UnknownHeading { path: PathBuf, anchor: String },
}
// impl Display for RefsError: "<path> is not a document under <docs_root>/" (the name is
// `project.tree.docs_root.name()`, `doc` by default) and "<path> has no heading #<anchor>".

pub fn dependents(project: &Project, target: &Path, anchor: Option<&str>)
    -> Result<Vec<Dependent>, RefsError>;
```

`planning/refs.rs` imports nothing from `crate::commands` and does no terminal formatting:
`loom/tests/layering_contracts.rs` `only_cli_and_commands_import_commands` fails any production
file outside `src/commands` and `src/cli` that names `crate::commands`.

Rules, in this order:

1. `target` must be a key of `project.docs`, else `UnknownDocument`. With `Some(anchor)`, one of
   the target's `sections.headings` must have exactly that `anchor`, else `UnknownHeading`
   (`loom-metadata` and `stage:<id>` are not headings). `About:` lines of a findings ledger
   are not read.
2. The anchor rule (D2a), applied to links, `Covers:` and both kinds of `Implements` line. A
   reference matches when the query has no anchor, when the reference names no anchor, when
   both anchors are equal, or when both anchors name headings in the target's
   `sections.headings` and one heading's `span` contains the other's (`a.span.start_line <= b.span.start_line &&
   b.span.end_line <= a.span.end_line`, either way round; `end_line` is exclusive). A
   reference anchor that does not resolve matches only by equality.
3. `Link`: for every `(path, doc)` in `project.docs` other than the target, every reference
   whose `target` is `Some((id, ref_anchor))` with `id == target_doc.doc.id` and a matching
   anchor, whatever its `form` (a relative link, a `doc/` path token in text, a backticked plan
   file). `line = reference.line + 1`, `text = reference.raw`, `anchor = ref_anchor`.
4. When the target's kind is `ProductSection { feature: Some(f), number: n }`:
   - `Covers`: for each `(metaplan_path, entries)` of feature `f`'s `metaplans`, each entry with
     a `covers` item of number `n` and a matching anchor gives one dependent at the metaplan
     path, `line = entry.line + 1` (the heading line), `text = entry.heading`, `anchor` = the
     covers item's anchor.
   - `Implements`: each plan of `project.tree` whose `feature == Some(f)`:
     - its bare line: `project.implements.get(slug)` (skip the plan when absent; unreadable
       plans have no entry), each claim of number `n` with a matching anchor gives one
       dependent, `line = implements line + 1` (1 when the line is unknown);
     - its stage lines: `stage_lines(project.text(&plan.path).unwrap_or_default())`, each
       `SectionRef` of number `n` with a matching anchor gives one dependent at
       `stage_line.line + 1`.
     In both, `text = "section_NN"` or `"section_NN#<anchor>"` (two-digit number) and `anchor`
     = the claim's anchor.
   - `Stub`: when `f`'s `vision_rows` is `Ok` and holds the row of number `n`, one dependent at
     the feature's vision path (the `project.docs` entry whose kind is
     `Vision { feature: Some(f) }`), `line = row.line + 1`, `text = row.name`, `anchor = None`.
     The stub is listed whatever the query anchor. When a `Link` sits on the same
     `(path, line)` as this stub (the vision row also links to its section), drop the `Link`
     (the same rule as rule 5).
5. When the target's kind is `Plan { slug, feature: Some(f), .. }`: `Stub` is the entry of `f`'s
   metaplans whose `slug == Some(slug)`, at the metaplan path, `line = entry.line + 1`,
   `text = entry.heading`, `anchor = None`. Drop any `Link` whose `(path, line)` equals a
   `Stub`'s: the backticked plan filename on the entry heading is the same dependency.
6. `locked = project.docs[path].lock.is_some()` (a `DONE-`, `IN_PROGRESS-` or archived plan is
   locked).
7. Sort by `(path, line, kind, text, anchor)`, then `dedup()`: equal entries are adjacent only
   under the full key.

Unit tests in `loom/src/planning/refs/tests.rs` (declared from `refs.rs` as
`#[cfg(test)] mod tests;`), built on a temp `doc/` tree loaded with `Project::load` the way
`loom/src/planning/tests/problems_tests.rs` builds its projects. Its `tree` and `vision` helpers
(`loom/src/planning/tests/mod.rs`) are private to `planning::tests`: write a small local
equivalent in `refs/tests.rs` (a temp repository holding `doc/` and the given files, and a
vision with a `| # | Name |` specification table) and do not edit the originals.

- the anchor rule: a whole-document link is kept for an anchored query, a link to a sibling
  anchor is dropped, a link to a `###` subsection is kept for its `##` parent's query, and a
  `Covers:` naming the parent is kept for the subsection's query;
- a `doc/product/<f>/section_01.md` path token in plain text is listed as kind `link`;
- an `Implements (stage:<id>):` line is listed as kind `implements` at its own line;
- a plan's stub, listed once (no `link` on the same line), and a vision row that also links to
  its section, listed once as `stub`;
- a locked plan marked `locked`;
- an unknown document and an unknown heading.

The `planning::refs::` filter in acceptance fails when it selects zero tests.

## The command: `loom/src/commands/plan/refs.rs`

- `pub fn execute(target: &str, json: bool) -> Result<()>` (W4's dispatch arm calls exactly
  this).
- Split `target` at the first `#`. Strip a leading `./`. The target is repository-relative,
  never relative to the working directory. An absolute path is accepted when it lies under the
  repository root, compared after the same canonicalization the root gets
  (`crate::git::revision::toplevel`), and is made relative to it. An empty anchor after `#` is
  treated as no anchor.
- Root discovery, `Project::load` and their failures exactly as `check.rs` `execute`, with the
  prefix `loom plan refs:` and one space, exit code 2.
- A `RefsError` prints `loom plan refs: <error>` on stderr, the whole line through
  `inline_safe`, and exits 2, printing nothing on stdout. The error names the configured docs
  root (`project.tree.docs_root.name()`), never a hard-coded `doc/`.
- Human and JSON output exactly as common.md pins. Human `<target>` is the path plus
  `#<anchor>` when given. JSON goes through `serde_json::to_string_pretty` of a private
  `Serialize` struct `{ target, anchor, refs }`.
- Every path and text printed in human output, and the `<target>` in both header lines, goes
  through the same `inline_safe` the check command uses, so a control character in a heading
  cannot reach the terminal. Its 200-character cut is accepted for human output; JSON is not
  cut. Put the human
  formatting in a function that returns the lines, and unit-test it in an inline
  `#[cfg(test)] mod tests` at the bottom of `commands/plan/refs.rs`: a `Dependent` whose `text` holds
  `\u{1b}[31m` and whose path holds `\u{7}` formats to lines holding neither byte, and a
  locked dependent's line ends with a space and `(locked)`.

## Checks you may run

`cargo build --manifest-path loom/Cargo.toml` and
`cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`, and
`cargo test --manifest-path loom/Cargo.toml --lib commands::plan::` for the unit tests of
`commands/plan/refs.rs`, and `cargo test --manifest-path loom/Cargo.toml --lib planning::refs::`
for the core's tests (they build temp document trees with `TempDir` and `Project::load`, with no
git repository). Do not run tests that create fixture git repositories; the orchestrator runs
them after you finish.

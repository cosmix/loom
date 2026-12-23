---
verified: 5546d3c47ddc1f8890b40157134f057393b8b90e
---

# Skill Catalog

>

## Skill Catalog: Two Roots, and Why the Split

Skills load from TWO roots, not one: `~/.claude/skills/` (10 CORE skills, named in
`skills/core-skills.txt`, one bare name per line, no trailing comments; the parsing rule is trim, then skip blank and `#` lines.
Only the Rust binary reads it: `install.sh` calls `loom install-assets`, although the header comments of that file and of
`skills/index_catalog.rs` still name `install.sh` as a second reader) and
`~/.claude/loom-skill-catalog/` (the other 66 skills). `loom/src/skills/index_catalog.rs` holds
the compiled-in core manifest (`include_str!` of `skills/core-skills.txt`), the two-root loader
`load_with_catalog`, and `skill_invocation()`, which renders the CORRECT form per root: a bare
`/loom-<name>` slash-form for a core skill (resolves directly), or
`Skill(skill="loom-skills", args="<name>")` for a catalogued one (per
`skills/index_catalog.rs::skill_invocation` — the catalog loader lives behind the `loom-skills`
skill, not a direct slash command). `loom/src/skills/install_layout.rs` reads the saved skill layout only. Embedded
`assets::install::install_all` performs non-destructive asset placement during installation and
self-update.

**Both modules are separate files from `index.rs`/`self_update/mod.rs`**, which holds each under
the size limit. `index.rs` keeps `add_skill`/`parse_skill_file` private.

### Why Most Skills Live Outside `~/.claude/skills`

Keeping the primary directory small is necessary but not sufficient: the split also exists
because of a hook interaction that would otherwise make most of the catalog unusable.
`loom-hooks/read-guard.sh` is a GLOBAL `PreToolUse:Read` hook, and its shared core
`loom_read_discipline_check` (`loom-hooks/_read_discipline.sh`) applies rule 1 to an unbounded
read of a file over `READ_GUARD_LINE_LIMIT` (400 lines): it redirects the read to
`loom map --outline`. Inside a live stage (`LOOM_STAGE_ID` set and the main agent a live ancestor
of the hook) the first whole read per agent and absolute path is denied with the outline when one exists (an
unoutlined file only warns) and the agent's repeat passes, whatever the source graph covers and without `deny_enabled`
(`loom_read_deny_once`, `loom-hooks/_read_ledger.sh`). Outside a live stage, or with
`[hooks] read_gate = false`, the same message is only a warning. See
[Read Gate](read-gate.md).
27 catalogued skills exceed 400 lines (`loom-react` 1618, `loom-istio` 1203), and the loader
instructs the model to read a catalogued `SKILL.md` IN FULL, so rule 1 would argue the model into
a partial and useless load. Rule 0 therefore exempts `SKILL.md` under both skill roots
(`~/.claude/skills/*/` and `~/.claude/loom-skill-catalog/*/`, plus the `.codex` and `.agents`
equivalents) from every line-count rule, with no warning, rather than shrinking the skills or
weakening the "read it in full" instruction.

### A Second, Independent Exemption Was Needed for the Same Reason

The `worktree-file-guard.sh` exemption (`allow_skill_file`) covers any plain uid-owned single-link file
under `<root>/<name>/` in `~/.claude/skills` or `~/.claude/loom-skill-catalog`, so a skill's
`references/` are readable in a worktree; it applies to Read, Glob and Grep only. The read-guard
line-limit exemption below still covers `SKILL.md` alone.

A catalogued `SKILL.md` is loaded via the **Read tool**, not the Skill tool (the loader's
`allowed-tools: [Read]`). `loom-hooks/worktree-file-guard.sh` is a separate `PreToolUse` guard on
Read/Glob/Grep that blocks every path outside the worktree, so inside a worktree stage session
BOTH skill roots return exit 2 unless exempted — and `loom-hooks/_read_discipline.sh` (the shared core
behind `read-guard.sh`/`poll-guard`) needed the SAME exemption independently, since it is a
second, separate Read-class hook. Only one of the two guards was patched at first, leaving all 53
catalogued skills unreachable from a worktree session even after the read-guard fix landed.
**Rule: a feature that moves loading from the Skill tool to the Read tool must be re-checked
against every Read-class hook, not just the first one found.**

The worktree-file-guard exemption itself had a path-matching trap: a shell `case` glob written as
`*.claude/skills/*/SKILL.md` matches any directory ANYWHERE on disk whose name merely ends in
`.claude` (the leading `*` crosses `/`), and later a canonicalized `RESOLVED_PATH` (via
`realpath`) was compared against a non-canonicalized `$HOME`-built root — so a `HOME` that is
itself a symlink (autofs homes, `/home/x -> /data/x`, macOS `/Users`) silently re-broke the
exemption. Both bugs share one prevention rule: anchor a containment exemption to a root built
from `$HOME` (fail closed if `HOME` is unset) with the variable component constrained to ONE path
segment, and canonicalize BOTH sides of any path comparison with the same helper before diffing
them.

**Adding a core skill touches the count in six places.** `loom/src/skills/index_catalog.rs`
`every_core_skill_name_has_a_skill_directory` hardcodes the manifest length (10), and the prose
count also lives in `README.md` (the cost-control line and the install table),
`skills/loom-skills/SKILL.md`, `codex/skills/loom-skills/SKILL.md` and `agy/skills/loom-skills/SKILL.md`. Adding a skill changes the count, and the test fails until all of them agree; update them with
`skills/core-skills.txt` in one change.

**`skills/loom-plan-writer/` is a condensed `SKILL.md` plus `references/`.** The doctrine-surfaces
stage moved more than its brief listed: the codex and sizing detail of Section 4, the hierarchy
material of Section 5, the bookend long forms, and `references/authoring-detail.md`, which holds
the verbatim text behind the condensed Sections 2, 4, 5, 6, 7, 9 and 10. `SKILL.md` still carries
BLOCK-B and the skeleton the canonical plan template renders from; the other files are read on
demand (`bookend-stages.md`, `codex-implementers.md`, `grounding-protocols.md`,
`parallelization.md`, `sandbox.md`, `stage-sizing.md`, `verification-rules.md`).

## Frontend Design Skill Routing

UI work routes to the catalogued `loom-frontend-design` skill from three places. Its own
`triggers:` feed the prompt-submit hook; `CLAUDE.md.template` section 4-7 names it for UI or visual
work (the template is capped by `CLAUDE_MD_TEMPLATE_MAX_BYTES` in `tests_size.rs`, a budget with headroom); and `loom-plan-writer` Section 4 requires every stage with visual work to
declare it in `skills:` and carry a `UI WORK:` description line telling every agent, subagent and
reviewer to load it, with one design brief quoted into all worker and codex briefs. It is
catalogued, not core, so it costs nothing resident.

The skill is a core `SKILL.md` plus `references/`. `SKILL.md` is read in full and carries every
per-task rule: surface mode, the three-directions step, the design brief, composition, type, color,
atmosphere, craft, tells, states, motion, refinement passes and verification. The references hold
catalogs and snippets read on demand (`directions.md`, `surfaces.md`, `motion.md`,
`motion-recipes.md`, `css-toolbox.md`, `css-surfaces.md`, `review.md`), each under the 400-line
read-guard limit because the `SKILL.md` exemption does not cover them. The build embeds every file
under a `loom-*` skill directory, so a new reference needs no wiring;
`assets/tests/skill_references.rs` fails when `SKILL.md` names a reference that is not embedded or
an embedded reference goes unnamed.

## Component Architecture (loom/src/skills/)

Loads skill metadata from SKILL.md files across the two roots above, builds an inverted index of trigger keywords, and matches stage descriptions against it. Components: `types.rs` (`SkillMetadata`, `SkillMatch`), `matcher.rs` (keyword matching, phrase match = 2pts, word match = 1pt, threshold 2.0), `index.rs` (`SkillIndex`, `load_from_directory`, `match_skills`; `add_skill`/`parse_skill_file` are private, and a file that fails to parse or a duplicate name is reported on stderr once per process through `warn_once`), `index_catalog.rs` (the compiled-in core manifest via `include_str!` of `skills/core-skills.txt`, the two-root loader `load_with_catalog`, and `skill_invocation()` which renders the correct invocation form), `install_layout.rs` (reads the saved skill layout only). Embedded `assets::install::install_all` performs non-destructive asset placement during installation and self-update. Up to 5 skill recommendations are embedded in agent signals.

Map Module (`loom/src/map/`): automated codebase analysis that populates knowledge files. Detectors: project type, dependencies, entry points, structure, conventions, concerns. Features: `--deep` (3-level depth + concerns), `--focus` (filter entry points), `--overwrite`. CLI: `loom map`.

## Skill Catalog Install and Migration Hazards, and Deliberate Cuts

### Install and Migration Hazards

- **`cp -R "$dir/" dest/` copies the directory's CONTENTS on GNU coreutils but the DIRECTORY
  ITSELF on BSD/macOS `cp`** (`cp`'s own docs: a trailing `/` on the source copies contents on
  BSD). A glob like `"$src"/loom-*/` always yields a trailing slash, so this form passes every
  Linux test and silently splatters files into the destination root on macOS. Always write
  `cp -R "${dir%/}" dest/` instead. No shipped script copies skill directories today:
  `assets/install/placement.rs::install_skills` does it in Rust for all three clients.
- **Bare skill and agent names are user-owned.** `dev-install.sh` delegates to `install.sh`, so
  even local development installs must never derive `rust`, `software-engineer`, or another bare
  name from a `loom-*` entry and delete it as migration cleanup. Installation now replaces only
  Loom-prefixed destinations; legacy reference migration remains the explicit `loom repair`
  path. Behavior tests seed both bare and custom user entries and require them to survive.
- **Asset placement preserves user-owned skills.** `install_layout.rs` only reads the recorded
  layout; embedded `assets::install::install_all` places managed Loom assets individually during
  installation and self-update. It does not replace `~/.claude/skills` wholesale, so non-Loom
  skills remain in place.
- **`repair.rs`'s `LOOM_SKILL_NAMES` is NOT an install manifest**, despite reading like one. Its
  only two call sites are the legacy unprefixed-to-prefixed `settings.json` reference migration
  (checking for `Skill(<bare-name>` and rewriting to `Skill(loom-name`) — it never installs,
  lists, or locates skill directories. Read every call site of a name list before assuming what
  it is for.

### Deliberately Cut: Domain Triggers on the `loom-skills` Loader

The catalog split's brief asked for `loom-skills` (the entry point for catalogued skills) to carry
~20 domain triggers (`rust`, `python`, `docker`, ...) "so `skill-trigger.sh` keeps matching." This
was cut: `loom skill-index` already scans the catalog directory directly, so a catalogued skill
matches on ITS OWN triggers regardless. Keeping the domain triggers on `loom-skills` too meant the
loader competed with the very skills it points at, accumulating score across every keyword a
prompt touched while each real skill scored only on its own — observed live, a prompt touching
rust+terraform returned `/loom-skills` as the third suggestion, DISPLACING a real match.

### Dead Re-exports Are Invisible to Clippy in a Library Crate

`skills/mod.rs` re-exported 8 names but only 3 (`load_with_catalog`, `skill_invocation`,
`apply_install_layout`) had any external caller. `pub` items in a lib crate are never
dead-code-warned, so `cargo clippy` misses an unused re-export entirely — this class of debt needs
a deliberate sweep (`rg` each re-exported name for callers outside its own module), not a linter.

## Language Skills for the Adapter Set and `DetectedLanguage`

`loom-java`, `loom-kotlin`, `loom-scala`, `loom-csharp`, `loom-ruby`, `loom-php`, `loom-swift`, `loom-elixir`,
`loom-cpp` and `loom-dart` cover the test-runner language profiles; `loom-javascript` and `loom-c` complete the
set so every `DetectedLanguage` variant resolves to `skills/loom-<skill_name()>/` (pinned by
`language/tests.rs`). All are catalogued, none core: the catalog table in `skills/loom-skills/SKILL.md` has 66
rows, and `codex/skills/loom-skills/SKILL.md` and `agy/skills/loom-skills/SKILL.md` keep the same rows verbatim (a row
missing from one file hides the skill from that client; `assets/tests/agy.rs::every_loader_table_lists_exactly_the_catalogued_skills` fails). The core manifest stays at 10.

A project kind resolves to `loom-<kind>` directly (`skills/project.rs`), so a plain-JavaScript package gets
`loom-javascript`. `loom-c` has no adapter of its own: a C project with `CMakeLists.txt` is kind `cpp` and gets
`ctest`, and `.c` test files match no test-runner profile.

Each new `SKILL.md` ends with a `## Loom Test Runner Adapter` section naming the adapter `loom project detect` picks,
the single-test command (the D5 template line, verbatim) and how a contract author avoids the parser gaps listed in
`concerns/verification-v2-followups.md`: import new names inside the test body (unittest, rspec), describe contract
groups by string (rspec), use XCTest rather than Swift Testing (swift), avoid apostrophes and use unique names (dart),
register tests from the top-level `CMakeLists.txt` (cpp). `languages::skill_for(profile)` maps `go` to `loom-golang`,
`javascript` to `loom-typescript` and every other profile to `loom-<profile>`.

Two traps when reviewing skill text: a proof `rg` for a defect pattern also matches legitimate example commands in the
Tooling tables (scope it to the adapter section), and reviewers flagged correct library behaviour as defects
(see `mistakes/verification-v2-delivery.md`).

## Frontend Design Skill Source Priority

`loom-frontend-design` merges several published design skills: the upstream `frontend-design`
plugin skill and its vendor's other design guidance (the aesthetics cookbook prompts, the artifact
design guide), plus community skills (impeccable, taste-skill, ui-ux-pro-max, the interface
guidelines). Where two sources contradict, the operator decides the case; an edit that brings in
guidance from another source lists each disagreement with the upstream skill and asks before
resolving it. The skill text itself names no vendor.

## Open idea: skill load policy by model tier

Skill loading applies one policy to every model tier: the stage signal tells the session to load plan-declared and detected skills before editing (`loom/src/orchestrator/signals/format/skills.rs`). An idea held for later evaluation is to vary the rule by the session's model tier: cheaper tiers load a detected skill immediately, frontier tiers get the skill named with a one-line note to read it when they touch that kind of file. Evaluate with a paired comparison per tier (same plan, with and without the tiered rule) before adopting; the session model must be visible to the signal generator and the worker-brief hook for it to work.

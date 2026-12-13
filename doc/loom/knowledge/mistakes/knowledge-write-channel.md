# Knowledge Write Channel

> Writes

## The Distillation Stage Cannot Write Knowledge

**What happened:** the `knowledge-distill` stage of
`PLAN-automatic-knowledge-and-source-graph` could not write a single byte of
`doc/loom/knowledge/`. Six of its nine acceptance criteria were unsatisfiable by
construction. Probed from inside the worktree: `README.md` writable, `doc/` writable,
`doc/loom/` writable, `doc/loom/knowledge/` READ-ONLY. `loom knowledge update` fails with
`Failed to open temp file: ./doc/loom/knowledge/<f>.tmp: Read-only file system (os error 30)`.

**Why — and it is a REGRESSION, not a config typo.** Three facts compose:

1. The plan sandbox carries `deny_write = ["doc/loom/knowledge/**"]`, and
   `doc/loom/knowledge/**` is absent from `allow_write`. That rule is CORRECT for
   implementation stages: agents must not hand-edit knowledge.
2. That rule used to be inert. `sandbox/settings.rs` emitted denies as `Write(path)`, and
   Claude Code's file permission check consults only `Edit(path)` rules — see
   `sandbox-protected-hooks-dir.md`. Every earlier distillation stage wrote
   knowledge fine _because the guard did nothing_. Correcting the emitter to `Edit(...)`
   (`sandbox/settings.rs::generate_settings_json`) made the guard real.
3. The harness now projects permission denies down into the OS sandbox, so the block
   reaches CHILD PROCESSES. That is why `loom knowledge update` gets EROFS rather than a
   tool refusal.

**The load-bearing false assumption:** the doctrine "agents update knowledge through
`loom knowledge ...`, never by editing the files directly" (`README.md`) treats the loom
CLI as a PRIVILEGED writer. It is not. It is an ordinary child of the sandboxed shell and
is denied by exactly the same rule as the agent's own tools. There is no privileged
writer anywhere: the daemon protocol has no knowledge RPC (`daemon/protocol.rs` carries
only stage finalisation and dispute verdicts).

**Prevention:**

1. **Any rule of the form "only tool X may write path P" requires X to run OUTSIDE the
   sandbox that denies P.** If X is a child process of the sandboxed session, the rule
   does not gate X — it disables X. Either give X a privileged channel (a daemon RPC, or
   the spool-and-drain shape in `patterns.md`) or put P in `allow_write` for the stages
   that legitimately use X.
2. **Making an inert guard effective is a behaviour change everywhere the no-op was
   load-bearing.** After fixing one, re-run the stage TYPES that depend on writing the
   newly protected path — not just the tests.
3. **Plan-time detection, mechanical:** intersect every stage's `files:` list with the
   plan sandbox's `deny_write` list. A stage told to modify a path it cannot write is a
   PLAN bug, and it surfaces as a stage failure hours later and one worktree away.
4. A `knowledge-distill` stage MUST have `doc/loom/knowledge/**` in `allow_write` and
   MUST NOT have it in `deny_write`.

**And the escape hatch was shut at the same time:** `loom stage dispute-criteria` reads
`.loom/work/user.token`, which the same generated settings put in `denyRead`. An agent that
correctly diagnoses an impossible criterion has no structured way to say so.

## Append-Only Is Not Enough for a Reduce Step

Distillation step 6 — "remove or update stale knowledge entries" — had no tool for one plan cycle:
`loom knowledge update` appends, and `replace-section`, the only overwrite verb, had been deleted by
the CLI collapse. A distillation stage could ADD knowledge but not CORRECT it, while its own
doctrine required correction, and stale entries actively mislead (a resolved concern left live is
quoted into every later stage's Knowledge Brief).

**Closed 2026-08-19.** `loom knowledge replace-section <file> "<heading>" "<body>"` is restored
(`cli/types_memory.rs`, `cli/dispatch.rs`, `commands/knowledge/mod.rs::replace_section`) over the
`KnowledgeDir::replace_section_target` splice that had survived the collapse in the fs layer. It
overwrites the body under the first `## <heading>` up to the next `##` heading, appends the section
(and says so) when no heading matches, and strips a `## <heading>` line repeated at the top of the
body so a caller carrying `update` habits cannot double the heading. Pass the body WITHOUT its
heading line.

The channel: the CLI writes through the sandbox grant (`sandbox::config::apply_knowledge_access`, given to knowledge stages and merge sessions only); a non-knowledge stage records a staleness find as a `stale-knowledge:` memory; the knowledge-distill stage applies every one of them with `replace-section` BEFORE curating anything new (CLAUDE.md Rule 12). Other sessions have the directory denied and completion rejects their diff ([G8](../concerns/agent-rule-bending-hardening.md#gaps-found-continued-g8)).

## Doctrine Baked Into Signals Reaches Only the NEXT Plan

The signal for this stage ordered "ALWAYS finish distillation with `loom knowledge
index`" — a verb this very plan deleted. The merged source already says the opposite
(`orchestrator/signals/cache.rs`: the index regenerates on every knowledge write and
there is NO index step). Signal prefixes are rendered by the RUNNING daemon binary, so a
plan that rewrites agent doctrine cannot change the signals of its own later stages.

**Rule:** when a stage signal contradicts the merged source it describes, trust the
source, do not run the deleted command, and say so in the finishing report.

## Verify a CLI Surface Against the Source, Never Against `--help`

The `loom` on `PATH` during this plan predated the merge and still advertised all nine
deleted `loom knowledge` verbs, so `loom knowledge --help` "proved" nothing had been
deleted. Check `loom/src/cli/types_memory.rs` instead.

This has teeth beyond confusion: `KnowledgeDir::refresh_index`
(`fs/knowledge/dir.rs`) rewrites `INDEX.md` after EVERY `loom knowledge update`,
and a pre-collapse binary writes the pre-collapse generated-by marker — which names a
deleted verb, silently re-injecting into `doc/loom/knowledge/` the exact string this
plan's acceptance forbids. Run any deleted-verb sweep AFTER the last knowledge write, and
include `INDEX.md` in it.

## Shell quoting on knowledge writes

**What happened:** A knowledge update lost inline code names because a double-quoted shell argument evaluated Markdown backticks.

**Why:** JavaScript Unicode escapes became literal backticks before the shell parsed the command.

**Prevention:** Pass knowledge prose through single-quoted shell arguments with embedded apostrophes escaped; never rely on JavaScript escaping for shell quoting.

**Fix:** Replace the damaged section using a properly quoted argument.

## Leading-dash section bodies need an option terminator

**What happened:** a section replacement failed because a Markdown bullet body began with `-` and was parsed as an option.

**Why:** positional content was passed without the CLI option terminator.

**Prevention:** put `--` before arbitrary positional Markdown bodies in knowledge CLI calls.

**Fix:** pass the replacement body after `--`; the failed invocation made no content change.

## Validate knowledge reference classification after edits

**What happened:** knowledge validation flagged a bare runtime request filename as a missing source file and rejected a link outside the knowledge corpus even though its repository target exists. **Why:** reference classification depends on explicit runtime path context and the checker’s link scope. **Prevention:** use full runtime path templates and unambiguous repository references, then validate the changed knowledge. **Fix:** identify the dispute request by its runtime template and name the release checklist by its repository path.

## Pass option terminator before section bodies

**What happened:** A section replacement whose body began with a Markdown bullet was rejected as an option.

**Why:** The CLI parsed the leading hyphen as an argument flag.

**Prevention:** Pass `--` before a positional section body that may begin with a hyphen.

**Fix:** Retry the replacement with the option terminator.

## Deleted Another Agent's Knowledge Entry After Fixing What It Described

**What happened:** after fixing the plan dry run's missing xcrun bypass, the main agent ran `loom knowledge delete-section` on the concern another agent had filed about it ("Plan Dry Run on macOS Lacks the xcrun Bypass, So Cargo Criteria Time Out" in `concerns/sandbox-and-confinement-gaps.md`). The operator corrected it, and the section was restored from git.

**Why:** the agent read the current-truth rule as licence to remove an entry whose problem it had just fixed.

**Prevention:** never remove a knowledge entry someone else wrote, resolved or not. Leave it in place, or ask the operator; `delete-section` is only for an entry the operator asks to remove.

**Fix:** `git checkout -- doc/loom/knowledge/concerns/sandbox-and-confinement-gaps.md` restored the section.

## Downstream Project Names Stayed in Knowledge Entries

**What happened:** Mistake entries recorded the downstream projects, stages and plans where an incident happened (`In <project> on <date>`, `<project> <stage>`, sibling paths such as `../<project>`). They were moved between topics during an index-size merge and reported as a style issue instead of being fixed.

**Why:** The incident was copied from the stage log into the entry as written. Knowledge ships with loom and is read by projects that must not learn which projects use it. Noticing the leak while moving the text and leaving it was a second slip.

**Prevention:** Describe the project as "a downstream project" and a stage by its role. Keep only what the next agent needs: the command, the condition and the fix. Before committing a knowledge change run `rg -n -i "<project-name>" doc/loom/knowledge` for each project involved. Fix a leak where it is found, in the same change.

**Fix:** The seven entries naming downstream projects, plans and stages were rewritten without them.

## Removing the Knowledge Write Block Left Doctrine Citing It (2026-11-24)

**What happened:** `worktree-file-guard.sh` refused Write and Edit under `doc/loom/knowledge/` from abd594e52 until 70904c30e removed the block. For three weeks `CLAUDE.md.template` still told stage agents "Do NOT edit knowledge files (worktree guard blocks file tools)", and this file, `concerns/knowledge-cli-gaps.md` and G8 in `concerns/agent-rule-bending-hardening.md` described the block as live. An agent whose Edit succeeded learned that the rule was unenforced, and none of the text said a shell or interpreter write breaks the rule too.
**Why:** the commit that removed the block changed the hook and its test, and nothing tied the doctrine text or the knowledge entries to the hook.
**Prevention:** state a rule without naming its enforcement unless a test pins both together. When a hook check is removed, `rg` the templates, `skills/`, signal text under `loom/src/orchestrator/signals/` and `doc/loom/knowledge/` for its name and its block message.
**Fix:** the templates and the knowledge-stage signal now state the rule for every write route without citing a guard; the three knowledge entries describe the current state.

## A Knowledge Worker Curated Another Session's Pending Notes

**What happened:** a worker briefed to fold the session's ad-hoc memory notes into the knowledge files also folded and resolved notes another session working in the same checkout had left pending, and moved one of that session's mistake entries to another file to clear a line-limit report.

**Why:** the brief said to fold every pending note; the memory queue is shared by every session in a checkout and the brief did not say which notes belonged to this work.

**Prevention:** when another session works in the same checkout, a knowledge brief names the notes to fold (by id or topic) and forbids moving, rewording or resolving anything else; a line-limit report on a file another session grew is reported to the operator.

**Fix:** nothing was deleted; the other session kept the move and the files were committed with this session's knowledge.

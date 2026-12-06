# b1-hooks — hook root detection, remap line, hook tests, AGENTS template line (codex unit)

Repository: loom, an agent-orchestration CLI. Its shell hooks live in `loom-hooks/`. Loom's
documentation root was always `doc/` (`doc/plans/`, `doc/loom/knowledge/`); a project may now
use another first-level directory, such as `docs/`. Loom-spawned stage, merge, knowledge and
planner sessions export `LOOM_DOCS_ROOT=<name>`. Hooks also run in plain sessions without it.

## Files you own (write nothing else)

`loom-hooks/_bounded.sh`, `loom-hooks/knowledge-orient.sh`, `loom-hooks/user-prompt-context.sh`,
`loom-hooks/_read_discipline.sh`, `loom-hooks/post-tool-use.sh`,
`loom-hooks/plans-path-guard.sh`, `loom-hooks/tests/run-all.sh`,
`loom-hooks/tests/knowledge-orient-docs-root.sh` (new),
`loom-hooks/tests/read-guard-docs-root-exempt.sh` (new), `AGENTS.md.template`.

Do not edit `CLAUDE.md.template` (it sits one byte under its size ceiling and its
KNOWLEDGE-FIRST text is pinned byte for byte by a Rust test), `_common.sh`,
`_subagent-preamble.txt` or `spawn-guard.sh` (their `doc/` text is pinned
or shared by every project). Do not add a new hook library file: every hook file is registered
in `loom/src/fs/permissions/constants.rs` and counted by a Rust test.

## Tasks

1. **`_bounded.sh`: add `_loom_docs_root <dir>`.** `_bounded.sh` is already sourced (behind
   its `_LOOM_BOUNDED_LOADED` guard) by `knowledge-orient.sh`, `user-prompt-context.sh` and
   `_read_discipline.sh`, and sourcing it is cheap; `_common.sh` costs about 22 ms and is not
   used here. The function prints one directory name:
   - A name is safe when it matches the Rust `DocsRoot::parse` rule: 1-255 characters from
     `A-Z a-z 0-9 . _ -` only (test with `case $n in *[!A-Za-z0-9._-]*) unsafe;; esac`), not
     starting with `-`, not `.` or `..`, and not a reserved name compared case-insensitively:
     `.git`, `.loom`, `.worktrees`, `.claude`, `.codex`, `plans`, `product`, `loom` (match
     with bracket-class `case` patterns such as `.[Gg][Ii][Tt]`; Bash 3.2 has no `${n,,}`, and
     a `tr` subprocess costs more than these hooks may spend). Write this once as
     `_loom_docs_root_safe <name>` and use it for both checks below.
   - If `LOOM_DOCS_ROOT` is set and safe, print it.
   - Otherwise walk up from `<dir>` to the first ancestor containing `.git` (file or
     directory). In that directory, collect first-level entries `D` (including dot-names)
     whose name is safe where `D`, `D/loom` and
     `D/loom/knowledge` are directories and none of the three is a symlink
     (`[ -d x ] && [ ! -L x ]`).
   - Exactly one such entry: print it. None: if exactly one of `doc` and `docs` is a real
     directory (not a symlink), print it. Otherwise (several trees, both or neither of
     `doc` and `docs`, or no `.git` found) print `doc`.
   - Must run under macOS Bash 3.2: no `mapfile`, no associative arrays, no `${var,,}`, no
     `[[ -v ]]`. `shopt -s nullglob dotglob` only inside a subshell.
   - Also add `_loom_docs_remap_line <root>`: prints nothing for `doc`; otherwise exactly
     `Docs root: this project keeps loom's docs under <root>/. Read every doc/ path in loom skills, agents and CLAUDE.md as <root>/.`
     This must stay byte-identical to the Rust copy (`docs_root_remap_line` in
     `loom/src/fs/docs_root.rs`).
2. **`knowledge-orient.sh`.** Call `_loom_docs_root "$PWD"` once, before the walk-up loop that
   tests `$dir/doc/loom/knowledge/INDEX.md`, and test `$dir/$root/loom/knowledge/INDEX.md`
   instead. The emitted text names `<root>/loom/knowledge/`. When the root is not `doc`, append
   `_loom_docs_remap_line`'s output to the context.
3. **`user-prompt-context.sh`**: the `[[ -d "$dir/doc/loom/knowledge" ]]` test uses the root
   resolved once per invocation.
4. **`_read_discipline.sh`.** The `case` globs hardcode `*doc/loom/knowledge/*`,
   `*/doc/loom/knowledge/INDEX.md` and `*/doc/plans/*`. Compute the root once per invocation
   and use it: `case` patterns can expand a quoted variable, as in `*/"$root"/loom/knowledge/*)`.
   For a prefix strip, use the Bash 3.2 form `pre="/$root/loom/knowledge/"; rest=${path##*"$pre"}`.
   Keep the exemptions for `doc` working exactly as today.
5. **`post-tool-use.sh` and `plans-path-guard.sh`** gain
   `source "$(dirname "${BASH_SOURCE[0]}")/_bounded.sh"` (the line the other hooks use) and use
   the resolved root: the `"$wt"/doc/*` pattern in `post-tool-use.sh`, and the user-facing
   messages in `plans-path-guard.sh`. Its message heredoc is quoted (`<<'EOF'`); make it
   unquoted (`<<EOF`) so `$root` expands, and check the body has no other `$`, backtick or
   backslash that would now expand.
6. **Test runner.** `tests/run-all.sh` `run_job` runs each test under
   `env -u LOOM_HOOK_PATH -u LOOM_BIN -u LOOM_HOOK_CONTEXT ...`; add `-u LOOM_DOCS_ROOT` so a
   value in the caller's environment never leaks into a test. Add both new tests to the
   `run_test` list.
7. **New tests**, modelled on `loom-hooks/tests/knowledge-orient-emits.sh` and
   `read-guard-index-exempt.sh` (read both first). Each test creates its temp repo with
   `git init -q` (a test script may run git; you may not run git yourself) and unsets every
   `LOOM_*` variable it does not set.
   - `knowledge-orient-docs-root.sh`, four cases:
     1. a temp repo with `docs/loom/knowledge/INDEX.md` and no `doc/`: the SessionStart output
        names `docs/loom/knowledge/` and contains `Docs root:`;
     2. a temp repo with `doc/loom/knowledge/INDEX.md`: no `Docs root:` line;
     3. a temp repo with `docs/loom/knowledge/INDEX.md` and a `doc/` holding only
        `README.md`, run with `LOOM_DOCS_ROOT=docs`: names `docs/loom/knowledge/`;
     4. a temp repo with `doc/loom/knowledge/INDEX.md`, run with `LOOM_DOCS_ROOT='a*b'` and
        again with `LOOM_DOCS_ROOT=.GIT`: both ignore the unsafe value and name
        `doc/loom/knowledge/`.
   - `read-guard-docs-root-exempt.sh`: reading `docs/loom/knowledge/INDEX.md` in a `docs`
     repo is exempt, as `doc/loom/knowledge/INDEX.md` is in a `doc` repo.
8. **`AGENTS.md.template`.** Append one sentence to the paragraph under
   `## Navigate before reading` that ends "do not read the index for one.":
   `Paths here name the default docs root doc/; when a hook or your signal names another docs root, read doc/ as that root.`
   Add nothing else; a size-ceiling test guards the file.

## Rules

- No git commands yourself. Never touch `.loom/`.
- Verify:
  - `bash scripts/check-hook-syntax.sh` passes;
  - `bash loom-hooks/tests/run-all.sh` passes, and again with `LOOM_HOOK_TEST_BSD=1`;
  - `cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::` and `--lib assets::`
    pass (the hooks and templates are embedded with `include_str!`).
- Final message:
  - files changed;
  - any `doc/` literal you left in a hook and why.

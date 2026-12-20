# w6-session-denies: every Claude session loom configures denies the agy roots

Tier: sonnet (`loom-software-engineer`, effort high). You are a leaf worker: spawn no
subagents, run no git, touch only the files you own. Read doc/plans/briefs/agy-support/common.md
first (D3, D4 and section 4 S1 crate::agy::home), then the stage description's PUBLIC SURFACE
and INVARIANTS (the signal), then this brief. The frozen contract files
loom/src/agy/contract_tests.rs, loom/src/native_worker/boundary/agy_contract_tests.rs and
loom/tests/agy_cli_contracts.rs are read-only.

## Goal

The loom login (<loom user dir>/agy/home), every run's token copy (<loom user dir>/agy/runs)
and every lease (<loom user dir>/agy/leases) are files of the operator's user. Mode 0700 keeps
other users out but not a stage or planning session of the same user. Today the stage deny
list ends with the Codex credential (sandbox/settings/policy.rs mandatory_deny_read) and the
planning list adds the planning roots, project tokens and history (plan_session/sandbox/
reads.rs read_denies); neither covers the agy tree. After this worker, both session kinds deny
the default root <home>/.loom/agy and the effective root <loom user dir>/agy (they differ when
LOOM_HOME moves the loom user directory), in the OS sandbox (denyRead) and for the native file
tools (loom-hooks/credential-guard.sh reads the stage capsule's denyRead, rule (c); the
planning guard recomputes read_denies). loom ask refuses to attach a file under either root.
The agy boundary does not use these settings: the login stays usable by loom agy login and by
the boundary runs the daemon, the supervisor and the plan server start outside any session.

## Files you own

- loom/src/sandbox/settings/policy.rs, loom/src/sandbox/settings/policy/tests.rs
- loom/src/plan_session/sandbox/reads.rs, loom/src/plan_session/sandbox/tests_kinds_fixture.rs
- loom/src/plan_session/sandbox/mod.rs (one call in write_session_sandbox)
- loom/src/plan_session/guard/tests_reads.rs (added tests only)
- loom/src/orchestrator/terminal/launch/prepare/host.rs (one call before write_session_capsule)
- loom/src/commands/ask/payload.rs, loom/src/commands/ask/payload_tests.rs (added tests only)
- loom/tests/credential_guard_read_contracts.rs (added tests only)

Read-only: loom/src/agy/home.rs (w3 writes agy_root_of and ensure_agy_roots; build after it
exists), loom-hooks/credential-guard.sh (it needs no change: rule (c) expands `~/` entries
against HOME and `//` entries as absolute, and treats a wildcard-free entry as the directory
and everything under it).

## Tasks

1. policy.rs: pub(crate) const AGY_DEFAULT_ROOT_DENY: &str = "~/.loom/agy"; and
   pub(crate) fn agy_root_denies(home: Option<&Path>, loom_user_dir: Option<&Path>) ->
   Vec<String>: always AGY_DEFAULT_ROOT_DENY; then, when loom_user_dir is Some, the effective
   root e = canonical_or_lexical(crate::agy::home::agy_root_of(loom_user_dir)) rendered
   format!("/{}", e.display()) (the "//abs" form token_deny_paths uses), unless home is Some
   and canonical_or_lexical(home/.loom/agy) == e. canonical_or_lexical: canonicalize, falling
   back to the path as given (copy the three-line helper of plan_session/sandbox/reads.rs; do
   not make that one pub). Entries are plain directory paths, never globs: a denyRead glob
   expands to one mount per existing match at session start, while a plain directory is
   denied with everything created under it later.
   deny_read_patterns chains agy_root_denies(dirs::home_dir().as_deref(),
   crate::user_config::loom_user_dir().ok().as_deref()) after mandatory_deny_read().
   validate_emittable bails "the agy root <path> is not valid UTF-8; loom cannot deny it to
   sessions" when the effective root is not valid UTF-8 (never a lossy deny of the wrong path).
2. reads.rs read_denies: after the home_root push, push text(&canonical_or_lexical(&home.join(
   ".loom").join("agy")))?, then the effective root
   canonical_or_lexical(&planning_root.parent()?.join("agy")) (the planning root is
   <loom user dir>/plan, planning/runtime.rs runtime_paths_from; skip when it has no parent)
   when it differs. The guard calls read_denies, so the native-tool side follows.
3. Creating the roots: on Linux the OS sandbox denies only paths that exist when the session
   starts, so a session started before the first loom agy login would not cover a login made
   later. Call crate::agy::home::ensure_agy_roots before each session's settings are written:
   - prepare/host.rs: right before write_session_capsule(&CapsuleRequest { .. }),
     ensure_agy_roots(dirs::home_dir().as_deref(), crate::user_config::loom_user_dir().ok()
     .as_deref()); on Err, tracing::warn!(%error, "could not create the agy roots that sessions
     deny") and go on.
   - plan_session/sandbox/mod.rs write_session_sandbox: right after
     ensure_runtime_grants(inputs.runtime)?, ensure_agy_roots(Some(inputs.home),
     inputs.runtime.dir.parent().and_then(Path::parent)), warning the same way on Err.
   A failure never blocks a session: the native-tool guard covers the path whether or not it
   exists, and the OS deny covers it once it exists.
4. commands/ask/payload.rs is_sandbox_denied: also true when canonical starts with
   <home>/.loom/agy (home as given and canonicalized) or with
   canonical_or_lexical(agy_root_of(loom_user_dir)) for crate::user_config::loom_user_dir(),
   so loom ask never sends a token copy or a lease to a model.

## Tests you add or change

- policy/tests.rs: adds_mandatory_credentials_and_filters_parent_traversal installs
  crate::user_config::redirect_user_config(<tmp>/config.toml) (tmp canonicalized first) and
  expects the existing fifteen entries, then "~/.loom/agy", then "/" + <tmp>/agy; this is
  the only assertion edit in the stage's existing tests and the INTEGRITY line names it.
  agy_root_denies_cover_default_and_redirected: (Some(h), Some(h/.loom)) gives exactly
  ["~/.loom/agy"]; (Some(h), Some(r)) gives ["~/.loom/agy", "/" + r/agy]; (Some(h), Some(link))
  where link is a symlink to h/.loom gives exactly ["~/.loom/agy"]; (None, Some(r)) gives both.
  stage_settings_deny_the_agy_root: generate_settings_json(&config()) has "~/.loom/agy" in
  sandbox.filesystem.denyRead.
- tests_kinds_fixture.rs expected_read_denies: after home.join(".loom/plan") add
  home.join(".loom/agy") and rt.planning_root.parent().join("agy") (the fixture's planning root
  is not under its home, so both appear; read the fixture and confirm).
- plan_session/guard/tests_reads.rs: agy_login_and_sibling_runs_are_read_denied_for_every_kind
  (fake token text at <home>/.loom/agy/home/.gemini/antigravity-cli/antigravity-oauth-token and
  at <planning loom dir>/agy/runs/<valid invocation id>/.gemini/antigravity-cli/
  antigravity-oauth-token; a Read of each and a Grep rooted at <home>/.loom/agy are denied for
  every SessionKind; a Read of <home>/.loom/config.toml is not denied by these entries), in the
  pattern of credentials_are_read_denied_for_every_kind and
  redirected_runtime_denies_locks_and_searches_above_planning_root.
- plan_session/guard/tests_reads.rs (its fixture already calls write_session_sandbox):
  write_session_sandbox_creates_the_agy_roots: after write_session_sandbox over a fixture whose
  home holds .loom, <home>/.loom/agy exists with mode 0700; with no <home>/.loom, nothing is
  created under the home.
- loom/tests/credential_guard_read_contracts.rs: agy_roots_close_tokens_to_native_tools: a
  capsule whose denyRead is ["~/.loom/agy", "/" + <tmp>/redirect/agy] (the exact shapes
  agy_root_denies emits), HOME=<tmp>/home, a loom session (work set): a Read of
  <tmp>/home/.loom/agy/home/.gemini/antigravity-cli/antigravity-oauth-token, of
  <tmp>/redirect/agy/runs/<id>/.gemini/antigravity-cli/antigravity-oauth-token (a sibling
  run) and of <tmp>/redirect/agy/leases/<id>/owner are blocked with CREDENTIAL_BANNER; a Grep
  rooted at <tmp>/home/.loom/agy is blocked; a Read of <tmp>/home/.loom/config.toml is allowed.
  Use the file's Guard, write_capsule, read and search helpers.
- payload_tests.rs: sandbox_denied_covers_agy_roots: a file under home/.loom/agy/home and one
  under a redirected loom user dir's agy/runs (via redirect_user_config) are denied; a file
  under home/.loom is not.
Every test keeps HOME and LOOM_HOME in temporary directories and writes fake token text only.

## Checks

```bash
rustfmt --edition 2021 --check <each file you changed>
cargo build --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings
cargo test --manifest-path loom/Cargo.toml --lib plan_session::sandbox
cargo test --manifest-path loom/Cargo.toml --lib plan_session::guard
cargo test --manifest-path loom/Cargo.toml --lib commands::ask::payload
cargo test --manifest-path loom/Cargo.toml --test credential_guard_read_contracts
```

Write logs to "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/w6-<step>.log". A failure in a file you
do not own: stop and report it. Never run the full suite.

Record mistakes, decisions and surprises at once with loom memory note or loom memory decision;
never edit doc/loom/knowledge. Report: files changed, each check with its result, the exact
denyRead entries a stage and a planning session emit under a default and a redirected
LOOM_HOME, anything unresolved.

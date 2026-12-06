# w1-foundation — docs root resolver, `docs.root` key, `KnowledgeDir`, wrapper field

You are the foundation worker of stage `docs-root-core` (plan `doc/plans/PLAN-docs-root.md`).
Read the plan's **Decisions** section and the stage YAML's **PUBLIC SURFACE** first, by line
range. That surface is binding: the frozen contract tests call it exactly as written. You run
alone. w1b (cross-territory signatures) runs after you, then five workers in parallel, so
finish with `cargo check --manifest-path loom/Cargo.toml --all-targets` and
`cargo test --manifest-path loom/Cargo.toml --lib --no-run` clean.

## Files you own (write nothing else)

`loom/src/fs/docs_root.rs`, `loom/src/fs/docs_root/tests.rs`, `loom/src/fs/mod.rs`,
`loom/src/fs/knowledge/dir.rs`, `loom/src/fs/work_dir.rs`, `loom/src/user_config/docs.rs`,
`loom/src/user_config/mod.rs`, `loom/src/user_config/render.rs`, `loom/src/user_config/keys.rs`,
`loom/src/user_config/value.rs`, `loom/src/user_config/workspace.rs`,
`loom/src/user_config/tests.rs`, `loom/src/orchestrator/terminal/launch/wrapper/host_env.rs`,
`loom/src/orchestrator/terminal/launch/tests_wrapper_env.rs`,
`loom/src/orchestrator/terminal/launch/prepare/host.rs` (one line, step 5), and the callers of
`KnowledgeDir::new` listed in step 3.

The contract phase already wrote:

- `loom/src/fs/docs_root.rs`, holding only `#[cfg(test)] mod contract_tests;`, and
  `pub mod docs_root;` in `loom/src/fs/mod.rs`. Extend that flat file. Never create
  `fs/docs_root/mod.rs` or a second `mod docs_root` declaration.
- The frozen contract files `loom/src/fs/docs_root/contract_tests.rs`,
  `loom/src/user_config/docs_contract_tests.rs`,
  `loom/src/fs/knowledge/docs_root_contract_tests.rs` and
  `loom/src/orchestrator/terminal/launch/wrapper/docs_root_contract_tests.rs`, with their
  `#[cfg(test)] mod` lines. Never edit them. Make them pass.
- `loom/src/commands/status/web/config_api/docs_root_contract_tests.rs` (w2 makes it pass)
  and `loom/tests/docs_root_cli_contracts.rs` (w6). Leave them alone.

## Steps

1. **`loom/src/fs/docs_root.rs`**: implement the surface in the stage YAML and the Decisions
   rules verbatim.
   - The tree scan uses `std::fs::read_dir(repo_root)` and `symlink_metadata` on `D`, `D/loom`
     and `D/loom/knowledge`. Skip entries whose names are not UTF-8 or fail `DocsRoot::parse`.
   - Sort the conflicting names in the `Conflict` error so its message is stable.
   - `DocsRoot::parse` accepts 1-255 bytes of ASCII `A-Z a-z 0-9 . _ -` only, no leading `-`,
     not `.` or `..`, and no reserved name (`.git`, `.loom`, `.worktrees`, `.claude`,
     `.codex`, `plans`, `product`, `loom`) compared with `eq_ignore_ascii_case`. Consumers
     splice the name into globs, pathspecs and shell patterns unescaped, so nothing outside
     that charset may pass.
   - Unsafe destination: after any step picks the root, lstat `<r>`, `<r>/loom` and
     `<r>/loom/knowledge`; any that exists and is not a real directory (a symlink, a file)
     returns `DocsRootError::Unsafe { path }` (Display names the path and contains
     `not a real directory`). Contract `symlinked-chosen-root-is-refused` pins it; the
     existing `symlinked-root-is-not-a-tree` (a `docs` symlink, no preference, `doc` absent)
     still resolves to `doc` with source `Default`.
   - Adopted (exactly one of `doc`, `docs` as a real directory) applies only when the
     preference is `None`. `mismatch` is true only for source `Tree` with an explicit
     preference naming another root.
   - `docs_root_preference` reads the project tier with
     `crate::fs::work_dir::config_sections::read_config(&repo_root.join(".loom/work"))`
     (`fs/work_dir/config_sections.rs`). Table `[docs]`, key `root`; a missing file or table
     means unset. When `read_config` errors (the file is not valid TOML), log
     `tracing::warn!` and treat the tier as unset. Then read the user tier through
     `UserConfig::load()` and the getter you add. Run `DocsRoot::parse` on each tier's value;
     an invalid value is an error.
   - Also add `DocsRoot::knowledge_prefix() -> String` (`"<r>/loom/knowledge/"`),
     `names_knowledge_dir(path: &str) -> bool` and `docs_root_remap_line(root) ->
     Option<String>`, exactly as the PUBLIC SURFACE states them. The remap text must match
     the shell copy in `loom-hooks` byte for byte, so copy it from the plan.
   - Keep the file under 400 lines and each function under 50 lines. Put the unit tests in
     `docs_root/tests.rs` (`#[cfg(test)] mod tests;`). Cover the branches the contracts leave
     out:
     - `Preference` with an existing directory;
     - the fallback to a missing preference directory;
     - `mismatch` false when no preference is set;
     - an unparseable project `config.toml` treated as unset;
     - `names_knowledge_dir` on `docs/loom/knowledge/INDEX.md`, `/doc/loom/knowledge`,
       `./x/loom/knowledge/a`, and false for `a/b/loom/knowledge` and `../loom/knowledge`.
2. **`docs.root` key**: copy the shape of `user_config/pressure.rs` (`PressureSection`, `pressure_value_of`, `pressure_toml`).
   - Create `user_config/docs.rs` with `DocsSection { root: Option<String> }` (the raw string;
     `docs_root_preference` parses it), `parse`, the getter
     `pub fn docs_root(&self) -> Option<&str>`, `docs_value_of` and `docs_toml`.
   - Add the field to `UserConfig` and call the section parser from `parse_document`
     (`user_config/mod.rs`).
   - Add the `value_of` arm in `render.rs`. The test
     `value_of_has_an_arm_for_every_registered_key` fails without it. Add the section to
     `to_toml_string`.
   - Append a `KeySpec { name: "docs.root", section: "docs", field: "root", kind:
     ValueKind::String, help: "First-level directory holding loom plans, product docs and
     knowledge (default doc); an existing loom tree wins" }` at the END of `BASE_KEYS`, so the
     dashboard lists the `docs` section last (w2 updates the web test that lists sections).
   - Validation on every write path. `ConfigValue::parse`'s `ValueKind::String` arm
     (`user_config/value.rs`, `Ok(Self::Text(raw.to_owned()))`) has no name hook, and
     `ConfigValue::checked(self, kind, name)` serves the dashboard and `set_scoped_all`. Add
     one helper beside the `number_min` name hook that, for `name == "docs.root"`, runs
     `DocsRoot::parse` and returns its error; call it from the String arms of both `parse`
     (reached through `KeySpec::parse`, which passes the key's name; read `keys.rs`) and
     `checked`.
   - In `workspace.rs::resolve`, add `"docs"` to the `"models" | "plan"` arm. Check
     that `workspace_table("docs")` gives `docs`.
3. **`KnowledgeDir::new`** becomes `-> anyhow::Result<Self>` and resolves with
   `docs_root_for(project_root)`.
   - Production callers: `commands/knowledge/bootstrap/mod.rs`, `commands/knowledge/check.rs`,
     `commands/knowledge/mod.rs`, `context/retrieve.rs`, `fs/work_dir.rs`,
     `orchestrator/signals/retrieval.rs`,
     `plan/schema/validation/knowledge_recommendations.rs` and
     `plan/schema/validation/v2_lints/knowledge_check.rs`. Propagate with `?`. Where a caller
     is infallible, change it to return `Result` only if its own callers are in your files;
     otherwise use the error path the function already has (read it).
   - Test callers: `commands/knowledge/tests*.rs`, `commands/knowledge/bootstrap/tests.rs`,
     `fs/knowledge/tests*.rs`, `fs/knowledge/tests/index.rs` and
     `plan/schema/tests/knowledge_recommendations_tests.rs`. Append `.unwrap()` (or `?` in
     tests returning `Result`) and change nothing else; the stage declares these as expected
     integrity events.
   - Find them all with `rg -n 'KnowledgeDir::new' loom/src`. You own these call-site edits in
     other workers' territories because you finish before they start.
   - `WorkDir::initialize` (`fs/work_dir.rs`) creates the knowledge dir through the new
     fallible constructor.
4. **Bootstrap messages.** `commands/knowledge/bootstrap/mod.rs` prints two user-facing lines
   naming `doc/loom/knowledge` (around the `KnowledgeDir::new` call); make them name the
   resolved root. w4 edits this file after you for its other root parameters.
5. **Wrapper field.** `WrapperHostEnv` (`orchestrator/terminal/launch/wrapper/host_env.rs`,
   `Default`, every field `pub`) gains `pub docs_root: Option<String>`. `render` builds an
   array of `(name, Option<value>)` pairs and drops the `None` ones; add
   `("LOOM_DOCS_ROOT", self.docs_root.clone())` right after the `LOOM_SCRATCH_DIR` pair, so
   it is escaped like its neighbours and emitted only when `Some`. The two full struct
   literals without `..` gain `docs_root: None` and nothing else:
   `orchestrator/terminal/launch/tests_wrapper_env.rs::full_host_env` and
   `orchestrator/terminal/launch/prepare/host.rs::LaunchHost::wrapper_env`. Check with
   `rg -n 'WrapperHostEnv \{' loom/src`; the other literals end in `..Default::default()`.
   w5 later fills the field in `LaunchHost::wrapper_env`.

## Rules

- No placeholders, no `unwrap` in production code, no global cache (Decisions).
- `cargo fmt`, then `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D
  warnings` clean. Run `cargo test --manifest-path loom/Cargo.toml --lib fs::docs_root::`,
  `--lib fs::knowledge::`, `--lib user_config::` and
  `--lib orchestrator::terminal::launch::wrapper`. Never the full suite.
- If a file passes 400 lines or a function passes 50, split it. Never add a ledger row.
- Report:
  - files changed;
  - any infallible caller you could not make fallible, and what you did instead;
  - any `doc/` literal you saw outside your files.

  Record surprises with `loom memory note`.

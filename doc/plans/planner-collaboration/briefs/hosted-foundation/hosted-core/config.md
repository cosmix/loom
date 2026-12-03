# hosted-core / config — mode switch, settings, start-up check, hosted run, operator log

Read `../common.md` first. Section 01 "Starting a hosted planner", "What an operator configures"
and section 09 "The repository" and "Records and retention" are your contract.

## You own

Flags and `loom config`:

- `loom/src/cli/types_ops.rs` (`PlanServeArgs`), `loom/src/cli/types_config.rs` (`ConfigArgs`)
- `loom/src/commands/config/mod.rs`, `loom/src/commands/config/tests.rs`,
  `loom/src/commands/config/contract_tests.rs` (the non-interactive path)
- `loom/src/commands/config/tui/state/scope.rs` (only the enum swap below) and, only when a test
  under `loom/src/commands/config/tui/` fails because `KEYS` grew, that test file; name each
  such file in your report
- `loom/src/commands/status/web/config_api.rs` (only the enum swap below),
  `loom/src/commands/status/web/config_api/entries.rs` (the operator-key filter),
  `loom/src/commands/status/web/config_api/tests.rs` and
  `loom/src/commands/status/web/tests/config_api.rs` (their `KEYS`-driven checks read the
  filtered set, plus the new absence test)

Registry and tiers:

- `loom/src/user_config/keys.rs` (only `KEYS`: a `const` built from the base slice and
  `keys_hosted::HOSTED_KEYS`), `loom/src/user_config/keys_hosted.rs` (new: every hosted
  `KeySpec`), `loom/src/user_config/plan_hosted.rs` (new: the hosted values of the user file,
  defaults, raw tier reader), `loom/src/user_config/scoped.rs` (new: `ConfigScope`,
  `set_scoped`, `source_of`, `load_strict`)
- `loom/src/user_config/plan.rs` (`plan_value_of` and `plan_toml` hand hosted keys to
  `plan_hosted.rs`), `loom/src/user_config/parse.rs` (`get_string`),
  `loom/src/user_config/render.rs` (`value_of` dispatch), `loom/src/user_config/write.rs`
  (`set_in` removes the key when a `String` key is set to the empty string),
  `loom/src/user_config/workspace.rs` (one read accessor for a section's raw table),
  `loom/src/user_config/mod.rs` (module lines, the hosted parse call, `read_user_toml`)
- `loom/src/user_config/tests.rs`, `loom/src/user_config/tests/value.rs`,
  `loom/src/user_config/plan_keys_tests.rs`
- `loom/src/fs/work_dir/config_sections/plan_config.rs` and
  `loom/src/fs/work_dir/config_sections/plan_config/tests.rs`
- `loom/src/fs/locking.rs` (only `plan_lock_dir` becomes `pub(crate)`)

Hosted run, lock and log:

- `loom/src/plan_server/hosted/config.rs`, `hosted/config_tests.rs`, `hosted/check.rs`,
  `hosted/check_tests.rs`, `hosted/oplog.rs`, `hosted/run.rs` (new)
- `loom/src/plan_server/mod.rs` (the hosted branch of `run`, the host default, and
  `mode: launch::Mode::Solo` with the runtime paths in the two `Launch` literals,
  `start_with_routes` and `launch_command`, which the gate worker's new `Launch` fields break),
  `plan_server/lock.rs`, `plan_server/lock_tests.rs`, `plan_server/startup.rs`,
  `plan_server/startup_tests.rs`, `plan_server/lifecycle.rs`, `plan_server/lifecycle_tests.rs`
- `loom/src/plan_server/pressure/recover.rs` and `loom/src/plan_server/pressure/tests/duties.rs`
  (the one log line that carries a variable and no `: `; see "Operator log")

`hosted/mod.rs` and its `config_tests` and `check_tests` declarations come from the foundation
step; you never edit it.

## Flags

Add to `PlanServeArgs` (clap derive, keep the existing three fields and their help):
`--hosted` (bool), `--public-url <URL>`, `--provider <KIND>` (`pomerium`, `entra-app-proxy`,
`authelia`, `traefik-forward-auth`, `oauth2-proxy`), `--trusted-proxy <ADDR-OR-RANGE>` (repeatable,
`Vec<String>`), `--sign-out-url <URL>`. Every new flag `requires = "hosted"` so solo cannot take
one. `--host` keeps its solo default `127.0.0.1` in solo; in hosted mode an unset `--host` means
all interfaces: make `host` an `Option<IpAddr>` and resolve the solo default in the solo branch
(`args.host.unwrap_or(127.0.0.1)` where `launch_command` reads it; the solo behaviour and help
text stay the same). `--no-open` is accepted in hosted mode and has no effect.
`plan_server/mod.rs` is 347 lines: the hosted branch is one `if args.hosted` that calls
`hosted::run::run_hosted(args)`, and everything else lives in `hosted/run.rs`.

## Keys

Keys keep the `plan.*` names (registry section `plan`). The user file `~/.loom/config.toml`
holds them in table `[plan]`; the project file `.loom/work/config.toml` holds them in table
`[planning]`, because `user_config/workspace.rs::workspace_table` maps registry section `plan`
to `planning` (the project file's own `[plan]` table belongs to `loom init`). Write every text,
test and message with that split.

Layout:

- The new `KeySpec`s live in `user_config/keys_hosted.rs` as `pub const HOSTED_KEYS: &[KeySpec]`
  with `pub fn is_operator_key(spec: &KeySpec) -> bool`. `KEYS` stays a `const` slice (the TUI
  reads it in a `const fn`, so no `LazyLock`): derive `Clone, Copy` on `KeySpec` and build
  `KEYS` from the base slice and `HOSTED_KEYS` with a `const fn` that copies both into one
  array. `keys.rs` stays under 400 lines.
- Lists are comma-separated `ValueKind::String` values (no list kind is added). An empty
  `String` value means unset: every reader treats `""` as absent, `--print` renders
  `public_url = ""`, and `set_in` / `set_scoped` remove the key when a `String` key is set to
  `""` so its origin reads `default`.
- `plan_hosted.rs` holds the user file's hosted values as a map from key name to `ConfigValue`,
  filled by looping `HOSTED_KEYS` through `parse::get_bool`, `get_u32`, `get_enum` and the new
  `get_string`; one `fn hosted_default(name) -> ConfigValue` is the only place a default is
  written (`check()` reads defaults through `UserConfig::default().value_of(spec)`).
  `plan.rs` calls into it from `plan_value_of` and `plan_toml`, so `--list` and `--print` show
  every key.
- `PlanConfig` (`fs/work_dir/config_sections/plan_config.rs`, `deny_unknown_fields`) gains one
  field per hosted key, each typed `Option<toml::Value>`, so a `[planning]` table that holds
  them stays readable and a wrong-typed value never makes the section unreadable (the registry
  validates it). `toml::Value` has no `Eq`: drop `Eq` from the derive list. Its tests gain a case
  that a `[planning]` table holding every hosted key parses and that
  `unknown_key_rejects_the_section` still holds.
- The dashboard's config API leaves out every key for which `is_operator_key` is true: operator
  keys are set with `loom config` only. A test asserts `plan.trusted_proxies` is absent from the
  entries; the `KEYS`-driven checks in the two config API test files read the filtered set.

| Key | Kind | Default |
| --- | --- | --- |
| `plan.host`, `plan.port` | String (IP literal), Number (0-65535) | `""` (all interfaces); 7272 walking forward when unset, fixed when set |
| `plan.public_url` | String | `""` |
| `plan.provider` | Enum `none`, `pomerium`, `entra-app-proxy`, `authelia`, `traefik-forward-auth`, `oauth2-proxy` | `none` |
| `plan.identity` | Enum `assertion`, `headers` | `assertion` for pomerium, `headers` otherwise |
| `plan.assertion_header` | String | pomerium: `X-Pomerium-Jwt-Assertion` |
| `plan.key_source` | String (`https://...` or `file:<path>`) | pomerium: `<public URL>/.well-known/pomerium/jwks.json` |
| `plan.id_field`, `plan.name_field`, `plan.email_field`, `plan.avatar_field`, `plan.groups_field` | String | per kind, table below |
| `plan.trusted_proxies` | String list | `""` |
| `plan.sign_out_url` | String | per kind (section 01) |
| `plan.repository`, `plan.runtime_dir` | String path | start folder; solo's runtime directory |
| `plan.superowners` | String list (stable ids or emails) | `""` (the first person to sign in to a new planner becomes superowner, plan Decision 15) |
| `plan.version_pause_secs`, `plan.inbox_read_days`, `plan.claude_turns` | Number | 45, 30, 4 |
| `plan.web_fetch_mode` | Enum `ask`, `listed`, `always`, `never` | `ask` |
| `plan.web_fetch_hosts` | String list | `""` |
| `plan.summaries_auto` | Bool | `true` (the automatic summary rebuild switch in both modes, Decision 26; `HostedConfig.summaries_auto` when hosted) |

`plan.superowners` becomes `HostedConfig.superowners`: entries trimmed, empty entries dropped,
kept as typed (stage membership-and-roles matches them against ids and, ignoring case, emails;
ids only when `HostedConfig::email_identifies` is false, which this worker implements: false for
`entra-app-proxy`, plan Decision 30).

Field names per provider kind (claims for the assertion, headers otherwise):

| Kind | id | name | email | avatar | groups |
| --- | --- | --- | --- | --- | --- |
| pomerium (assertion) | `sub` | `name` | `email` | `picture` | `groups` |
| entra-app-proxy | `X-Entra-User-Id` | `X-Entra-User-Name` | `X-Entra-User-Email` | none | none |
| authelia | `Remote-User` | `Remote-Name` | `Remote-Email` | none | `Remote-Groups` |
| traefik-forward-auth | `X-Forwarded-User` | none | none | none | none |
| oauth2-proxy | `X-Forwarded-User` | `X-Forwarded-Preferred-Username` | `X-Forwarded-Email` | none | `X-Forwarded-Groups` |

Entra application proxy has no fixed header names: its header-based single sign-on sends the
headers the Entra administrator configures on the enterprise application, each mapped from a user
attribute. The names above are loom's documented defaults, which the operator enters in Entra
(`X-Entra-User-Id` from `user.objectid`, the stable identifier; `X-Entra-User-Name` from
`user.displayname`; `X-Entra-User-Email` from `user.mail`); `plan.id_field` and the other field
keys override them when the operator chose other names, and `plan.groups_field` names a groups
header when the operator sends one. Documented defaults keep the common deployment free of loom
configuration, and the object id is the attribute that never changes for a person. The README's
hosted section (knowledge-distill) gives the mapping and states, per plan Decision 30: the
trusted proxy is the connector's address and is required; every header loom reads must be
configured in Entra's header single sign-on, since one Entra does not set may come from the
client; a groups header is best sent as "Groups assigned to the application", and a person in
more than 150 to 200 groups gets no groups header at all and so loses every role held through a
group. `entra-app-proxy` uses trusted identity headers only: `plan.identity =
"assertion"` with it is a problem ("plan.identity: entra-app-proxy sends identity headers, not an
assertion").

Resolution order for each setting: the project file's `[planning]` key when
`.loom/work/config.toml` sets it, else the user file's `[plan]` key, else the flag, else the
default. A file wins over a flag, as section 01 says. `plan.repository` is read from the user
file only: the project file sits inside the repository it would locate, and `PlanServeArgs` has
no repository flag. The keys apply only in
hosted mode and solo ignores them, except `plan.web_fetch_mode` and `plan.web_fetch_hosts`,
which hold the fetch policy in both modes (plan Decision 19; stage hosted-operation moves solo
onto them), and `plan.summaries_auto`, which solo reads too (plan Decision 26): in the solo branch
of `plan_server/mod.rs::run`, before the launch, call `user_config::load_strict(&root, <its
KeySpec>)` and refuse to start with the error text on a bad value (the access worker's
`summaries::install` reads it again to apply it, and its solo route writes it). `plan.runtime_dir` is described under "Hosted run".

A checkout without `.loom/work` has an empty project tier: `check()` treats it as empty, and
hosted settings normally live in the user file.

## Scoped access (`user_config/scoped.rs`)

```rust
pub enum ConfigScope { User, Project }   // derives Clone, Copy, Debug, PartialEq, Eq
pub fn set_scoped(base: &Path, scope: ConfigScope, spec: &KeySpec, value: &ConfigValue)
    -> anyhow::Result<()>;                // set_scoped_all with one entry
pub fn set_scoped_all(base: &Path, scope: ConfigScope, entries: &[(&KeySpec, &ConfigValue)])
    -> anyhow::Result<()>;
pub fn source_of(base: &Path, spec: &KeySpec) -> Option<ConfigScope>;
pub fn load_strict(base: &Path, spec: &KeySpec) -> anyhow::Result<ConfigValue>;
```

`set_scoped_all` applies every entry to one in-memory document of the file `scope` names and
replaces the file once, atomically: write a temporary file in the same directory, then rename
it over the original (reuse `Workspace::write` or `user_config::set` when they already write
that way, applying all entries before the one write; otherwise add the temporary-file write in
`scoped.rs`). Any error (a key with no project tier, a read-only file, a failed rename) writes
nothing, so a caller saving several keys never leaves half of them on disk. Unit tests: two keys
written together; a read-only target leaves both old values; an entry with no project tier
fails before any write.

All four are re-exported from `user_config` (`user_config::load_strict` is a free function; the
existing `UserConfig::load_strict()` that loads the whole user file keeps its name).

`base` is the planner root (the git top level, `git::revision::toplevel(cwd)`), never the
current directory. `Project` goes through `Workspace::open(base)` and `Workspace::write`, and
fails with one line (`no .loom/work in this tree to write the project scope to`) when there is
no workspace or the key has no project tier (`workspace::backs`); `User` goes through the
existing `user_config::set`. `source_of` answers `Project` when the project file sets the key
(`Workspace::has_key`), else `User` when the user file sets it (origin `Set`), else `None`. The
path-based `write.rs::set_in(path, spec, value)` keeps its name and signature; `set_scoped`
reaches it only through `user_config::set`. `load_strict` returns the effective value of one key
(the project file's `[planning]` value when set, else the user file's `[plan]` value, else the
default), read from the raw tables through `read_tiers` and `ConfigValue::from_toml_value`; a
value that does not parse for its kind is an error naming the key and the file, never a fallback
to the default. Stage hosted-operation calls `set_scoped_all` and `source_of` for solo's fetch policy
writes and `load_strict` for its start-up read (`web_fetch::read_configured`).

Replace the two existing `Scope { User, Project }` enums (`commands/config/tui/state/scope.rs`
and `commands/status/web/config_api.rs`) with `pub(crate) use crate::user_config::ConfigScope
as Scope;`, leaving each file's `impl Scope` block in place (inherent impls may sit in any
module of the crate). When two methods collide or a derive the file needs is missing, keep that
file's own enum and say so in your report.

## `loom config` from the command line

Every operator-controlled setting is read and changed with `loom config` (plan Decision 3). Add
to `ConfigArgs` a `--project` flag (bool) that makes a write use the project's
`.loom/work/config.toml` through `set_scoped`, with `base` from `git::revision::toplevel(cwd)`;
outside a git repository, or without `.loom/work`, it fails with one clear line.

Reads (`-k`, `--list`, `--print`) resolve both files. `loom config -k plan.claude_turns` prints
the bare effective value, `6`, with nothing else on the line: scripts read it, and `loom/src/main.rs`
lists `config` among `MACHINE_PROTOCOL_COMMANDS`. The value is the project file's when it sets the
key, else the user file's, else the default. `--list` alone names where each value comes from, in
its origin column: `project: .loom/work/config.toml`, `user: ~/.loom/config.toml` or `default`.
`--print` merges the project tier per key through `Workspace::value_of`. Outside a git
repository the project tier is empty. Bare `loom config` still opens the editor, which already
sets both levels. The tests in `commands/config/tests.rs` that pin the bare `-k` output keep
passing; update the ones that pin `--list`'s origin column.
The contract `config-cli-project-scope` covers this.

## The up-front check (`hosted/check.rs`)

`pub fn check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>` is the one
pinned entry. It collects every problem before returning, one line each naming the flag or key.

It reads the raw TOML of both files and validates key by key through
`ConfigValue::from_toml_value`, so one call reports every problem; it never uses a loader that
stops at the first error or falls back to defaults. Add to `plan_hosted.rs`
`pub(crate) fn read_tiers(base: &Path) -> anyhow::Result<Tiers>` with
`Tiers { user: Option<toml::Value>, project: Option<toml::Value> }` (the `[plan]` table of the
user file through `read_user_toml`, the `[planning]` table of the project file through the
`workspace.rs` accessor; each `None` when the file or table is absent). A missing `.loom/work`
gives `project: None`. Problems reported:

- an unknown key. In the user file's `[plan]`: a key that is not a hosted or model `plan.*`
  registry field. In the project file's `[planning]`: a key for which `PlanConfig::from_section_toml`
  of a table holding only that key fails with an unknown-field error. Nothing else is judged
  unknown, so loom's other tables never raise a problem
- a value that does not parse for its key's kind; `plan.port` outside 0-65535;
  `plan.web_fetch_hosts` rejected by `FetchPolicy::validated`
- `--public-url` or `plan.public_url` not `http://` or `https://` with a host
- an unparseable trusted proxy
- Authelia without a sign-out URL; `entra-app-proxy` with `plan.identity = "assertion"`;
  `entra-app-proxy` with no trusted proxy ("plan.trusted_proxies: entra-app-proxy needs
  --trusted-proxy set to the connector's address", plan Decision 30); an
  assertion mode without a key source (pomerium with neither
  a key source nor a public URL)
- a key source that cannot be read or fetched (fetch it with the existing `reqwest` blocking
  client, 10 s timeout, through `KeyCache::load`, which the identity worker writes)
- a repository that is not a git checkout or is a loom stage worktree (reuse
  `root::resolve_project`); a repository inside `<runtime_dir>/plan`
- a runtime directory that cannot be created 0700 or written (create it, then create and remove
  a probe file)
- the save lock directory (`fs::locking::plan_lock_dir()`, a directory under `/tmp`) that cannot
  be created or written (create and remove a probe file in it); the README operator notes say
  `/tmp` must be writable

`run_hosted` prints each line on stderr as `error: <line>` and exits non-zero (an `anyhow` error
whose message joins the lines) before binding. Tests drive `check` with a `TempDir` repository and
assert every listed problem appears in one call.

## Hosted run (`hosted/run.rs`)

`pub fn run_hosted(args: &PlanServeArgs) -> Result<()>`, called from `plan_server::run` when
`--hosted` is set, before anything else. Order: `check`; create the runtime directory; acquire
the lock (`lock::acquire`; a held lock prints `startup::already_running_lines` on stderr and
returns `AlreadyRunning`, as solo does); `launch::start_hosted(config, runtime, ownership,
read_only)`; `install_stop_handler`; publish the lock record; emit `OpEvent::Start` (with `records_reset` and `records_backup` from
the opened store's `Records::reset_parts()` and `Records::backup()`); serve with
`serve_until_stopped`. The gate worker pins and writes `start_hosted`:

```rust
pub(crate) fn start_hosted(config: Arc<HostedConfig>, runtime: RuntimePaths,
    ownership: Arc<lock::Ownership>, read_only: CheckReadOnly) -> Result<RunningServer>;
```

You pass `Box::new(ReadOnly::detect)` as `read_only`. Never call `browser::open`; never print a tokenized
URL. Keep each function under 50 lines (one helper per step). Stage hosted-operation later adds
the prerequisite warnings to this file.

`plan.runtime_dir` names a directory that stands in for the loom user directory: the runtime
paths are `planning::runtime::runtime_paths_under(<dir>, root)`, so the runtime directory is
`<dir>/plan/<project key>`; unset, use `server_runtime_paths(root)` as solo does.
`records.sqlite` and its `.old` copies sit in that directory and so fall under the planning
sessions' read denial of `<dir>/plan` (`plan_session/sandbox/reads.rs` denies the parent of the
runtime directory). `plan_session/hook_cli.rs` derives the same layout, so the owner watch works.
A test starts a hosted server with a runtime directory outside the user directory and finds
`<dir>/plan/<key>/records.sqlite`.

`Start` carries the bound address in `listen`. Then one `Warning` each for: no provider (exact
text of section 01 "Hosting without a sign-in provider"), headers mode without trusted proxies
(exact text of section 01 "Sign-in providers"). After `start_hosted`, read `Records::of(&ctx)`:
when `reset_parts()` is non-empty, emit one `OpEvent::Note` naming the part names and
`backup()`'s path.

## Lock (`lock.rs`, `startup.rs`)

`Ownership::publish(url: &str, token: Option<&str>)` (and `ServerLock::publish` under it).
Hosted publishes the public URL when pinned, else `http://<bound address>`, and no token; solo
keeps publishing a token. `startup::already_running_lines` prints, for a record that has a URL
and no token, the pid line and `It is a hosted planner serving <url>.`; a record with neither
keeps `It is still starting; run loom plan again in a moment.`; a record with both keeps the
tokenized `Open` line. A second planner (solo or hosted) on the project exits 1, as two solo
planners do. Update `lock_tests.rs` and `startup_tests.rs`.

## Operator log (`oplog.rs`, `lifecycle.rs`)

`emit` writes `{"ts":"<RFC 3339 UTC>",<event fields>}` with `serde_json`, one line, flushes, and
ignores write errors (as `lifecycle::line` does).

The enum alone does not keep document or chat text out of `Note { message }`, so the lifecycle
lines are filtered. Add `lifecycle::set_hosted()` (an `AtomicBool`, called by `run_hosted`) and
`pub fn hosted_note(text: &str) -> OpEvent`, which returns `OpEvent::Note` holding only the text
before the first `": "` (the whole text when it has none). In hosted mode `lifecycle::line` and
`lifecycle::print_lines` emit `hosted_note(..)` through `oplog::emit` and print nothing else.

Read every call site and rewrite any line whose variable part (a chat name, a path, an error)
comes before the first `": "`, or that has a variable and no `": "`. The call sites are the
qualified `lifecycle::line(..)` and `print_lines(..)` calls, the files that import `line`
(`rg -n 'lifecycle::\{[^}]*line|lifecycle::line' loom/src`), and `begin(lifecycle::line)` in
`plan_server/mod.rs`. The lines in the tree start with a constant label before their first
`": "`, with one exception: `plan_server/pressure/recover.rs` (`pressure run on {plan} was
interrupted when the last server stopped`). Rewrite it to `pressure run: interrupted when the
last server stopped: {plan}` and update `pressure/tests/duties.rs`. A contract checks that
`hosted_note("summary engine failed: <sentinel>")` carries no sentinel; add a unit test that
`hosted_note` of a line with no colon returns it whole.

## Test constructor

`#[cfg(test)] pub fn HostedConfig::for_tests(repository: PathBuf) -> HostedConfig`: headers mode,
oauth2-proxy field names, trusted proxy `127.0.0.1/32`, listen `127.0.0.1:0` with `port_fixed`,
`runtime_dir: None`, every other setting at its default. Under `cfg(test)` the loom user
directory is a per-process `TempDir` (`planning/runtime.rs::test_loom_user_dir`), so nothing
reaches the real one. The gate worker and the contracts use it; write it first.

## Tests and isolation

In-crate tests isolate the user file with `user_config::redirect_user_config(<TempDir>/config.toml)`
(per-thread; `LOOM_HOME` is ignored under `cfg(test)`, so these tests need no `#[serial]`).
Only the binary harness uses `LOOM_HOME`. Unit tests beside your code cover each key's parse and
default, the empty-string rule, and `set_scoped` / `source_of` / `load_strict` against a
`TempDir` repository with and without `.loom/work` (`load_strict` of a wrong-typed
`web_fetch_mode` is an error naming the key).

## Contracts this worker's code must pass

`config-cli-project-scope`, `hosted-file-setting-beats-flag`,
`hosted-project-file-beats-user-file`, `hosted-check-reports-every-problem`,
`entra-app-proxy-defaults` and `operator-note-keeps-no-detail` (see the plan), which cover these
cases:

- project `[planning] trusted_proxies = "10.1.0.0/16"` beats user `[plan] trusted_proxies =
  "10.0.0.0/8"` beats flag `192.168.1.1`
- a flag is used when no file sets the key
- two bad values in one file give two problem lines

Run, one filter per command: `cargo test --lib commands::status::web::config_api`,
`cargo test --lib user_config::`, `cargo test --lib commands::config::`,
`cargo test --lib plan_server::hosted::`, `cargo test --lib plan_server::lock`,
`cargo test --lib plan_server::startup`, `cargo test --lib plan_server::lifecycle` and
`cargo test --lib plan_server::pressure::`.

## Report

The final `PlanServeArgs` and `HostedConfig` signatures, the two `Scope` enum swaps (done or
kept, with the reason), every log line you rewrote, every TUI test file you touched, and any key
whose default you could not take from this brief.

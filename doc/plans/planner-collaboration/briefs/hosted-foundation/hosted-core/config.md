# hosted-core / config — mode switch, settings, start-up check, operator log

Read `../common.md` first. Section 01 "Starting a hosted planner", "What an operator configures"
and section 09 "The repository" and "Records and retention" are your contract.

## You own

- `loom/src/cli/types_ops.rs` (`PlanServeArgs`)
- `loom/src/cli/types_config.rs` (`ConfigArgs`), `loom/src/commands/config/mod.rs`,
  `loom/src/commands/config/tests.rs`, `loom/src/commands/config/contract_tests.rs` (the
  non-interactive `loom config` path; the editor under `commands/config/tui/` is not yours)
- `loom/src/user_config/keys.rs`, `loom/src/user_config/plan.rs`,
  `loom/src/user_config/plan_hosted.rs` (new), `loom/src/user_config/workspace.rs`,
  `loom/src/user_config/mod.rs` (only the `mod plan_hosted;` line and the parse call)
- `loom/src/plan_server/hosted/config.rs`, `hosted/config_tests.rs`, `hosted/check.rs`,
  `hosted/check_tests.rs`, `hosted/oplog.rs`
- `loom/src/plan_server/mod.rs` (the `run` branch for hosted mode), `loom/src/plan_server/lock.rs`,
  `loom/src/plan_server/startup.rs`, `loom/src/plan_server/root.rs`, `loom/src/planning/runtime.rs`

## Flags

Add to `PlanServeArgs` (clap derive, keep the existing three fields and their help):
`--hosted` (bool), `--public-url <URL>`, `--provider <KIND>` (`pomerium`, `authelia`,
`traefik-forward-auth`, `oauth2-proxy`), `--trusted-proxy <ADDR-OR-RANGE>` (repeatable,
`Vec<String>`), `--sign-out-url <URL>`. Every new flag `requires = "hosted"` so solo cannot take
one. `--host` keeps its solo default `127.0.0.1` in solo; in hosted mode an unset `--host` means
all interfaces: make `host` an `Option<IpAddr>` and resolve the solo default in the solo branch
(the solo behaviour and help text stay the same). `--no-open` is accepted in hosted mode and
changes nothing.

## Keys

Add one `KeySpec` per setting to `KEYS` (section `plan`), with getters on `UserConfig` in the new
`user_config/plan_hosted.rs` so `plan.rs` stays under 400 lines. Lists are comma-separated
`ValueKind::String` values (no list kind is added).

| Key | Kind | Default |
| --- | --- | --- |
| `plan.host`, `plan.port` | String (IP literal), Number | all interfaces; 7272 walking forward |
| `plan.public_url` | String | none |
| `plan.provider` | Enum `none`, `pomerium`, `authelia`, `traefik-forward-auth`, `oauth2-proxy` | `none` |
| `plan.identity` | Enum `assertion`, `headers` | `assertion` for pomerium, `headers` otherwise |
| `plan.assertion_header` | String | pomerium: `X-Pomerium-Jwt-Assertion` |
| `plan.key_source` | String (`https://...` or `file:<path>`) | pomerium: `<public URL>/.well-known/pomerium/jwks.json` |
| `plan.id_field`, `plan.name_field`, `plan.email_field`, `plan.avatar_field`, `plan.groups_field` | String | per kind, table below |
| `plan.trusted_proxies` | String list | none |
| `plan.sign_out_url` | String | per kind (section 01) |
| `plan.repository`, `plan.runtime_dir` | String path | start folder; solo's runtime directory |
| `plan.feature_creators`, `plan.default_owner` | String | none |
| `plan.orphan_days`, `plan.version_pause_secs`, `plan.inbox_read_days`, `plan.claude_turns` | Number | 90, 45, 30, 4 |
| `plan.web_fetch_mode` | Enum `ask`, `listed`, `always`, `never` | `ask` |
| `plan.web_fetch_hosts` | String list | none |

Field names per provider kind (claims for the assertion, headers otherwise):

| Kind | id | name | email | avatar | groups |
| --- | --- | --- | --- | --- | --- |
| pomerium (assertion) | `sub` | `name` | `email` | `picture` | `groups` |
| authelia | `Remote-User` | `Remote-Name` | `Remote-Email` | — | `Remote-Groups` |
| traefik-forward-auth | `X-Forwarded-User` | — | — | — | — |
| oauth2-proxy | `X-Forwarded-User` | `X-Forwarded-Preferred-Username` | `X-Forwarded-Email` | — | `X-Forwarded-Groups` |

Resolution order for each setting: the project's `.loom/work/config.toml` `[plan]` key when that
file sets it, else `~/.loom/config.toml` (`LOOM_HOME` honoured through
`user_config::config_path`), else the flag, else the default. The file wins over a flag, as
section 01 says. Read the project file through `user_config::workspace` (extend its overlay so
`[plan]` keys override key by key, the way `[pressure]` and `[models]` already do). These keys
apply only in hosted mode and solo ignores them, except `plan.web_fetch_mode` and
`plan.web_fetch_hosts`, which hold the fetch policy in both modes (plan Decision 19; the
hosted-operation stage moves solo onto them).

## `loom config` from the command line

Every operator-controlled setting is read and changed with `loom config` (plan Decision 3). The
editor already edits both files; the command line reads and writes only `~/.loom/config.toml`
today. Add to `ConfigArgs` a `--project` flag (a bool) that makes a read or write use the
project's `.loom/work/config.toml` (found from the current directory the way
`user_config::workspace` finds it; a clear error outside a loom project). Reads without
`--project` (`-k`, `--list`, `--print`) resolve both files and name where each value comes from,
for example `plan.claude_turns = 6  (project: .loom/work/config.toml)`, or `(default)`. The editor
and the dashboard's configuration dialog already set both levels; leave them as they are. Back both with
`user_config::{ConfigScope::{User, Project}, set_in(scope, key, value), source_of(key)}`, pinned in
the plan's public surface; the hosted-operation stage calls them for solo's fetch policy writes.
Bare `loom config` still opens the editor. The contract `config-cli-project-scope` covers this.

## The up-front check (`hosted/check.rs`)

`pub fn check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>` collects
every problem before returning, one line each naming the flag or key, for: an unknown key under
`[plan]` in either file (compare against `KEYS`), a value that does not parse, `--public-url` or
`plan.public_url` not `http://` or `https://` with a host, an unparseable trusted proxy, Authelia
without a sign-out URL, an assertion mode without a key source (pomerium with neither a key source
nor a public URL), a key source that cannot be read or fetched (fetch it with the existing
`reqwest` blocking client, 10 s timeout, through `KeyCache::load`, which the identity worker
writes), a repository that is not a git checkout or is a loom stage worktree (reuse
`root::resolve_project`), and a runtime directory that cannot be created 0700 or written (create
it, then create and remove a probe file). `run` prints each line on stderr as
`error: <line>` and exits non-zero (an `anyhow` error whose message joins the lines) before
binding. A test drives `check` with a `TempDir` repository and asserts every listed problem
appears in one call.

## Hosted `run`

`plan_server::run` branches on `args.hosted` before anything else. The hosted branch: `check`,
then the runtime directory (from `plan.runtime_dir` when set, else `server_runtime_paths`; extend
`planning/runtime.rs` with `server_runtime_paths_in(dir, root)` so the planning session sandbox's
read denial follows the directory actually used — grep `deny` in `plan_session/sandbox/` and
confirm it is computed from `RuntimePaths`, recording in loom memory what you find), the lock, the
stop handler, then `launch::start_owned` with a `Mode::Hosted(Arc<HostedConfig>)` (the gate worker
adds `Mode` to `launch.rs`; call `launch::start_hosted(config, runtime)` with that signature).
Never call `browser::open`; never print a tokenized URL. Print start lines through `oplog::emit`:
`Start`, then one `Warning` each for: no provider (exact text of section 01 "Hosting without a
sign-in provider"), headers mode without trusted proxies (exact text of section 01 "Sign-in
providers"). The bound port goes into `Start.listen`.

## Lock (`lock.rs`)

The hosted lock record carries `url` = the public URL when pinned, else `None`, and no token. A
second planner (solo or hosted) on the project prints the existing "already running" line naming
the running pid and that URL, and exits 1, as two solo planners do. Add `mode: Option<String>`
(`"hosted"`) to `LockRecord` with `skip_serializing_if`, and name the mode in the line.

## Operator log (`oplog.rs`)

`emit` writes `{"ts":"<RFC 3339 UTC>",<event fields>}` with `serde_json`, one line, flushes, and
ignores write errors (as `lifecycle::line` does). It holds no document or chat text by
construction: only the enum's fields. In hosted mode `lifecycle::line` must route to
`emit(&OpEvent::Note { message })`: add `lifecycle::set_hosted()` (an `AtomicBool`) called by the
hosted branch, so every existing line keeps one format on stdout.

## Test constructor

`#[cfg(test)] pub fn HostedConfig::for_tests(repository: PathBuf) -> HostedConfig`: headers mode,
oauth2-proxy field names, trusted proxy `127.0.0.1/32`, listen `127.0.0.1:0` with `port_fixed`,
every other setting at its default. The gate worker and the contracts use it; write it first.

## Contracts this worker's code must pass

`config-cli-project-scope`, `hosted-file-setting-beats-flag` and
`hosted-check-reports-every-problem` (see the plan). Unit
tests beside your code cover each key's parse and default.

## Report

The final `PlanServeArgs` and `HostedConfig` signatures, the sandbox finding, and any key whose
default you could not take from this brief.

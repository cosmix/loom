//! Static shell text for `build_wrapper_script`: the environment allowlist, the
//! PID capture and the sign-in hand-over, which a planning session's script
//! shares.

use super::WrapperSpec;
use crate::process::sign_in::{SignInEnv, SESSION_KEY_ENV, SIGN_IN_ENV_NAMES};
use crate::process::AGENT_SESSION_ENV_NAMES;

/// The bash fragments that hand the sign-in variables of the script's own
/// environment to the claude it execs. No value is in an argument list or a
/// file, and no process the script starts inherits one. A here-string would put
/// the values in a temporary file under old bash versions, hence the pipe.
pub(crate) struct SignInShell {
    /// Moves the variables out of the environment. It must come before the
    /// script starts any other process.
    pub(crate) capture: String,
    /// The words before the claude command, after `env -i` and its assignments.
    /// Every step is an `exec`, so the PID stays the script's.
    pub(crate) relay: &'static str,
    /// The redirection the relay reads, after the claude command. It must come
    /// after a redirection that starts a process, or that process inherits the
    /// pipe.
    pub(crate) pipe: &'static str,
}

/// `printf` over an empty array still writes one NUL, hence the emptiness test.
/// Claude also gets the `PWD` and `SHLVL` this shell exports on its own.
const SIGN_IN_RELAY: &str = r#""$BASH" --norc --noprofile -c 'while IFS= read -r -d "" p <&9; do [ -n "$p" ] && export "$p"; done; unset p; exec 9<&-; exec "$@"' loom-sign-in"#;

const SIGN_IN_PIPE: &str = r#"9< <(printf '%s\0' "${_loom_sign_in[@]}")"#;

/// Every sign-in variable leaves the environment, so no process the script
/// starts inherits one. Claude gets those `given` names, and always
/// [`SESSION_KEY_ENV`], under which a caller may hand the script a key: a shell
/// startup file or a tmux configuration that exports another name adds nothing.
pub(super) fn sign_in_shell(given: &SignInEnv) -> SignInShell {
    let mut taken = vec![SESSION_KEY_ENV];
    let mut fallback = String::new();
    for (name, _) in given.session_pairs() {
        if name == SESSION_KEY_ENV {
            fallback = key_fallback();
        } else {
            taken.push(name);
        }
    }
    let taken = taken.join(" ");
    let all = SIGN_IN_ENV_NAMES.join(" ");
    let capture = format!(
        r#"# Take the sign-in variables out of the environment: claude gets those this
# session was given, and no other process started here gets any.
_loom_sign_in=()
{fallback}for _loom_name in {taken}; do
    _loom_value="${{!_loom_name}}"
    if [ -n "$_loom_value" ]; then
        _loom_sign_in+=("$_loom_name=$_loom_value")
    fi
done
unset {all} {SESSION_KEY_ENV} _loom_value

"#
    );
    SignInShell {
        capture,
        relay: SIGN_IN_RELAY,
        pipe: SIGN_IN_PIPE,
    }
}

/// For a script rerun by hand, where the key is under its usual name only.
fn key_fallback() -> String {
    format!(
        r#"# A key under its usual name, as in a rerun by hand, goes on under the name
# that raises no question in claude.
if [ -z "${{{SESSION_KEY_ENV}:-}}" ]; then
    {SESSION_KEY_ENV}="${{ANTHROPIC_API_KEY:-}}"
fi
"#
    )
}

impl WrapperSpec<'_> {
    /// The fragments that hand the sign-in variables to claude, for the other
    /// script that execs it (`plan_session::launch::script`).
    pub(crate) fn sign_in_shell(given: &SignInEnv) -> SignInShell {
        sign_in_shell(given)
    }
}

/// The end of the exec line: the relay that exports the sign-in variables, the
/// claude command, and its redirections. Their order matters: see
/// [`SignInShell::pipe`].
pub(super) fn claude_exec(sign_in: &SignInShell, claude_cmd: &str, stderr_log: &str) -> String {
    let SignInShell { relay, pipe, .. } = sign_in;
    format!(
        r#"{relay} \
    {claude_cmd} 2> >(exec env -i "${{_loom_env[@]}}" tee -a {stderr_log}) {pipe}"#
    )
}

/// Rebuilds the child environment from a minimal host allowlist rather than
/// inheriting it, so ambient credentials and token-shaped variables never
/// reach a stage session. The sign-in variables are the one exception: they
/// reach claude, and claude alone, through [`sign_in_shell`], because a value
/// in this list would be an argument of `env`. The forwarded names are generated
/// from [`AGENT_SESSION_ENV_NAMES`], so this list and the host-side environment the
/// auth probe runs under cannot drift; HOME and PATH are written separately.
///
/// TERMINFO/TERMINFO_DIRS travel alongside TERM, together with HOME (already
/// forwarded, which covers `~/.terminfo`) — the standard ncurses resolution
/// inputs. TERM only names the terminal; these say where its capability
/// database lives, and forwarding the name without the database forwards
/// half a contract: any terminal whose terminfo entry is not bundled into
/// the system database (kitty is the observed instance) leaves the stage
/// agent's inherited TERM with nowhere to resolve.
/// USER and LOGNAME name the operator and are not credentials. On macOS the
/// `claude` CLI finds its Keychain login by `$USER`, so a session without it
/// starts "Not logged in".
/// SCCACHE_DIR/SCCACHE_CACHE_SIZE forward an operator's own sccache cache config.
/// RUSTC_WRAPPER is deliberately absent here — `sccache_env` decides it instead,
/// using the session's sandbox verdict this allowlist has no access to.
pub(super) fn env_allowlist() -> String {
    let names = AGENT_SESSION_ENV_NAMES.join(" ");
    format!(
        r#"# Reconstruct the stage environment from a minimal host allowlist. In
# particular, ambient credentials and token-shaped variables are not inherited;
# only the sign-in variables taken above reach claude.
_loom_env=(
    "HOME=${{HOME:-}}"
    "PATH=${{PATH:-/usr/bin:/bin}}"
)
for _loom_name in {names}; do
    _loom_value="${{!_loom_name}}"
    if [ -n "$_loom_value" ]; then
        _loom_env+=("$_loom_name=$_loom_value")
    fi
done
"#
    )
}

/// Records the PID and, best-effort on Linux, the process start-time on line 2
/// so liveness probes can detect PID reuse. `exec` preserves both, so they
/// identify the claude process after it replaces this shell.
pub(super) fn pid_capture(pid_file: &str, owner: &str) -> String {
    format!(
        r#"# Write our PID, then (best-effort, Linux) the process start-time on
# line 2 so liveness probes can detect PID reuse. exec preserves the PID and
# start-time, so these identify the claude process after exec replaces us.
_loom_start=
if [ -r "/proc/$$/stat" ]; then
    # Field 22 of /proc/<pid>/stat is starttime. The comm field (2) is wrapped
    # in parens and may contain spaces, so strip through the last ')' first.
    _loom_stat=$(cat "/proc/$$/stat" 2>/dev/null)
    _loom_after=${{_loom_stat##*) }}
    _loom_start=$(echo "$_loom_after" | awk '{{print $20}}')
fi
_loom_pid_tmp={pid_file}.tmp-$$
{{ printf '%s\n%s\n%s\n' "$$" "$_loom_start" {owner}; }} > "$_loom_pid_tmp"
mv -f "$_loom_pid_tmp" {pid_file}
"#
    )
}

/// Upper clamp applied to `CLAUDE_CODE_AUTO_COMPACT_WINDOW` before export.
/// The installed binary re-clamps to `[1, 1_000_000]` and then again to the
/// model's own context window, so only this upper bound needs applying here
/// — no lower clamp is required.
const AUTO_COMPACT_WINDOW_MAX_TOKENS: u32 = 1_000_000;

/// `CLAUDE_CODE_AUTO_COMPACT_WINDOW` is 1.5x the session's resolved context
/// ceiling, clamped to [`AUTO_COMPACT_WINDOW_MAX_TOKENS`].
///
/// Intended ordering for a session that never hands off on its own: the
/// harness's own context-budget hook instruction fires at 1.0x the ceiling,
/// the daemon's kill at 1.25x, and this Claude Code compaction trigger at
/// 1.5x — effectively unreachable in practice, with `pre-compact.sh`'s
/// block-then-allow hook as the true last resort.
fn auto_compact_window_tokens(context_ceiling_tokens: u32) -> u32 {
    let scaled = (u64::from(context_ceiling_tokens) * 3) / 2;
    scaled.min(u64::from(AUTO_COMPACT_WINDOW_MAX_TOKENS)) as u32
}

/// The three shell-quoted `exec env` assignments that bound and observe a
/// session's resource usage, rendered together as one block. Split out of
/// `build_wrapper_script` purely to keep that function under the line-count
/// cap, the way `kind_env` and `cd_section` already factor out other parts
/// of that same script.
///
/// BASH_MAX_TIMEOUT_MS: lets a foregrounded `loom subagents watch --timeout
/// 3600` run to completion inside a session without the harness's own
/// Bash-call timeout cutting it off first.
///
/// BASH_MAX_OUTPUT_LENGTH: truncates a bare `git show`, an unpiped `rg`, or
/// a `cat` of a large file at the PROCESS boundary rather than letting it
/// enter the session's context whole. The installed Claude Code binary's
/// resolver for this env var takes (name, env, default=30000, cap=150000)
/// with NO LOWER CLAMP, so 12000 is honored as given — the default is
/// 30000, never 150,000.
///
/// CLAUDE_CODE_AUTO_COMPACT_WINDOW: see `auto_compact_window_tokens`.
pub(super) fn resource_limit_env(context_ceiling_tokens: u32) -> String {
    let auto_compact_window = auto_compact_window_tokens(context_ceiling_tokens);
    format!(
        r#"    "BASH_MAX_TIMEOUT_MS=3600000" \
    "BASH_MAX_OUTPUT_LENGTH=12000" \
    "CLAUDE_CODE_AUTO_COMPACT_WINDOW={auto_compact_window}" \
"#
    )
}

/// Rendered above the exec line.
pub(super) const EXEC_COMMENT: &str = r#"# Loom stages record knowledge through `loom memory` / `loom knowledge`; Claude
# Code auto-memory writes to a location invisible to orchestration, so disable
# it at the process boundary rather than by instruction alone.
#
# claude renders its TUI on stdout and prints refusals/fatal errors on
# stderr; teeing only stderr keeps the pane's TTY intact while preserving
# claude's last words after the pane is gone. The tee runs under its own
# `exec env -i "${_loom_env[@]}"` — the process substitution forks before the
# `exec env -i` below runs, so without it tee, or a shell waiting for it, would
# keep this script's full environment for the whole session, readable from
# /proc/<pid>/environ.
#
# The sign-in variables go through a pipe on descriptor 9 and are exported by a
# shell that then execs claude: an `env` argument would show them to every
# process on the host. stderr is redirected first so that tee has no descriptor 9.
# Replace this process with claude under only the explicit stage contract.
"#;

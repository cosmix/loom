# Claude Quota Poller

> Claude quota poller: expired-token 401s, backoff after refresh, stale lock files

## Claude Quota Poller Gaps

Open items in `loom/src/quota/` for a future plan. See [usage-evidence](../architecture/usage-evidence.md) for how the poller works.

### Expired token surfaces as HTTP 401

`credentials::account` returns `.claudeAiOauth.accessToken` without reading `expiresAt`. Loom does not refresh the token (rotating the refresh token would break Claude Code's own login); Claude Code refreshes it lazily, only when it next needs one. Between expiry and that refresh, every poll gets a 401, the web and TUI footers show `HTTP 401`, and `shared::apply_error` doubles the account interval to `MAX_BACKOFF` (900 s).

Proposed: when `expiresAt` is past, skip the request and record a typed "token expired, waiting for Claude Code to refresh" state instead of a failure, without growing the backoff. Treat a 401 the same way.

### A refreshed token waits out the old token's backoff

`project_account` sets the daemon's `next_due` from the old key's `next_poll_at`. A token refreshed mid-backoff is not polled until that deadline, up to 15 minutes later, though its key has no state yet. Proposed: re-read the token key on a short tick and poll at once when it changes.

### Lock files of retired tokens are never pruned

`shared::prune_stale` removes other keys' `claude-*.json` after a day but keeps every `claude-<key>.lock`, so that a process holding or waiting on the lock keeps its inode. Each token rotation leaves one lock behind in `~/.loom/quota/`, and the directory grows without bound (85 files after a few weeks). Proposed: remove another key's lock after taking a non-blocking exclusive `flock` on it (a held lock is skipped), or move to one lock file per account instead of per token.

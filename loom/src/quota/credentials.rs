//! Claude.ai OAuth token lookup for the quota poller.
//!
//! The token is read into memory here and nowhere else: it is passed to
//! exactly one HTTP request by [`super::claude::fetch`] and must never be
//! logged, cached, or included in an error message.

use anyhow::{anyhow, Result};
use std::io::Read;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// Wall-clock bound on the macOS Keychain lookup.
const KEYCHAIN_DEADLINE: Duration = Duration::from_secs(5);

/// Cached credential files are never trusted past this size.
const MAX_CREDENTIALS_FILE_BYTES: u64 = 64 * 1024;

/// Pure builder for the macOS Keychain lookup argv, asserted directly by the
/// exactness test below so the real command can never drift from what is
/// tested. `-w` is required here because this lookup needs the stored secret,
/// not just proof the entry exists.
pub fn keychain_argv() -> (&'static str, [&'static str; 4]) {
    (
        "security",
        [
            "find-generic-password",
            "-s",
            "Claude Code-credentials",
            "-w",
        ],
    )
}

pub struct Account {
    pub token: String,
    pub plan: Option<String>,
    pub expires_at: Option<i64>,
}

impl Account {
    pub fn is_expired(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|expiry| expiry <= now)
    }
}

/// Resolve a claude.ai OAuth access token and plan from the same credential source.
///
/// On macOS, tries the Keychain first, then falls back (on every OS) to
/// `~/.claude/.credentials.json`. Returns a generic error if no usable token is found.
pub fn account(home: &Path) -> Result<Account> {
    resolve_account(home, keychain_raw)
}

fn resolve_account(home: &Path, keychain: impl FnOnce() -> Option<String>) -> Result<Account> {
    let raw = if cfg!(target_os = "macos") {
        keychain()
            .filter(|raw| extract_access_token(raw).is_some())
            .or_else(|| file_raw(home))
    } else {
        file_raw(home)
    }
    .ok_or_else(|| anyhow!("no claude.ai login"))?;
    let token = extract_access_token(&raw).ok_or_else(|| anyhow!("no claude.ai login"))?;
    let expires_at = serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|value| {
            let expiry = value.get("claudeAiOauth")?.get("expiresAt")?;
            expiry.as_i64().or_else(|| {
                let number = expiry.as_f64()?;
                (number >= i64::MIN as f64 && number < -(i64::MIN as f64)).then_some(number as i64)
            })
        })
        .map(super::model::normalize_epoch);
    Ok(Account {
        token,
        plan: extract_plan(&raw),
        expires_at,
    })
}

/// The subscription's current offering name. Credentials still record the
/// former Max 20x tier as `subscriptionType: "max"` and tell it apart only
/// by `rateLimitTier`, so that tier is reported as `ultra`, its current name.
fn extract_plan(raw: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let oauth = value.get("claudeAiOauth")?;
    let plan = oauth
        .get("subscriptionType")?
        .as_str()
        .filter(|plan| !plan.trim().is_empty())?;
    let tier = oauth.get("rateLimitTier").and_then(|tier| tier.as_str());
    if plan == "max" && tier.is_some_and(|tier| tier.ends_with("_max_20x")) {
        return Some("ultra".into());
    }
    Some(crate::context::untrusted::inline_safe(plan))
}

fn keychain_raw() -> Option<String> {
    let (program, args) = keychain_argv();
    let mut command = Command::new(program);
    command.args(args);
    let output = crate::process::run_bounded(&mut command, KEYCHAIN_DEADLINE)
        .ok()?
        .completed()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8(output.stdout).ok()?;
    Some(stdout)
}

fn file_raw(home: &Path) -> Option<String> {
    let path = home.join(".claude/.credentials.json");
    let file = std::fs::File::open(path).ok()?;
    let mut body = String::new();
    file.take(MAX_CREDENTIALS_FILE_BYTES)
        .read_to_string(&mut body)
        .ok()?;
    Some(body)
}

fn extract_access_token(raw: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let token = value.get("claudeAiOauth")?.get("accessToken")?.as_str()?;
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

#[cfg(test)]
#[path = "credentials_tests.rs"]
mod tests;

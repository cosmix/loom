//! `loom hook agy <event>`: agy's SessionStart and PreInvocation, answered by
//! the scripts Codex runs on SessionStart and UserPromptSubmit.
//!
//! agy's payload and answer differ from Claude's, so this reads agy's, hands
//! the installed scripts the payload they expect, and puts what they would add
//! to a session into one `injectSteps` object. Every failure is silence and
//! exit 0.

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{json, Value};

use crate::hooks::guard::entry::{inject, read_event, working_dir};
use crate::process::run_bounded;

/// One script's wall-clock bound. The scripts run side by side, and the
/// registration (`fs/permissions/agy_hooks.rs`) allows 30 s.
const SCRIPT_DEADLINE: Duration = Duration::from_secs(8);

/// The most the injected message holds, the ceiling
/// `user-prompt-context.sh` puts on its own output.
const MAX_TEXT_BYTES: usize = 16 * 1024;

/// The agy events loom answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum AgyHookEvent {
    /// Once, when a conversation starts.
    SessionStart,
    /// Before every model call; only the first of a user turn is answered.
    PreInvocation,
}

impl AgyHookEvent {
    /// The installed scripts answering this event, with their arguments.
    fn scripts(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            AgyHookEvent::SessionStart => &[("knowledge-orient.sh", &[])],
            // The brief leads: loom records it as delivered when it prints
            // it, so the skill text is what gives way at the size cap.
            AgyHookEvent::PreInvocation => &[
                ("user-prompt-context.sh", &[]),
                ("skill-trigger.sh", &["--agy"]),
            ],
        }
    }
}

/// Answer `event` for the payload on stdin. Never fails: agy would only log it.
pub fn run(event: AgyHookEvent) -> anyhow::Result<()> {
    // A stage session reads its signal, and a native worker gets no context.
    let set = |key| std::env::var_os(key).is_some_and(|value| !value.is_empty());
    if set("LOOM_STAGE_ID") || set("LOOM_CODEX_FORWARD") {
        return Ok(());
    }
    let Ok(paths) = crate::assets::install::default_paths() else {
        return Ok(());
    };
    let hooks_dir = crate::fs::permissions::agy_hooks_dir(&paths.gemini_dir);
    let answer = read_event(std::io::stdin()).and_then(|sent| answer(event, &sent, &hooks_dir));
    if let Some(answer) = answer {
        let _ = writeln!(std::io::stdout().lock(), "{answer}");
    }
    Ok(())
}

/// The `injectSteps` answer to the payload `sent`, or `None` for silence.
fn answer(event: AgyHookEvent, sent: &Value, hooks_dir: &Path) -> Option<String> {
    let (payload, cwd) = claude_payload(event, sent)?;
    let texts = run_scripts(event, payload.to_string().as_bytes(), hooks_dir, &cwd);
    joined(texts).map(|text| inject(&text))
}

/// The payload the scripts read, and the directory they run in.
fn claude_payload(event: AgyHookEvent, sent: &Value) -> Option<(Value, PathBuf)> {
    let cwd = PathBuf::from(working_dir(sent)?);
    if !cwd.is_absolute() || !cwd.is_dir() {
        return None;
    }
    let mut payload = json!({"session_id": sent["conversationId"], "cwd": cwd});
    match event {
        AgyHookEvent::SessionStart => {
            payload["hook_event_name"] = json!("SessionStart");
            payload["source"] = json!("startup");
        }
        AgyHookEvent::PreInvocation => {
            if sent["invocationNum"].as_u64() != Some(0) {
                return None;
            }
            let prompt = sent["lastUserInput"].as_str().filter(|p| !p.is_empty())?;
            payload["hook_event_name"] = json!("UserPromptSubmit");
            payload["prompt"] = json!(prompt);
        }
    }
    Some((payload, cwd))
}

/// What each of the event's scripts adds, in the order listed.
fn run_scripts(event: AgyHookEvent, payload: &[u8], hooks_dir: &Path, cwd: &Path) -> Vec<String> {
    std::thread::scope(|scope| {
        let running: Vec<_> = event
            .scripts()
            .iter()
            .map(|(script, args)| {
                let path = hooks_dir.join(script);
                scope.spawn(move || run_script(&path, args, payload, cwd))
            })
            .collect();
        running
            .into_iter()
            .filter_map(|handle| handle.join().ok().flatten())
            .collect()
    })
}

/// The `additionalContext` one script prints, within the deadline.
fn run_script(path: &Path, args: &[&str], payload: &[u8], cwd: &Path) -> Option<String> {
    let mut stdin = tempfile::tempfile().ok()?;
    stdin.write_all(payload).ok()?;
    stdin.rewind().ok()?;
    let mut command = Command::new(path);
    command
        .args(args)
        .current_dir(cwd)
        .env("PWD", cwd)
        .stdin(Stdio::from(stdin));
    // agy need not have loom on its PATH; the scripts call this binary back.
    if std::env::var_os("LOOM_BIN").is_none() {
        command.env("LOOM_BIN", std::env::current_exe().ok()?);
    }
    let output = run_bounded(&mut command, SCRIPT_DEADLINE)
        .ok()?
        .completed()?;
    if !output.status.success() {
        return None;
    }
    additional_context(&output.stdout)
}

fn additional_context(stdout: &[u8]) -> Option<String> {
    let printed: Value = serde_json::from_slice(stdout).ok()?;
    printed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// `texts` as one message of at most `MAX_TEXT_BYTES`, each whole or left out.
fn joined(texts: Vec<String>) -> Option<String> {
    let mut message = String::new();
    for text in texts {
        let gap = if message.is_empty() { "" } else { "\n\n" };
        if message.len() + gap.len() + text.len() <= MAX_TEXT_BYTES {
            message.push_str(gap);
            message.push_str(&text);
        }
    }
    (!message.is_empty()).then_some(message)
}

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;

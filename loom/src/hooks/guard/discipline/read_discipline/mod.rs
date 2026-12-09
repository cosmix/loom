//! Shared read advice, deny-once checks and ledger recording for Bash reads.

mod paths;
mod sibling;
#[cfg(test)]
mod tests;

use std::fs;
use std::io::{self, BufRead, BufReader};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;

use super::super::context::{Ancestry, Context};
use super::super::session_ledger::{self, MAX_ROWS};
use super::super::verdict::{Block, Verdict};
use super::progress::{bash_quote, shell_space};
pub(super) use paths::resolve;

const LINE_LIMIT: usize = 400;
static OUTLINE_ROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[[:space:]]+L[0-9]+-L[0-9]+[[:space:]]|^\.\.\. [0-9]+ more headings$")
        .expect("valid outline row pattern")
});

pub(super) enum ReadKind {
    Full,
    Range(String),
}

pub(super) fn check(ctx: &Context, path: &str, kind: &ReadKind) -> Verdict {
    let Some(file) = resolve(ctx, path).filter(|file| file.is_file()) else {
        return Verdict::Allow;
    };
    let (label, lines, full) = match kind {
        ReadKind::Full => {
            let count = if paths::skip_extension(path) {
                0
            } else {
                line_count(&file).unwrap_or(0)
            };
            ("full", count.to_string(), count)
        }
        ReadKind::Range(range) => ("range", range.clone(), 0),
    };

    let ledger = session_ledger::ledger_file(ctx, "reads");
    let verdict = if paths::is_skill(ctx, path) || paths::is_index(path) {
        Verdict::Allow
    } else if paths::is_tier1(path) {
        Verdict::Warn(format!(
            "{path} is a tier-1 knowledge summary - pull the specific question instead: loom knowledge context --query \"...\""
        ))
    } else {
        let rule1 = full > LINE_LIMIT && !paths::gate_exempt(ctx, path, &file);
        let verdict = if rule1 {
            deny_once(ctx, path, &file, full)
        } else {
            Verdict::Allow
        };
        if matches!(verdict, Verdict::Block(_)) {
            return verdict;
        }
        // Rule 1's warning wins over the sibling one, so its outline would be wasted.
        let sibling_outline = || if rule1 { None } else { outline(ctx, path) };
        match sibling::request(path, &file, full, &ledger, sibling_outline) {
            Some(message) if !rule1 => Verdict::Warn(message),
            _ => verdict,
        }
    };
    session_ledger::append(&ledger, &[path, label, &lines]);
    verdict
}

pub(super) fn deny_enabled(ctx: &Context) -> bool {
    setting_is(ctx, "deny_enabled", "true")
}

fn setting_is(ctx: &Context, key: &str, value: &str) -> bool {
    let Some(path) = ctx
        .var("LOOM_WORK_DIR")
        .and_then(|work| resolve(ctx, &work))
    else {
        return false;
    };
    let config = path.join("config.toml");
    let Ok(file) = fs::File::open(config) else {
        return false;
    };
    let mut in_hooks = false;
    for row in BufReader::new(file).split(b'\n').map_while(Result::ok) {
        let line = String::from_utf8_lossy(&row);
        let line = line.trim_matches(shell_space);
        if line.starts_with('[') {
            in_hooks = line == "[hooks]";
        } else if in_hooks
            && line.split_once('=').is_some_and(|(k, v)| {
                k.trim_end_matches(shell_space) == key && v.trim_start_matches(shell_space) == value
            })
        {
            return true;
        }
    }
    false
}

fn gate_live(ctx: &Context) -> bool {
    ctx.var("LOOM_STAGE_ID").is_some()
        && ctx.var("LOOM_MAIN_AGENT_PID").is_some()
        && ctx.main_agent_ancestry() == Ancestry::Yes
        && !setting_is(ctx, "read_gate", "false")
}

fn deny_once(ctx: &Context, path: &str, file: &Path, lines: usize) -> Verdict {
    let absolute = gate_live(ctx).then(|| paths::absolute(file)).flatten();
    let ledger = session_ledger::ledger_file(ctx, "read-denials");
    if absolute
        .as_ref()
        .is_some_and(|key| session_ledger::count(&ledger, key) > 0)
    {
        return Verdict::Allow;
    }
    let Some(rows) = outline(ctx, path) else {
        let quoted = bash_quote(path);
        return Verdict::Warn(format!(
            "{path} is {lines} lines and no outline is available - find the part you need with `rg -n '<pattern>' {quoted}`, then read that range with offset/limit."
        ));
    };
    let message = format!(
        "{path} is {lines} lines. Outline: {rows}\nRead the ranges you need with offset/limit."
    );
    if absolute.is_some_and(|key| record_denial(&ledger, &key)) {
        Verdict::Block(
            Block::under(
                "read-discipline",
                "first-read",
                format!(
                " ⛔ BLOCKED: {message}\nRepeating this read is allowed if you need the whole file."
            ),
            )
            .with_tool("Bash")
            .with_subject(path),
        )
    } else {
        Verdict::Warn(message)
    }
}

fn record_denial(ledger: &Path, key: &str) -> bool {
    // Appending at capacity could evict an earlier denial and deny that path twice.
    if line_count(ledger).unwrap_or(0) >= MAX_ROWS {
        return false;
    }
    session_ledger::append(ledger, &[key]);
    session_ledger::count(ledger, key) > 0
}

fn outline(ctx: &Context, path: &str) -> Option<String> {
    let mut command = ctx
        .var("LOOM_BIN")
        .filter(|bin| Path::new(bin).is_absolute())
        .and_then(|bin| ctx.command_for(&bin))
        .or_else(|| ctx.command_for("loom"))?;
    if let Some(dir) = ctx.process_dir() {
        command.current_dir(dir);
    }
    command
        .args(["map", "--outline", path])
        .env("LOOM_HOOK_CONTEXT", "1");
    discard_outline_stderr(&mut command).ok()?;
    let output = crate::process::run_bounded(&mut command, Duration::from_secs(2))
        .ok()?
        .completed()?;
    let output = String::from_utf8_lossy(&output.stdout);
    let rows = output
        .split('\n')
        .filter(|line| OUTLINE_ROW.is_match(line))
        .collect::<Vec<_>>();
    (!rows.is_empty()).then(|| rows.join("\n"))
}

fn discard_outline_stderr(command: &mut Command) -> io::Result<()> {
    let sink = fs::File::options().write(true).open("/dev/null")?;
    // The bounded runner sets up its capture pipes before this callback.
    // SAFETY: the command owns the open descriptor and dup2 is async-signal-safe.
    unsafe {
        command.pre_exec(move || {
            if libc::dup2(sink.as_raw_fd(), libc::STDERR_FILENO) == -1 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        });
    }
    Ok(())
}

/// Count newlines like `wc -l`, including in non-UTF-8 files.
fn line_count(path: &Path) -> Option<usize> {
    if !path.is_file() {
        return None;
    }
    let mut reader = BufReader::new(fs::File::open(path).ok()?);
    let mut count = 0;
    loop {
        let bytes = reader.fill_buf().ok()?;
        if bytes.is_empty() {
            return Some(count);
        }
        count += bytes.iter().filter(|&&byte| byte == b'\n').count();
        let size = bytes.len();
        reader.consume(size);
    }
}

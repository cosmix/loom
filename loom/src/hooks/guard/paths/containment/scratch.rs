use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;
use crate::parser::shell_lex::Parsed;

const SCRATCH_VAR: &str = "LOOM_SCRATCH_DIR";
pub(super) const BRACED_SCRATCH: &str = "${LOOM_SCRATCH_DIR}";
const BARE_SCRATCH: &str = "$LOOM_SCRATCH_DIR";

pub(in crate::hooks::guard::paths) fn strip_scratch_prefix(word: &str) -> Option<&str> {
    word.strip_prefix(BARE_SCRATCH)
        .or_else(|| word.strip_prefix(BRACED_SCRATCH))
}

pub(super) fn scratch_root(ctx: &Context<'_>) -> Option<PathBuf> {
    let value = ctx.var(SCRATCH_VAR)?;
    let dir = Path::new(value.trim_end_matches('/'));
    if !dir.is_absolute() {
        return None;
    }
    let metadata = fs::symlink_metadata(dir).ok()?;
    // SAFETY: geteuid takes no arguments and returns the process's effective uid.
    let uid = unsafe { libc::geteuid() };
    if !metadata.is_dir() || metadata.uid() != uid {
        return None;
    }
    let physical = dir.canonicalize().ok()?;
    (physical != Path::new("/")).then_some(physical)
}

pub(super) fn expansion_allowed(parsed: &Parsed) -> bool {
    !parsed.literal_dollar
        && parsed.commands.iter().all(|command| {
            let redirects = command.redirects.iter().filter_map(|r| r.target.as_ref());
            !matches!(command.program(), Some("eval" | "source" | "."))
                && command.words.iter().chain(redirects).all(|word| {
                    let value = word.value.as_str();
                    !matches!(
                        value,
                        "env"
                            | "declare"
                            | "typeset"
                            | "export"
                            | "local"
                            | "readonly"
                            | "read"
                            | "unset"
                            | "set"
                            | "printf"
                            | "mapfile"
                            | "readarray"
                    ) && (command.redirects.is_empty() || !matches!(value, "eval" | "source" | "."))
                        && !unsafe_mention(value)
                })
        })
}

fn unsafe_mention(mut value: &str) -> bool {
    while let Some((before, after)) = value.split_once(SCRATCH_VAR) {
        let safe = if before.ends_with("${") {
            after.starts_with('}')
        } else {
            before.ends_with('$')
                && !after.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
        };
        if !safe {
            return true;
        }
        value = after;
    }
    false
}

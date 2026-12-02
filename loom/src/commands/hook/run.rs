//! `loom hook run <name>`: one built-in PreToolUse guard over the payload on
//! stdin.

use std::io::Write;

use crate::hooks::guard::entry;

/// Run the guard and exit with its code. Never returns: an `Err` would make
/// `main` exit 1, which does not block, and exiting here also ends a payload
/// reader still blocked on a stdin held open.
pub fn run(name: &str) -> anyhow::Result<()> {
    let env = |key: &str| std::env::var(key).ok();
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let code = entry::run(name, std::io::stdin(), &env, &mut out, &mut err);
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code)
}

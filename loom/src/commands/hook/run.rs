//! `loom hook run <name>`: one built-in PreToolUse guard over the payload on
//! stdin.

use std::io::Write;

use crate::hooks::guard::entry;

/// Run the guard and exit with its code. Never returns: an `Err` would make
/// `main` exit 1, which does not block, and exiting here also ends a payload
/// reader still blocked on a stdin held open. `agy` selects agy's payload and
/// answer; naming a guard that does not speak it is a usage error.
pub fn run(name: &str, agy: bool) -> anyhow::Result<()> {
    let env = |key: &str| std::env::var(key).ok();
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let code = if !agy {
        entry::run(name, std::io::stdin(), &env, &mut out, &mut err)
    } else if entry::speaks_agy(name) {
        entry::run_agy_guard(name, std::io::stdin(), &env, &mut out, &mut err)
    } else {
        let _ = writeln!(err, "loom hook run: the guard {name:?} does not take --agy");
        2
    };
    let _ = out.flush();
    let _ = err.flush();
    std::process::exit(code)
}

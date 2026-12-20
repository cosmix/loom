//! `loom agy status [--live]`: sweeps stale run homes, then prints the agy
//! binary, loom's login home, the lane verdict and, with `--live`, the result
//! of one trivial prompt run inside loom's boundary. It starts no agy process
//! outside the boundary.
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result};

use crate::agy::print::{run_print, PrintOutcome, PrintRequest, PrintStatus};
use crate::agy::{AgyLane, AGY_MODEL_HELIUM};

/// The live probe's prompt, effort and bound.
const LIVE_PROMPT: &str = "Reply with the single word OK";
const LIVE_EFFORT: &str = "low";
const LIVE_TIMEOUT: Duration = Duration::from_secs(120);

/// What status reports, gathered without starting agy.
pub(super) struct Facts {
    pub(super) agy: Option<PathBuf>,
    pub(super) login_home: Result<PathBuf>,
    pub(super) signed_in: bool,
    pub(super) lane: AgyLane,
}

impl Facts {
    fn gather() -> Self {
        let login_home = crate::agy::home::login_home();
        let signed_in = login_home
            .as_ref()
            .is_ok_and(|home| crate::agy::home::signed_in(home));
        Self {
            agy: crate::agy::find_agy_path().ok(),
            login_home,
            signed_in,
            lane: crate::agy::agy_lane(),
        }
    }
}

pub(super) fn run(live: bool) -> Result<()> {
    if let Err(error) = crate::agy::home::sweep_run_homes() {
        tracing::warn!("agy run sweep failed: {error:#}");
    }
    let facts = Facts::gather();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    render(&mut out, &facts)?;
    if live {
        writeln!(out, "{}", live_line(&facts.lane))?;
    }
    Ok(())
}

/// The agy, login home and lane lines.
pub(super) fn render(out: &mut impl Write, facts: &Facts) -> std::io::Result<()> {
    match &facts.agy {
        Some(path) => writeln!(out, "agy: {}", path.display())?,
        None => writeln!(out, "agy: not found")?,
    }
    match &facts.login_home {
        Ok(home) if facts.signed_in => writeln!(out, "login home: {} (signed in)", home.display())?,
        Ok(home) => writeln!(
            out,
            "login home: {} (not signed in; run loom agy login)",
            home.display()
        )?,
        Err(error) => writeln!(out, "login home: unknown ({error:#})")?,
    }
    match &facts.lane {
        AgyLane::Native => writeln!(out, "lane: native"),
        AgyLane::Unavailable(reason) => writeln!(out, "lane: unavailable: {reason}"),
    }
}

/// The live line: skipped unless the lane is native, else one confined
/// prompt's outcome.
fn live_line(lane: &AgyLane) -> String {
    if let AgyLane::Unavailable(reason) = lane {
        return format!("live: skipped: {reason}");
    }
    match live_probe() {
        Ok(outcome) => outcome_line(&outcome),
        Err(error) => format!("live: failed: {error:#}"),
    }
}

fn live_probe() -> Result<PrintOutcome> {
    let cwd = tempfile::tempdir().context("create the live probe's working directory")?;
    let request = PrintRequest {
        prompt: LIVE_PROMPT.to_string(),
        model: AGY_MODEL_HELIUM.to_string(),
        effort: LIVE_EFFORT.to_string(),
        cwd: cwd.path().canonicalize()?,
        writable: false,
        extra_env: Vec::new(),
        timeout: LIVE_TIMEOUT,
    };
    run_print(&request)
}

pub(super) fn outcome_line(outcome: &PrintOutcome) -> String {
    let status = match outcome.status {
        PrintStatus::Success => "SUCCESS",
        PrintStatus::Error => "ERROR",
    };
    let usage = &outcome.usage;
    format!(
        "live: {status} {:?} in {:.1} s; tokens input {}, output {}, thinking {}, cache read {}, \
         total {}",
        outcome.response,
        outcome.duration_secs,
        usage.input_tokens,
        usage.output_tokens,
        usage.thinking_tokens,
        usage.cache_read_tokens,
        usage.total_tokens
    )
}

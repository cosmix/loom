//! The parts of the `--dry-run` preview and the lines it shares with a run.

use crate::pressure::availability::CodexAvailability;
use crate::pressure::codex_run::{codex_args, codex_model_label};
use crate::pressure::models::PressureModels;
use crate::pressure::{Step, RECORD_STEP_LABEL};

use super::spawn::{claude_args, AGENT_TEAMS_ENV};
use super::DryRun;

/// What a run without Codex tells the user before it starts; `agy_runs` says whether an agy
/// review (and so `/address`) still runs.
pub(super) fn codex_notice(codex: &CodexAvailability, agy_runs: bool) -> Option<String> {
    let reason = codex.missing_reason()?;
    Some(if agy_runs {
        format!("{reason} Running without a Codex review.")
    } else {
        format!("{reason} Running the Claude review only: no Codex review and no /address.")
    })
}

/// The reviewers a run with an agy review starts beside Claude `/pressure`. A run without
/// agy prints no reviewers line, as before agy existed.
pub(super) fn agy_reviewers_line(codex_ready: bool) -> &'static str {
    if codex_ready {
        "Claude, Codex, agy"
    } else {
        "Claude, agy"
    }
}

/// The per-role model selection, naming Codex as absent when it is and agy only when it runs.
/// A run without a second reviewer runs no `/address`, so it names no address model.
pub(super) fn models_line(models: &PressureModels, codex_ready: bool, agy: Option<&str>) -> String {
    let mut line = format!("claude={}/{}", models.claude, models.claude_effort);
    if codex_ready {
        line.push_str(&format!(
            "  codex={}/{}",
            codex_model_label(&models.codex),
            models.codex_effort
        ));
    } else {
        line.push_str("  codex=not installed");
    }
    if codex_ready || agy.is_some() {
        line.push_str(&format!(
            "  address={}/{}",
            models.address, models.address_effort
        ));
    }
    if let Some(agy) = agy {
        line.push_str(&format!("  agy={agy}"));
    }
    line
}

/// The lines above the step list. A run without Codex names no Codex file. A run without
/// agy prints what it printed before agy existed, plus the reason when agy was skipped for
/// the plan (see [`AgyPlan::skip_notice`](super::agy::AgyPlan::skip_notice)).
pub(super) fn header(run: &DryRun<'_>) -> String {
    let agy = run.agy.label();
    let mut out = format!(
        "Dry run: {} round(s) of pressure-testing for {}\n",
        run.rounds, run.invocation
    );
    match (run.codex.missing_reason(), agy) {
        (Some(reason), None) => out.push_str(&format!("{reason} Claude review only.\n")),
        (Some(reason), Some(_)) => out.push_str(&format!("{reason} No Codex review.\n")),
        (None, _) => out.push_str(&format!(
            "Codex report:            {}\nCodex log (captured):    {}\n",
            run.report.display(),
            run.codex_log.display()
        )),
    }
    if agy.is_some() {
        out.push_str(&format!(
            "Agy report (by loom):    {}\n",
            run.agy_report.display()
        ));
    }
    if let Some(notice) = run.agy.skip_notice() {
        out.push_str(&format!("{notice}\n"));
    }
    let codex_ready = run.codex.path().is_some();
    out.push_str(&format!(
        "Claude auto-close marker: {}\n",
        run.marker.display()
    ));
    if agy.is_some() {
        out.push_str(&format!(
            "Reviewers:               {}\n",
            agy_reviewers_line(codex_ready)
        ));
    }
    out.push_str(&format!(
        "Models:                  {}\n\n",
        models_line(run.models, codex_ready, agy)
    ));
    out
}

/// Append the preview lines for one step, numbered `n`.
pub(super) fn push_step(out: &mut String, n: usize, step: Step, run: &DryRun<'_>) {
    let models = run.models;
    match step {
        Step::Record => out.push_str(&format!(
            "  {n}. {RECORD_STEP_LABEL} in {}\n",
            run.invocation
        )),
        Step::DeleteReport(path) => {
            out.push_str(&format!("  {n}. delete report {}\n", path.display()));
        }
        Step::Pressure {
            claude,
            codex: None,
            agy: None,
        } => {
            let claude = claude_line(run, &claude, &models.claude, &models.claude_effort);
            out.push_str(&format!("  {n}. {claude}\n"));
        }
        Step::Pressure { claude, codex, agy } => {
            push_parallel(out, n, run, &claude, codex.as_deref(), agy.as_deref());
        }
        Step::Address(slash) => {
            let claude = claude_line(run, &slash, &models.address, &models.address_effort);
            out.push_str(&format!("  {n}. {claude}\n"));
        }
    }
}

/// The lines of a pressure step with at least one reviewer beside Claude.
fn push_parallel(
    out: &mut String,
    n: usize,
    run: &DryRun<'_>,
    claude: &str,
    codex: Option<&str>,
    agy: Option<&str>,
) {
    let models = run.models;
    let mut title = format!("  {n}. [parallel] Claude (foreground)");
    if codex.is_some() {
        title.push_str(" + Codex (background → log)");
    }
    if agy.is_some() {
        title.push_str(" + agy (background, read-only)");
    }
    out.push_str(&format!("{title}:\n"));
    let claude = claude_line(run, claude, &models.claude, &models.claude_effort);
    out.push_str(&format!("       {claude}\n"));
    if let Some(codex) = codex {
        let args = codex_args(run.repo_root, codex, &models.codex, &models.codex_effort);
        out.push_str(&format!("       codex {}\n", words(&args)));
    }
    if let (Some(invocation), Some(label)) = (agy, run.agy.label()) {
        out.push_str(&format!(
            "       agy {label} read-only review of {invocation} → {}\n",
            run.agy_report.display()
        ));
    }
}

fn claude_line(run: &DryRun<'_>, slash: &str, model: &str, effort: &str) -> String {
    let args = claude_args(slash, run.marker, model, effort, run.loom_bin);
    format!("{AGENT_TEAMS_ENV}=1 claude {}", words(&args))
}

/// `args` as one shell-quoted display line: an argument holding spaces or `$` stays one word.
fn words(args: &[String]) -> String {
    crate::testrun::command::shell_words(args.iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pressure::availability::MissingCodex;

    #[test]
    fn codex_notice_names_what_is_missing() {
        let ready = CodexAvailability::Ready("/usr/bin/codex".into());
        assert_eq!(codex_notice(&ready, false), None);
        for missing in [MissingCodex::Binary, MissingCodex::Skill] {
            let notice = codex_notice(&CodexAvailability::Missing(missing), false).unwrap();
            assert_eq!(
                notice,
                format!(
                    "{} Running the Claude review only: no Codex review and no /address.",
                    missing.reason()
                )
            );
        }
    }
}

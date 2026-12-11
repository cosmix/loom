//! The parts of the `--dry-run` preview and the lines it shares with a run.

use crate::pressure::availability::CodexAvailability;
use crate::pressure::codex_run::{codex_args, codex_model_label};
use crate::pressure::models::PressureModels;
use crate::pressure::{Step, RECORD_STEP_LABEL};

use super::spawn::{claude_args, AGENT_TEAMS_ENV};
use super::DryRun;

/// What a run without Codex tells the user before it starts.
pub(super) fn codex_notice(codex: &CodexAvailability) -> Option<String> {
    let reason = codex.missing_reason()?;
    Some(format!(
        "{reason} Running the Claude review only: no Codex review and no /address."
    ))
}

/// The per-role model selection, naming Codex as absent when it is. A run without Codex runs no
/// `/address`, so it names no address model.
pub(super) fn models_line(models: &PressureModels, codex_ready: bool) -> String {
    let claude = format!("claude={}/{}", models.claude, models.claude_effort);
    if !codex_ready {
        return format!("{claude}  codex=not installed");
    }
    format!(
        "{claude}  codex={}/{}  address={}/{}",
        codex_model_label(&models.codex),
        models.codex_effort,
        models.address,
        models.address_effort
    )
}

/// The lines above the step list. A Claude-only run names no Codex file.
pub(super) fn header(run: &DryRun<'_>) -> String {
    let mut out = format!(
        "Dry run: {} round(s) of pressure-testing for {}\n",
        run.rounds, run.invocation
    );
    match run.codex.missing_reason() {
        Some(reason) => out.push_str(&format!("{reason} Claude review only.\n")),
        None => out.push_str(&format!(
            "Codex report:            {}\nCodex log (captured):    {}\n",
            run.report.display(),
            run.codex_log.display()
        )),
    }
    out.push_str(&format!(
        "Claude auto-close marker: {}\nModels:                  {}\n\n",
        run.marker.display(),
        models_line(run.models, run.codex.path().is_some())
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
            codex: Some(codex),
        } => {
            out.push_str(&format!(
                "  {n}. [parallel] Claude (foreground) + Codex (background → log):\n"
            ));
            let claude = claude_line(run, &claude, &models.claude, &models.claude_effort);
            out.push_str(&format!("       {claude}\n"));
            let args = codex_args(run.repo_root, &codex, &models.codex, &models.codex_effort);
            out.push_str(&format!("       codex {}\n", words(&args)));
        }
        Step::Pressure {
            claude,
            codex: None,
        } => {
            let claude = claude_line(run, &claude, &models.claude, &models.claude_effort);
            out.push_str(&format!("  {n}. {claude}\n"));
        }
        Step::Address(slash) => {
            let claude = claude_line(run, &slash, &models.address, &models.address_effort);
            out.push_str(&format!("  {n}. {claude}\n"));
        }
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
        assert_eq!(codex_notice(&ready), None);
        for missing in [MissingCodex::Binary, MissingCodex::Skill] {
            let notice = codex_notice(&CodexAvailability::Missing(missing)).unwrap();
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

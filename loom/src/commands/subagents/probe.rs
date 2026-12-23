//! `loom subagents probe`: runs the subagent probe of one native provider and prints its
//! verdict. Exit codes: 0 pass, 1 fail, 2 no verdict, an error or a refusal.

use std::ffi::OsStr;

use crate::native_worker::model::Provider;
use crate::native_worker::subagent_gate::{state_lines, ProbeChild, ProbeRecord, ProbeVerdict};
use crate::native_worker::subagent_probe::run_probe;

const EXIT_PASS: i32 = 0;
const EXIT_FAIL: i32 = 1;
const EXIT_NO_VERDICT: i32 = 2;

pub(super) fn run(provider: &str) -> anyhow::Result<i32> {
    let session = std::env::var_os("LOOM_SESSION_ID");
    let stage = std::env::var_os("LOOM_STAGE_ID");
    if refused(session.as_deref(), stage.as_deref()) {
        eprintln!("probe runs only from the loom daemon or by the user, outside a stage session");
        return Ok(EXIT_NO_VERDICT);
    }
    let provider: Provider = provider.parse().map_err(anyhow::Error::msg)?;
    let record = match run_probe(provider) {
        Ok(record) => record,
        Err(error) => {
            eprintln!("{provider} subagents probe: {error:#}");
            return Ok(EXIT_NO_VERDICT);
        }
    };
    for line in record_lines(&record) {
        println!("{line}");
    }
    println!("state: {}", state_lines(&[provider]).join("; "));
    Ok(match record.verdict {
        ProbeVerdict::Pass => EXIT_PASS,
        ProbeVerdict::Fail => EXIT_FAIL,
        ProbeVerdict::NotRun => EXIT_NO_VERDICT,
    })
}

/// Whether the command was started inside a stage session, as `supervise` tests it.
fn refused(session: Option<&OsStr>, stage: Option<&OsStr>) -> bool {
    session.is_some() || stage.is_some()
}

fn record_lines(record: &ProbeRecord) -> Vec<String> {
    let verdict = match record.verdict {
        ProbeVerdict::Pass => "pass",
        ProbeVerdict::Fail => "fail",
        ProbeVerdict::NotRun => "not run",
    };
    let mut lines = vec![format!("{} subagents probe: {verdict}", record.provider)];
    lines.extend(record.reasons.iter().cloned());
    lines.extend(record.children.iter().map(child_line));
    let capture = record.capture.as_ref();
    lines.extend(capture.map(|path| format!("capture: {}", path.display())));
    lines
}

fn child_line(child: &ProbeChild) -> String {
    let tokens = child.tokens.map_or_else(
        || "tokens not reported".to_owned(),
        |total| format!("{total} tokens"),
    );
    format!(
        "{}: {}, {}, {}, {tokens}",
        child.name,
        if child.started { "started" } else { "no start" },
        if child.ended { "ended" } else { "no end" },
        if child.asked {
            "asked"
        } else {
            "task not reported"
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_session_is_refused() {
        let set = Some(OsStr::new("x"));
        assert!(refused(set, None));
        assert!(refused(None, set));
        assert!(!refused(None, None));
    }

    #[test]
    fn a_child_line_names_what_was_not_reported() {
        let mut child = ProbeChild {
            name: "child-1".into(),
            started: true,
            ended: true,
            asked: true,
            tokens: Some(1234),
        };
        assert_eq!(
            child_line(&child),
            "child-1: started, ended, asked, 1234 tokens"
        );
        child.ended = false;
        child.tokens = None;
        assert_eq!(
            child_line(&child),
            "child-1: started, no end, asked, tokens not reported"
        );
    }
}

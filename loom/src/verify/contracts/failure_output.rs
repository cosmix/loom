use crate::models::dispute::{strip_control, tail_to_byte_limit, truncate_to_byte_limit};
use crate::testrun::{recognize::strip_ansi, RunOutput, TestRunnerAdapter};
use crate::verify::criteria::ProbeRun;

pub(super) const EXCERPT_MAX_BYTES: usize = 3_072;

fn clean(text: &str) -> String {
    let clean = strip_control(&strip_ansi(text), &['\n', '\t']);
    clean
        .split('\n')
        .map(|line| {
            if line.len() > 500 {
                format!("{}…", truncate_to_byte_limit(line, 500))
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn needles(
    adapter: Option<&dyn TestRunnerAdapter>,
    stdout: &str,
    stderr: &str,
    exit_code: Option<i32>,
) -> Vec<String> {
    let output = RunOutput {
        stdout,
        stderr,
        exit_code,
    };
    let names = adapter
        .and_then(|a| a.failed_tests(&output))
        .unwrap_or_default();
    let mut result = Vec::new();
    for name in names
        .into_iter()
        .filter(|n| !n.is_empty() && n.len() <= 300)
        .take(20)
    {
        if let Some((_, suffix)) = name.rsplit_once("::") {
            if suffix.len() >= 4 && !result.iter().any(|n| n == suffix) {
                result.push(suffix.to_owned());
            }
        }
        if !result.contains(&name) {
            result.push(name);
        }
    }
    result
}

fn windows(text: &str, needles: &[String]) -> Vec<String> {
    let lines: Vec<_> = text.lines().collect();
    let mut selected = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if needles.iter().any(|n| line.contains(n)) {
            let end = (i + 13).min(lines.len());
            selected[i.saturating_sub(1)..end].fill(true);
        }
    }
    lines
        .into_iter()
        .zip(selected)
        .filter(|(_, keep)| *keep)
        .map(|(line, _)| line.to_owned())
        .collect()
}

fn selected_output(stdout: &str, stderr: &str, names: &[String]) -> Option<String> {
    let mut result = String::new();
    for (label, stream) in [("--- stdout ---", stdout), ("--- stderr ---", stderr)] {
        let lines = windows(stream, names);
        if lines.is_empty() {
            continue;
        }
        for line in std::iter::once(label).chain(lines.iter().map(String::as_str)) {
            if result.len() + line.len() + 1 > EXCERPT_MAX_BYTES {
                result.push_str(&format!("[output cut at {EXCERPT_MAX_BYTES} bytes]\n"));
                return Some(result.trim_end_matches('\n').to_owned());
            }
            result.push_str(line);
            result.push('\n');
        }
    }
    (!result.is_empty()).then(|| result.trim_end_matches('\n').to_owned())
}

pub(super) fn failure_excerpt(
    adapter: Option<&dyn TestRunnerAdapter>,
    run: &ProbeRun,
) -> Option<String> {
    if run.cached.is_some() {
        return None;
    }
    let stdout = clean(&run.stdout);
    let stderr = clean(&run.stderr);
    if stdout.trim().is_empty() && stderr.trim().is_empty() {
        return None;
    }
    let names = needles(adapter, &stdout, &stderr, run.exit_code);
    if !names.is_empty() {
        if let Some(output) = selected_output(&stdout, &stderr, &names) {
            return Some(output);
        }
    }
    let combined = match (stdout.trim().is_empty(), stderr.trim().is_empty()) {
        (true, _) => stderr,
        (_, true) => stdout,
        _ => format!("{stdout}\n--- stderr ---\n{stderr}"),
    };
    let tail = tail_to_byte_limit(&combined, EXCERPT_MAX_BYTES);
    if tail.len() < combined.len() {
        let rest = tail.split_once('\n').map_or("", |(_, rest)| rest);
        Some(format!("[earlier output cut]\n{rest}"))
    } else {
        Some(tail)
    }
}

#[cfg(test)]
#[path = "failure_output_tests.rs"]
mod tests;

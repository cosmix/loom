//! `go test -json`: one event object per line in place of the console text.

/// The console text `raw` carries, and the top-level passed, failed and
/// skipped counts of its events; `None` counts when it holds no event. Lines
/// that are no event are kept as they are.
pub(in crate::testrun) fn decoded_output(raw: &str) -> (String, Option<(u64, u64, u64)>) {
    let mut text = String::new();
    let mut counts = (0, 0, 0);
    let mut saw_test = false;
    for line in raw.lines() {
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            text.push_str(line);
            text.push('\n');
            continue;
        };
        if let Some(output) = event["Output"].as_str() {
            text.push_str(output);
        }
        // Subtests are left out: their echoed output is in the parent's.
        let Some(test) = event["Test"].as_str().filter(|test| !test.contains('/')) else {
            continue;
        };
        if test.is_empty() {
            continue;
        }
        match event["Action"].as_str() {
            Some("pass") => {
                counts.0 += 1;
                saw_test = true;
            }
            Some("fail") => {
                counts.1 += 1;
                saw_test = true;
            }
            Some("skip") => {
                counts.2 += 1;
                saw_test = true;
            }
            _ => {}
        }
    }
    (text, saw_test.then_some(counts))
}

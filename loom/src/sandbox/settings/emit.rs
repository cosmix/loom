use std::path::Path;

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

/// Characters a permission-rule path treats as pattern syntax or rule delimiters.
const RULE_SYNTAX: [char; 10] = ['*', '?', '[', ']', '{', '}', '(', ')', '\\', '!'];

/// The leading slash combines with the path's own root to produce the absolute rule form.
pub(crate) fn abs_rule(tool: &str, abs: &Path, suffix: &str) -> Result<String> {
    let text = abs
        .to_str()
        .with_context(|| format!("{} is not valid UTF-8", abs.display()))?;
    let chars = rule_syntax_chars(text);
    if !chars.is_empty() {
        bail!(
            "{} holds permission-rule syntax characters {chars:?}",
            abs.display()
        );
    }
    Ok(format!("{tool}(/{text}{suffix})"))
}

/// The permission-rule syntax characters `text` holds, in order of appearance, without repeats.
pub(crate) fn rule_syntax_chars(text: &str) -> String {
    let mut found = String::new();
    for c in text.chars().filter(|c| RULE_SYNTAX.contains(c)) {
        if !found.contains(c) {
            found.push(c);
        }
    }
    found
}

pub(crate) fn command_hook(command: &str, timeout_secs: Option<u64>) -> Value {
    let mut hook = json!({"type": "command", "command": command});
    if let Some(timeout) = timeout_secs {
        hook["timeout"] = json!(timeout);
    }
    hook
}

pub(crate) fn hook_entry(matcher: Option<&str>, hook: Value) -> Value {
    let mut entry = json!({"hooks": [hook]});
    if let Some(matcher) = matcher {
        entry["matcher"] = json!(matcher);
    }
    entry
}

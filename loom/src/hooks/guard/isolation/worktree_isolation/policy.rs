use std::error::Error;
use std::fmt;

use regex::Regex;
use serde_json::Value;

pub(super) const EMBEDDED: &str = include_str!("../../../../../../loom-hooks/worktree-policy.json");

pub(super) struct Policy {
    pub parent_pair: Regex,
    pub parent_component: Regex,
    pub worktree_marker: Regex,
    pub git_options: Vec<GitOption>,
    pub git_env: Vec<String>,
    pub opaque_commands: Vec<String>,
}

pub(super) struct GitOption {
    pub flag: String,
    pub token: TokenMode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenMode {
    Exact,
    EqualsOrExact,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PolicyError {
    Malformed,
    InvalidPattern,
}

impl fmt::Display for PolicyError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Malformed => "shared worktree policy is missing or malformed",
            Self::InvalidPattern => "shared worktree policy contains an invalid pattern",
        })
    }
}

impl Error for PolicyError {}

impl Policy {
    pub(super) fn parse(text: &str) -> Result<Self, PolicyError> {
        let value: Value = serde_json::from_str(text).map_err(|_| PolicyError::Malformed)?;
        let records = Records::parse(&value).ok_or(PolicyError::Malformed)?;
        let [parent_pair, parent_component, worktree_marker, state_marker] = records.patterns;
        let policy = Self {
            parent_pair: pattern(parent_pair)?,
            parent_component: pattern(parent_component)?,
            worktree_marker: pattern(worktree_marker)?,
            git_options: records.git_options,
            git_env: records.git_env,
            opaque_commands: records.opaque_commands,
        };
        pattern(state_marker)?;
        Ok(policy)
    }
}

struct Records<'a> {
    patterns: [&'a str; 4],
    git_options: Vec<GitOption>,
    git_env: Vec<String>,
    opaque_commands: Vec<String>,
}

impl<'a> Records<'a> {
    fn parse(value: &'a Value) -> Option<Self> {
        let shared_state = value.get("shared_state")?.as_object()?;
        if !decision(&value["defaults"]["live_write"])
            || !shared_state.iter().all(|(key, value)| {
                matches_name(key, |c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
                    && decision(&value["live_write"])
            })
        {
            return None;
        }
        let options = value.get("git_options")?.as_array()?;
        if options.is_empty() {
            return None;
        }
        Some(Self {
            patterns: [
                pattern_text(&value["parent_pair"])?,
                pattern_text(&value["parent_component"])?,
                pattern_text(&value["worktree_marker"])?,
                pattern_text(&value["state_marker"])?,
            ],
            git_options: options
                .iter()
                .map(GitOption::parse)
                .collect::<Option<_>>()?,
            git_env: names(&value["git_env"], |c| c.is_ascii_uppercase() || c == '_')?,
            opaque_commands: names(&value["opaque_commands"], |c| c.is_ascii_lowercase())?,
        })
    }
}

impl GitOption {
    fn parse(value: &Value) -> Option<Self> {
        let flag = value.get("flag")?.as_str()?;
        if !matches_name(flag, |c| c.is_ascii_alphabetic() || c == '-')
            || !matches!(
                value["fallback"].as_str(),
                Some("value" | "equals-or-value")
            )
        {
            return None;
        }
        let token = match value["token"].as_str()? {
            "exact" => TokenMode::Exact,
            "equals-or-exact" => TokenMode::EqualsOrExact,
            _ => return None,
        };
        Some(Self {
            flag: flag.to_owned(),
            token,
        })
    }
}

fn names(value: &Value, allowed: impl Fn(char) -> bool) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|value| {
            let name = value.as_str()?;
            matches_name(name, &allowed).then(|| name.to_owned())
        })
        .collect()
}

fn matches_name(name: &str, allowed: impl Fn(char) -> bool) -> bool {
    !name.is_empty() && name.chars().all(allowed)
}

fn decision(value: &Value) -> bool {
    matches!(value.as_str(), Some("allow" | "deny"))
}

fn pattern_text(value: &Value) -> Option<&str> {
    let text = value.as_str()?;
    (!text.is_empty() && !text.contains(['\t', '\r', '\n'])).then_some(text)
}

fn pattern(text: &str) -> Result<Regex, PolicyError> {
    Regex::new(text).map_err(|_| PolicyError::InvalidPattern)
}

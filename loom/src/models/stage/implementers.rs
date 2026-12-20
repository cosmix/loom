//! The agent lanes a stage may delegate implementation work to.

use serde::{Deserialize, Serialize};

/// A single agent lane a stage may delegate implementation work to.
///
/// Serialized as kebab-case in YAML (`claude`, `codex`, `agy`). A closed enum rather
/// than a validated string: serde rejects unknown variants on its own, and the
/// closed set gives compile-time exhaustiveness at every match site.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Implementer {
    /// The Claude subagent lane (haiku for extremely simple or highly detailed pieces,
    /// sonnet for pieces that need open-ended exploration or test iteration, opus for
    /// architecture and algorithm implementation (effort medium; high after a failed
    /// attempt), fable only for visual/UI design or very hard algorithmic design).
    #[default]
    Claude,
    /// Native Codex workers launched with `loom subagents start --provider codex`.
    Codex,
    /// Native agy workers launched with `loom subagents start --provider agy`.
    Agy,
}

impl std::fmt::Display for Implementer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Implementer::Claude => "claude",
            Implementer::Codex => "codex",
            Implementer::Agy => "agy",
        };
        write!(f, "{s}")
    }
}

/// The set of agent lanes a stage is licensed to spawn subagents from.
///
/// A stage mixes lanes freely: straightforward, well-specified pieces may go to
/// codex (including a bounded exploratory piece inside the files it owns) while
/// open-ended exploration goes to sonnet and an architectural call stays with opus.
/// Order carries no routing meaning — [`Implementers::first_listed`]
/// reports the first-listed lane and nothing more — and routing is per piece:
/// every listed lane is available for the parts of the stage that call for it.
///
/// Serialized transparently as a YAML sequence (`["codex", "claude"]`), so a
/// stage declares lanes the same way it declares any other list. An omitted
/// key defaults to `["claude"]`: the Claude lane is the harness the session
/// already runs in, so it needs no opt-in. Codex requires a CLI installation,
/// a qualified native boundary and the doctrine [`Implementers::includes_codex`] gates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Implementers(Vec<Implementer>);

impl Default for Implementers {
    fn default() -> Self {
        Self(vec![Implementer::Claude])
    }
}

impl Implementers {
    /// Build a lane set from an ordered list.
    pub fn new(lanes: Vec<Implementer>) -> Self {
        Self(lanes)
    }

    /// The first-listed lane. The order of the list carries no routing meaning;
    /// routing is per piece.
    ///
    /// Falls back to [`Implementer::Claude`] for an empty set. Validation
    /// rejects an explicitly empty list, so the fallback only covers a value
    /// constructed in code rather than parsed from a plan.
    pub fn first_listed(&self) -> Implementer {
        self.0.first().copied().unwrap_or_default()
    }

    /// Whether the codex lane is licensed for this stage.
    ///
    /// This is the gate for the codex safety doctrine: any stage that may
    /// spawn even ONE codex subagent has to carry the blast-radius rules,
    /// whether or not codex is the first-listed lane.
    pub fn includes_codex(&self) -> bool {
        self.0.contains(&Implementer::Codex)
    }

    /// Whether the agy lane is licensed for this stage.
    pub fn includes_agy(&self) -> bool {
        self.0.contains(&Implementer::Agy)
    }

    /// Whether the Claude subagent lane is licensed for this stage.
    pub fn includes_claude(&self) -> bool {
        self.0.contains(&Implementer::Claude)
    }

    /// Whether more than one lane is licensed.
    pub fn is_mixed(&self) -> bool {
        self.0.len() > 1
    }

    /// True when no lane is listed at all — an invalid state that validation rejects.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> IntoIterator for &'a Implementers {
    type Item = &'a Implementer;
    type IntoIter = std::slice::Iter<'a, Implementer>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl std::fmt::Display for Implementers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let rendered: Vec<String> = self.0.iter().map(|l| l.to_string()).collect();
        write!(f, "{}", rendered.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agy_lane_parses_from_yaml() {
        let lanes: Implementers = crate::yaml::from_str(r#"["agy", "claude"]"#).unwrap();
        assert!(lanes.includes_agy());
        assert!(!lanes.includes_codex());
        assert_eq!(lanes.first_listed(), Implementer::Agy);
    }

    #[test]
    fn agy_lane_displays_as_agy() {
        assert_eq!(Implementer::Agy.to_string(), "agy");
    }
}

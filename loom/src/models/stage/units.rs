//! Plan units and their persisted stage fields.

use serde::{Deserialize, Serialize};

use super::{AcceptanceCriterion, Implementer, Stage};
use crate::plan::schema::StageDefinition;

/// One implementation unit within a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitSpec {
    /// Identifier of this unit within the plan.
    pub id: String,
    /// Paths or globs owned by the unit, relative to the stage's working directory.
    pub owns: Vec<String>,
    /// Symbols the unit introduces.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub creates: Vec<String>,
    /// Existing symbols whose signature or meaning the unit changes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<String>,
    /// Repository-relative path to the unit's brief.
    pub brief: String,
    /// Units in the same stage that must precede this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// Implementation lane assigned to the unit.
    pub lane: Lane,
    /// Reasoning effort on that lane; unset uses the configured or built-in one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Facts used to evaluate the lane assignment.
    #[serde(default, skip_serializing_if = "UnitFacts::is_default")]
    pub facts: UnitFacts,
    /// Scoped acceptance criteria for the unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub check: Vec<AcceptanceCriterion>,
    /// Reason for assigning a lane above the floor.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// Properties of a unit that inform its lane assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UnitFacts {
    /// The brief fixes the files, signatures and check command.
    pub settled: bool,
    /// The work consists of small, routine changes.
    pub mechanical: bool,
    /// Principal risk of the work.
    pub risk: RiskClass,
}

impl Default for UnitFacts {
    fn default() -> Self {
        Self {
            settled: true,
            mechanical: false,
            risk: RiskClass::None,
        }
    }
}

impl UnitFacts {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Risk categories recorded in unit facts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RiskClass {
    /// No designated risk.
    #[default]
    None,
    /// Changes cross module boundaries.
    CrossModule,
    /// Concurrent execution requires coordination.
    Concurrency,
    /// Work affects a security boundary or guarantee.
    Security,
    /// Design choices remain open.
    OpenDesign,
}

/// The implementation lanes a plan may assign to a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lane {
    /// Claude Haiku lane.
    #[serde(rename = "haiku")]
    Haiku,
    /// Claude Sonnet lane.
    #[serde(rename = "sonnet")]
    Sonnet,
    /// Claude Opus lane.
    #[serde(rename = "opus")]
    Opus,
    /// Codex Luna lane.
    #[serde(rename = "codex luna")]
    CodexLuna,
    /// Codex Terra lane.
    #[serde(rename = "codex terra")]
    CodexTerra,
    /// Codex Sol lane.
    #[serde(rename = "codex sol")]
    CodexSol,
    /// Codex Astra lane.
    #[serde(rename = "codex astra")]
    CodexAstra,
    /// Agy Helium lane.
    #[serde(rename = "agy helium")]
    AgyHelium,
    /// Agy Neon lane.
    #[serde(rename = "agy neon")]
    AgyNeon,
    /// Agy Carbon lane.
    #[serde(rename = "agy carbon")]
    AgyCarbon,
}

impl Lane {
    /// Every lane in schema order.
    pub const ALL: [Lane; 10] = [
        Self::Haiku,
        Self::Sonnet,
        Self::Opus,
        Self::CodexLuna,
        Self::CodexTerra,
        Self::CodexSol,
        Self::CodexAstra,
        Self::AgyHelium,
        Self::AgyNeon,
        Self::AgyCarbon,
    ];

    /// Exact spelling used in plan YAML.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Haiku => "haiku",
            Self::Sonnet => "sonnet",
            Self::Opus => "opus",
            Self::CodexLuna => "codex luna",
            Self::CodexTerra => "codex terra",
            Self::CodexSol => "codex sol",
            Self::CodexAstra => "codex astra",
            Self::AgyHelium => "agy helium",
            Self::AgyNeon => "agy neon",
            Self::AgyCarbon => "agy carbon",
        }
    }

    /// Provider that runs the lane.
    pub fn provider(self) -> Implementer {
        match self {
            Self::Haiku | Self::Sonnet | Self::Opus => Implementer::Claude,
            Self::CodexLuna | Self::CodexTerra | Self::CodexSol | Self::CodexAstra => {
                Implementer::Codex
            }
            Self::AgyHelium | Self::AgyNeon | Self::AgyCarbon => Implementer::Agy,
        }
    }

    /// Whether the lane belongs to the implementation floor.
    pub fn is_floor(self) -> bool {
        matches!(
            self,
            Self::Haiku | Self::CodexLuna | Self::CodexTerra | Self::AgyHelium
        )
    }
}

/// A path that names a changed symbol and needs no edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaivedPath {
    /// Repository-relative path to the tracked file.
    pub path: String,
    /// Reason the file needs no edit.
    pub reason: String,
}

/// Plan units and companion session state persisted on a stage.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UnitRecord {
    /// Implementation units copied from the plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<UnitSpec>,
    /// Waived paths copied from the plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waive: Vec<WaivedPath>,
    /// Session ID of the stage's contract writer, set by the daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_session: Option<String>,
}

impl StageDefinition {
    pub(crate) fn unit_fields(&self) -> (Vec<UnitSpec>, Vec<WaivedPath>) {
        (self.units.clone(), self.waive.clone())
    }

    pub(crate) fn set_unit_fields(&mut self, (units, waive): (Vec<UnitSpec>, Vec<WaivedPath>)) {
        self.units = units;
        self.waive = waive;
    }
}

impl Stage {
    pub(crate) fn unit_fields(&self) -> (Vec<UnitSpec>, Vec<WaivedPath>) {
        (
            self.unit_record.units.clone(),
            self.unit_record.waive.clone(),
        )
    }

    pub(crate) fn set_unit_fields(&mut self, (units, waive): (Vec<UnitSpec>, Vec<WaivedPath>)) {
        self.unit_record.units = units;
        self.unit_record.waive = waive;
    }
}

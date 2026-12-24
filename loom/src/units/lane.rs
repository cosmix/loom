use crate::agy::{AGY_MODEL_CARBON, AGY_MODEL_HELIUM, AGY_MODEL_NEON};
use crate::codex::{
    CODEX_IMPLEMENTER_MODEL_ASTRA, CODEX_IMPLEMENTER_MODEL_LUNA, CODEX_IMPLEMENTER_MODEL_SOL,
    CODEX_IMPLEMENTER_MODEL_TERRA,
};
use crate::models::stage::{units::Lane, Implementer};
use crate::native_worker::model::Provider;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Floor,
    Middle,
    Top,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starts {
    /// A Claude agent type and the model its definition names.
    Agent {
        agent_type: &'static str,
        model: &'static str,
    },
    /// A native model id.
    Model { id: &'static str },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RungSpec {
    pub starts: Starts,
    pub effort: &'static str,
    pub place: Place,
}
use Starts::{Agent, Model};
const ROWS: [(Lane, RungSpec); 10] = [
    (
        Lane::Haiku,
        RungSpec {
            starts: Agent {
                agent_type: "loom-software-developer",
                model: "haiku",
            },
            effort: "high",
            place: Place::Floor,
        },
    ),
    (
        Lane::Sonnet,
        RungSpec {
            starts: Agent {
                agent_type: "loom-software-engineer",
                model: "sonnet",
            },
            effort: "medium",
            place: Place::Middle,
        },
    ),
    (
        Lane::Opus,
        RungSpec {
            starts: Agent {
                agent_type: "loom-senior-software-engineer",
                model: "opus",
            },
            effort: "medium",
            place: Place::Top,
        },
    ),
    (
        Lane::CodexLuna,
        RungSpec {
            starts: Model {
                id: CODEX_IMPLEMENTER_MODEL_LUNA,
            },
            effort: "medium",
            place: Place::Floor,
        },
    ),
    (
        Lane::CodexTerra,
        RungSpec {
            starts: Model {
                id: CODEX_IMPLEMENTER_MODEL_TERRA,
            },
            effort: "high",
            place: Place::Floor,
        },
    ),
    (
        Lane::CodexSol,
        RungSpec {
            starts: Model {
                id: CODEX_IMPLEMENTER_MODEL_SOL,
            },
            effort: "high",
            place: Place::Middle,
        },
    ),
    (
        Lane::CodexAstra,
        RungSpec {
            starts: Model {
                id: CODEX_IMPLEMENTER_MODEL_ASTRA,
            },
            effort: "high",
            place: Place::Top,
        },
    ),
    (
        Lane::AgyHelium,
        RungSpec {
            starts: Model {
                id: AGY_MODEL_HELIUM,
            },
            effort: "high",
            place: Place::Floor,
        },
    ),
    (
        Lane::AgyNeon,
        RungSpec {
            starts: Model { id: AGY_MODEL_NEON },
            effort: "medium",
            place: Place::Middle,
        },
    ),
    (
        Lane::AgyCarbon,
        RungSpec {
            starts: Model {
                id: AGY_MODEL_CARBON,
            },
            effort: "high",
            place: Place::Top,
        },
    ),
];
const CLAUDE: &[Lane] = &[Lane::Haiku, Lane::Sonnet, Lane::Opus];
const CODEX: &[Lane] = &[
    Lane::CodexLuna,
    Lane::CodexTerra,
    Lane::CodexSol,
    Lane::CodexAstra,
];
const AGY: &[Lane] = &[Lane::AgyHelium, Lane::AgyNeon, Lane::AgyCarbon];
/// A provider's lanes, lowest rung first.
pub fn ladder(provider: Implementer) -> &'static [Lane] {
    match provider {
        Implementer::Claude => CLAUDE,
        Implementer::Codex => CODEX,
        Implementer::Agy => AGY,
    }
}
/// The lane's place on its own ladder, 0 at the bottom.
pub fn rung(lane: Lane) -> u8 {
    ladder(lane.provider())
        .iter()
        .position(|v| *v == lane)
        .expect("lane in ladder") as u8
}
pub fn spec(lane: Lane) -> &'static RungSpec {
    &ROWS
        .iter()
        .find(|(v, _)| *v == lane)
        .expect("lane in table")
        .1
}
pub fn rung_up(lane: Lane) -> Option<Lane> {
    ladder(lane.provider())
        .get(usize::from(rung(lane)) + 1)
        .copied()
}
pub fn entry_lane(from: Lane, to: Implementer, mechanical: bool) -> Lane {
    match (to, spec(from).place, mechanical) {
        (Implementer::Claude, Place::Floor, _) => Lane::Haiku,
        (Implementer::Claude, Place::Middle, _) => Lane::Sonnet,
        (Implementer::Claude, Place::Top, _) => Lane::Opus,
        (Implementer::Codex, Place::Floor, true) => Lane::CodexLuna,
        (Implementer::Codex, Place::Floor, false) => Lane::CodexTerra,
        (Implementer::Codex, Place::Middle | Place::Top, _) => Lane::CodexSol,
        (Implementer::Agy, Place::Floor, _) => Lane::AgyHelium,
        (Implementer::Agy, Place::Middle, _) => Lane::AgyNeon,
        (Implementer::Agy, Place::Top, _) => Lane::AgyCarbon,
    }
}
pub fn effort(lane: Lane, mechanical: bool) -> &'static str {
    match lane {
        Lane::Haiku | Lane::CodexTerra | Lane::AgyHelium if mechanical => "medium",
        Lane::Haiku
        | Lane::Sonnet
        | Lane::Opus
        | Lane::CodexLuna
        | Lane::CodexTerra
        | Lane::CodexSol
        | Lane::CodexAstra
        | Lane::AgyHelium
        | Lane::AgyNeon
        | Lane::AgyCarbon => spec(lane).effort,
    }
}
/// Effort levels the lane's provider and model accept.
pub fn allowed_efforts(lane: Lane) -> &'static [&'static str] {
    match lane.provider() {
        Implementer::Claude => crate::models::stage::ALLOWED_REASONING_EFFORTS,
        Implementer::Codex => crate::codex::CODEX_EFFORTS,
        Implementer::Agy => match spec(lane).starts {
            Model { id } => crate::agy::agy_efforts(id),
            Agent { .. } => &[],
        },
    }
}
pub fn native_provider(provider: Implementer) -> Option<Provider> {
    match provider {
        Implementer::Claude => None,
        Implementer::Codex => Some(Provider::Codex),
        Implementer::Agy => Some(Provider::Agy),
    }
}
#[cfg(test)]
#[path = "lane_tests.rs"]
mod tests;

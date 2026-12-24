//! The reasoning effort a lane's unit worker starts at.

use crate::models::stage::units::{Lane, UnitSpec};
use crate::units::decide::fill::{EXCEPTION_AGENT, EXCEPTION_EFFORT};
use crate::units::lane;
use crate::units::queue::{QueueEntry, UnitKind};

/// The configured efforts of the lanes and the exception agent; an unset one
/// takes the built-in value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaneEfforts {
    lanes: Vec<(Lane, String)>,
    exception: Option<String>,
    planned: Vec<(String, Lane, String)>,
}

impl LaneEfforts {
    pub fn new(lanes: Vec<(Lane, String)>, exception: Option<String>) -> Self {
        Self {
            lanes,
            exception,
            planned: Vec::new(),
        }
    }

    /// The plan's units, whose own efforts [`Self::for_entry`] puts first.
    pub fn with_plan(mut self, units: &[UnitSpec]) -> Self {
        let planned = units.iter().filter_map(|unit| {
            let effort = unit.effort.clone()?;
            Some((unit.id.clone(), unit.lane, effort))
        });
        self.planned = planned.collect();
        self
    }

    /// The effort a writer or lead entry starts at under these efforts; a
    /// review entry has none.
    pub fn for_entry(&self, entry: &QueueEntry) -> Option<&str> {
        if entry.kind == UnitKind::Review {
            return None;
        }
        if entry.agent_type.as_deref() == Some(EXCEPTION_AGENT) {
            return Some(self.exception());
        }
        let planned = self
            .planned
            .iter()
            .find(|(id, lane, _)| *id == entry.id && *lane == entry.lane);
        Some(planned.map_or_else(
            || self.lane(entry.lane, entry.mechanical),
            |(_, _, effort)| effort.as_str(),
        ))
    }

    /// A configured value applies to mechanical units and others alike.
    pub fn lane(&self, lane: Lane, mechanical: bool) -> &str {
        let configured = self.lanes.iter().find(|(set, _)| *set == lane);
        configured.map_or_else(
            || lane::effort(lane, mechanical),
            |(_, effort)| effort.as_str(),
        )
    }

    pub fn exception(&self) -> &str {
        self.exception.as_deref().unwrap_or(EXCEPTION_EFFORT)
    }
}

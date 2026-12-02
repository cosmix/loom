//! Tests for stage persistence and serialization.

use crate::models::stage::{Stage, StageStatus};

pub(crate) fn create_test_stage(id: &str, name: &str, status: StageStatus) -> Stage {
    let mut stage = Stage::new(name.to_string(), Some(format!("Test stage {name}")));
    stage.id = id.to_string();
    stage.status = status;
    stage
}

mod persistence;
mod serialization;

//! Loading and saving stage state to/from `.loom/work/stages/` markdown files.

mod persistence;
mod serialization;

#[cfg(test)]
pub(crate) mod tests;

pub(crate) use persistence::update_stage_at_path;
pub use persistence::{create_stage, list_all_stages, load_stage, save_stage, update_stage};
pub use serialization::{parse_stage_from_markdown, serialize_stage_to_markdown};

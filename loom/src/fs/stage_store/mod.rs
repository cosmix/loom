//! Loading and saving stage state to/from `.loom/work/stages/` markdown files.

mod persistence;
mod serialization;
mod sole_standard;

#[cfg(test)]
mod sole_standard_contract_tests;
#[cfg(test)]
pub(crate) mod tests;

pub use persistence::{create_stage, list_all_stages, load_stage, save_stage, update_stage};
pub(crate) use persistence::{peek_stage, update_stage_at_path};
pub use serialization::{parse_stage_from_markdown, serialize_stage_to_markdown};
pub use sole_standard::is_sole_standard;

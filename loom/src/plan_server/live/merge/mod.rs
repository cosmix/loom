//! Merge disk edits into a live document as a concurrent branch.

mod fork;

pub use fork::{fork_client, merge_disk, new_doc, Base, DiskMerge};

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod fuzz_tests;
#[cfg(test)]
mod interop_tests;
#[cfg(test)]
mod tests;

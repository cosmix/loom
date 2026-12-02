mod class;
mod cwd;
mod normalize;
pub(super) mod scratch;
mod worktree;

#[cfg(test)]
mod tests;

pub(crate) use class::{PathClass, Resolver};
pub(crate) use cwd::{track, Tracked};
pub(crate) use worktree::current_worktree;

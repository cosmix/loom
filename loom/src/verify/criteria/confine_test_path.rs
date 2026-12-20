//! A test's directory put first on a confined command's `PATH`, so a test
//! resolves its own program without rewriting the process-wide `PATH`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static PREFIX: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

/// The directory a [`Guard`] on this thread put first, if any.
pub(super) fn prefix() -> Option<PathBuf> {
    PREFIX.with(|slot| slot.borrow().clone())
}

/// Puts `dir` first on the `PATH` of every confined command prepared on THIS
/// thread until dropped; other threads' tests keep their own `PATH`.
#[must_use = "the prefix ends when the guard drops"]
pub(crate) struct Guard(Option<PathBuf>);

impl Guard {
    pub(crate) fn set(dir: &Path) -> Self {
        Self(PREFIX.with(|slot| slot.borrow_mut().replace(dir.to_path_buf())))
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        PREFIX.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

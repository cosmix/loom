//! Tells whoever runs a contract check about each failure as soon as it is
//! known, before the next contract starts: a check can be killed between two
//! contracts, and its result is then never returned. The observer belongs to
//! the calling thread, on which every contract runs, because a completion
//! reaches the check through `verify::completion::run_checks`.

use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ContractFailure {
    /// A frozen file no longer holds its frozen content.
    Drift,
    /// The contract with this id did not pass.
    Contract(String),
}

type Observer = Rc<dyn Fn(&ContractFailure)>;

thread_local! {
    static OBSERVER: RefCell<Option<Observer>> = const { RefCell::new(None) };
}

/// Puts back the observer it replaced, on a panic too.
struct Restore(Option<Observer>);

impl Drop for Restore {
    fn drop(&mut self) {
        OBSERVER.replace(self.0.take());
    }
}

/// Run `check`, handing `observer` every failure of a contract check it makes.
pub(crate) fn observing_failures<T>(
    observer: impl Fn(&ContractFailure) + 'static,
    check: impl FnOnce() -> T,
) -> T {
    let _restore = Restore(OBSERVER.replace(Some(Rc::new(observer))));
    check()
}

pub(super) fn report_failure(failure: &ContractFailure) {
    let observer = OBSERVER.with_borrow(Option::clone);
    if let Some(observer) = observer {
        observer(failure);
    }
}

#[cfg(test)]
#[path = "completion_observe_tests.rs"]
mod tests;

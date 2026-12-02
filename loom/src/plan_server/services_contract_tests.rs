//! Contracts of the typed planning services: a slot is set once, the services built with the
//! context are there before any install, and the install runs once per context.

use std::sync::Arc;

use serial_test::serial;

use crate::plan_server::context::PlanContext;
use crate::plan_server::services::Slot;

#[test]
fn second_set_is_refused() {
    let slot: Slot<u32> = Slot::new();
    assert!(slot.get().is_none(), "a new slot holds no value");
    let first = Arc::new(1);
    assert!(
        slot.set(Arc::clone(&first)),
        "the first set stores its value"
    );
    assert!(
        !slot.set(Arc::new(2)),
        "a second set must be refused, leaving the first value in place"
    );
    let held = slot.get().expect("the slot keeps the first value");
    assert_eq!(*held, 1);
    assert!(
        Arc::ptr_eq(&held, &first),
        "the slot hands out the first Arc, so threads holding it see the same service"
    );
}

#[test]
#[serial]
fn fresh_context_has_plain_services() {
    let temp = tempfile::tempdir().unwrap();
    let ctx = PlanContext::for_test(temp.path());
    let services = ctx.services();
    let run_jobs = Arc::clone(services.run_jobs());
    let dashboard = Arc::clone(services.dashboard());
    let validation = Arc::clone(services.validation());
    assert!(Arc::ptr_eq(&run_jobs, services.run_jobs()));
    assert!(Arc::ptr_eq(&dashboard, services.dashboard()));
    assert!(Arc::ptr_eq(&validation, services.validation()));
    assert!(services.search().is_none(), "search is installed later");
    assert!(services.bridge().is_none(), "the bridge is installed later");
    assert!(
        services.text_store().is_none(),
        "the text store is installed later"
    );

    let other_temp = tempfile::tempdir().unwrap();
    let other = PlanContext::for_test(other_temp.path());
    assert!(
        !Arc::ptr_eq(&dashboard, other.services().dashboard()),
        "each context owns its dashboard; none is process-wide"
    );
    assert!(
        !Arc::ptr_eq(&run_jobs, other.services().run_jobs()),
        "each context owns its run jobs; none is process-wide"
    );
}

#[test]
#[serial]
fn install_runs_once_per_context() {
    let temp = tempfile::tempdir().unwrap();
    let ctx = PlanContext::for_test(temp.path());
    assert!(
        ctx.services().begin_install(),
        "the first install of a context proceeds"
    );
    assert!(
        !ctx.services().begin_install(),
        "a second install of the same context is refused"
    );

    let other_temp = tempfile::tempdir().unwrap();
    let other = PlanContext::for_test(other_temp.path());
    assert!(
        other.services().begin_install(),
        "the gate belongs to one context; another context installs once of its own"
    );
}

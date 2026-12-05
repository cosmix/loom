pub mod anchor;
#[cfg(test)]
mod contract_tests;
pub mod follow;
mod mentions;
mod publish;
pub mod records;
mod routes;
pub mod suggest;
pub mod summary;
pub mod threads;
pub mod views;

pub use publish::{publish_deletion, publish_thread};
pub use routes::routes;

#[cfg(test)]
#[path = "thread_tests.rs"]
mod thread_tests;

pub fn install(ctx: &std::sync::Arc<crate::plan_server::context::PlanContext>) {
    if ctx.is_hosted() {
        follow::start(ctx);
    }
}

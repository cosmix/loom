//! One module per test runner, each exposing `pub static ADAPTER`.
//! Registering an adapter is a `mod` item plus one identifier in the `adapters!` list below.

use super::TestRunnerAdapter;

// Plain items: the contract collector does not see modules a macro declares.
mod bun_test;
mod cargo_nextest;
mod cargo_test;
mod ctest;
mod dart_test;
mod dotnet_test;
mod flutter_test;
mod go_test;
mod gradle;
mod jest;
mod maven;
mod minitest;
mod mix_test;
mod mocha;
mod node_test;
mod pest;
mod phpunit;
mod pytest;
mod rspec;
mod sbt;
mod swift_test;
mod unittest;
mod vitest;

/// Collects each listed adapter module's `ADAPTER` into `ALL`.
macro_rules! adapters {
    ($($adapter:ident),+ $(,)?) => {
        /// Every registered adapter, in registration order.
        pub(super) static ALL: &[&dyn TestRunnerAdapter] = &[$(&$adapter::ADAPTER),+];
    };
}

adapters!(
    cargo_test,
    go_test,
    pytest,
    unittest,
    vitest,
    jest,
    mocha,
    bun_test,
    node_test,
    ctest,
    dart_test,
    flutter_test,
    dotnet_test,
    minitest,
    cargo_nextest,
    gradle,
    maven,
    sbt,
    rspec,
    phpunit,
    pest,
    swift_test,
    mix_test,
);

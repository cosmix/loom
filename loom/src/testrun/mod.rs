//! Test-runner adapters.
//!
//! An adapter knows one test runner: it recognises the runner's command line,
//! builds the commands that run one test or a selection, and reads a run's
//! output into a [`RunSummary`] that [`classify`] turns into a [`RunOutcome`].
//! Each adapter lives in `adapters/`; [`registry`] lists them and finds the one
//! a shell command invokes. [`recognize`] holds the argv and output helpers the
//! adapters share; [`command`] the quoting and selection helpers their
//! commands are built with.

use std::path::Path;

mod accounting;
#[cfg(test)]
mod accounting_tests;
mod adapters;
pub mod command;
mod environment;
mod failed;
#[cfg(test)]
mod fixture_support;
mod go_events;
pub mod languages;
mod libtest;
mod outcome;
pub mod recognize;
pub mod registry;
pub mod rerun;
mod rerun_argv;
#[cfg(test)]
mod rerun_tests;
#[cfg(test)]
mod tests;
mod unfinished;
#[cfg(test)]
mod unfinished_tests;
mod unresolved;
#[cfg(test)]
mod vitest_title_contract_tests;

pub use outcome::classify;
pub(crate) use unresolved::unresolved_package;

/// The captured output of one test command.
#[derive(Debug, Clone, Copy)]
pub struct RunOutput<'a> {
    pub stdout: &'a str,
    pub stderr: &'a str,
    /// `None` when the process ended without an exit code (killed by a signal).
    pub exit_code: Option<i32>,
}

/// What an adapter read from a run's output. A `None` count means the output
/// did not report it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunSummary {
    /// Tests that actually ran (passed + failed).
    pub executed: Option<u64>,
    pub passed: Option<u64>,
    pub failed: Option<u64>,
    pub skipped: Option<u64>,
    /// Compilation or collection failed before tests ran.
    pub build_failed: bool,
}

/// The verdict on one run; see [`classify`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    Passed,
    Failed,
    BuildFailed,
    /// The filter matched no test: zero tests ran.
    NotSelected,
    /// The output said nothing the adapter could read; the exit code decides.
    Unparsed,
}

/// What a stopped run's output says about the tests it left running
/// ([`registry::unfinished_tests`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunningTests {
    /// The command runs a test runner whose output loom cannot read for the
    /// tests still running.
    Unknown,
    /// The tests the output shows started and not finished; empty when it
    /// names none.
    Named(Vec<String>),
}

/// A test to select: the file declaring it and, when known, its name in the
/// form the adapter's runner filters by (DESIGN D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestTarget {
    pub file: String,
    pub name: Option<String>,
}

/// The cargo target that compiles a contract's test file. A scoped run builds
/// and runs that one target instead of every target of the package.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TargetScope {
    /// The package's library target (`--lib`).
    Lib,
    /// A binary target by name (`--bin <name>`).
    Bin(String),
    /// An integration test target by name (`--test <name>`).
    Test(String),
}

impl TargetScope {
    /// The cargo selector words for this target, each quoted for the shell.
    pub fn cargo_flags(&self) -> String {
        match self {
            Self::Lib => "--lib".to_string(),
            Self::Bin(name) => format!("--bin {}", command::shell_word(name)),
            Self::Test(name) => format!("--test {}", command::shell_word(name)),
        }
    }
}

/// How a runner's selection names its tests.
#[derive(Debug, Clone, Copy)]
pub enum SelectionNames {
    /// By the file declaring them: each target's `name` is unset.
    Files,
    /// By libtest path (`module::test`): [`TestRunnerAdapter::select_command`]
    /// takes one target per test function, each with its `name` set and its
    /// `file` the crate root the path starts at. A path starts at a crate
    /// root; `is_crate_root` says whether a file, relative to its package,
    /// is one.
    LibtestPaths { is_crate_root: fn(&Path) -> bool },
}

/// Adapters whose `failed_tests` parser was written from the runner's documented
/// output and has not been run against the runner. Remove a name here, and the
/// "Unproven:" line at the top of its `adapters/<stem>/failed.rs`, when a real
/// capture of that runner's failure output is among its fixtures.
pub const UNPROVEN_FAILED_PARSERS: [&str; 8] = [
    "rspec",
    "gradle",
    "maven",
    "sbt",
    "phpunit",
    "pest",
    "swift-test",
    "mix-test",
];

/// First words of the note a gate outcome's summary carries, as its second line,
/// for a rerun by name that rests on such a parser. For a reader only: the
/// history line and the report take the fact from `CriterionFact::unproven`.
pub const UNPROVEN_RERUN_MARK: &str = "rerun by name from an unproven parser";

/// One test runner. Each implementation is a unit struct exposed as
/// `pub static ADAPTER` from its module in `adapters/`.
pub trait TestRunnerAdapter: Sync {
    /// The adapter's name, e.g. `cargo-test`.
    fn name(&self) -> &'static str;

    /// The language profile the runner's tests are written in (DESIGN D6).
    fn language(&self) -> &'static str;

    /// Whether `argv`, the words of one simple command with any runner
    /// prefixes (`env`, `bunx`, `uv run`, ...) still in place, runs this runner.
    fn recognizes(&self, argv: &[String]) -> bool;

    /// Whether `argv` is recognised and runs the whole suite: no test-name,
    /// file or target filter.
    fn is_full_run(&self, argv: &[String]) -> bool;

    /// The shell command that runs test `test` declared in `file`, run with
    /// `package_dir` as its cwd. For JavaScript, Dart and Flutter runners,
    /// `test` is the full runner-visible name, including enclosing suite names.
    /// Vitest joins nested titles with ` > `; Bun, Jest and Mocha use spaces.
    /// PHPUnit filters on `Class::method` plus ` with data set "name"` for a
    /// named data set; this differs from its `--list-tests` display. Pest
    /// filters on the printable ``Class::`suite` → it title`` form, not its
    /// generated `__pest_evaluable` method name. RSpec uses the full nested
    /// example description. Swift XCTest expects `Module.Case/method`.
    fn single_test_command(&self, file: &str, test: &str, package_dir: &Path) -> String;

    /// [`Self::single_test_command`] restricted to the build target `scope`.
    /// Only runners that can name a build target override it; every other
    /// runner ignores the scope.
    fn scoped_test_command(
        &self,
        _scope: &TargetScope,
        file: &str,
        test: &str,
        package_dir: &Path,
    ) -> String {
        self.single_test_command(file, test, package_dir)
    }

    /// Files whose presence makes a directory the one this runner must run
    /// from, because the runner reads its configuration or finds its project
    /// in its cwd. A `*.ext` entry matches any file with that extension. A
    /// contract runs from the nearest ancestor of its file holding one; an
    /// empty list keeps the stage's working directory.
    fn run_root_markers(&self) -> &'static [&'static str] {
        &[]
    }

    /// How a selection names the tests it runs ([`SelectionNames`]).
    fn selection_names(&self) -> SelectionNames {
        SelectionNames::Files
    }

    /// The installed directory a run in `package_dir` needs, found there or
    /// in an ancestor up to `root`, when the package uses one. The confined
    /// runner denies the network, so a run without it cannot build it and
    /// proves nothing. `None` when the run needs no installed environment.
    fn required_environment(&self, _root: &Path, _package_dir: &Path) -> Option<&'static str> {
        None
    }

    /// One shell command running every target, or `None` when the runner
    /// cannot select tests by file or name.
    fn select_command(&self, targets: &[TestTarget], package_dir: &Path) -> Option<String>;

    /// [`Self::select_command`] for targets that all belong to the build
    /// target `scope`. `None` when the runner cannot name a build target, or
    /// none of `targets` is named; the caller then selects those targets
    /// unscoped, together, so a runner that cannot scope still runs one
    /// command.
    fn scoped_select_command(
        &self,
        _scope: &TargetScope,
        _targets: &[TestTarget],
        _package_dir: &Path,
    ) -> Option<String> {
        None
    }

    /// Read the counts and the build status from a run's output.
    fn parse(&self, out: &RunOutput<'_>) -> RunSummary;

    /// Whether `out` shows the compiler or loader rejecting the code, so that
    /// another contract building the same code would fail the same way. A
    /// failure of the run itself (a killed compiler, a missing subcommand) is
    /// not a rejection. Defaults to the runner's own `build_failed`.
    fn compile_rejected(&self, out: &RunOutput<'_>) -> bool {
        self.parse(out).build_failed
    }

    /// The tests a stopped run's output shows started and not finished, or
    /// `None` when this runner's output does not show it. An empty list means
    /// the output names none still running. A runner whose output names a
    /// test only once it finished keeps this default.
    fn unfinished_tests(&self, _out: &RunOutput<'_>) -> Option<Vec<String>> {
        None
    }

    /// The tests a finished run's output names failed, or `None` when this
    /// runner's output does not name them or names none. A runner whose
    /// default output names no failed test on a line of its own keeps this
    /// default; the gate then shows the end of the output instead.
    fn failed_tests(&self, _out: &RunOutput<'_>) -> Option<Vec<String>> {
        None
    }

    /// Whether this adapter's `failed_tests` was proven against real output of its
    /// runner. `false` for the adapters in [`UNPROVEN_FAILED_PARSERS`]: a rerun by
    /// name that rests on them is marked in the gate report and counted.
    fn failed_tests_proven(&self) -> bool {
        !UNPROVEN_FAILED_PARSERS.contains(&self.name())
    }

    /// Whether `names`, read by [`Self::failed_tests`], account for every
    /// failure of the run of `argv` that `out` shows, so that running them
    /// alone loses none. An override wants evidence in `out` that the run
    /// reached its end and every other test passed: output it cannot read
    /// answers `false`. Defaults to the runner's failed count equalling the
    /// number of names with no test left unfinished; a runner that gives no
    /// failed count never accounts for one.
    fn names_every_failure(&self, _argv: &[String], out: &RunOutput<'_>, names: &[String]) -> bool {
        accounting::counted(self.parse(out).failed, names.len())
            && accounting::none_unfinished(self.unfinished_tests(out))
    }

    /// How many tests a run of `names` alone counts as executed when all of
    /// them run. Defaults to one for each name.
    fn counted_tests(&self, names: &[String]) -> usize {
        names.len()
    }

    /// The criterion's own argv narrowed to the failed tests, keeping every
    /// other argument. If the runner cannot name them, returns `None` and the
    /// caller runs the whole command.
    fn failed_only_argv(&self, _argv: &[String], _failed: &[String]) -> Option<Vec<String>> {
        None
    }

    /// The names of the tests this output reports as run and passed, in the form
    /// `select_command` takes them; `None` when the adapter cannot tell.
    fn passed_tests(&self, _out: &RunOutput<'_>) -> Option<Vec<String>> {
        None
    }
}

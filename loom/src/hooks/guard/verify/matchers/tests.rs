use super::{check_command, Role, VERIFY_PROGRAMS};
use crate::parser::shell_lex::parse;

/// One blocked sample per program arm, with the program it runs when the outer
/// one only launches another.
const PROGRAM_SAMPLES: &[(&str, Option<&str>)] = &[
    ("cargo test", None),
    ("go test ./...", None),
    ("pytest", None),
    ("tsc", None),
    ("eslint .", None),
    ("make test", None),
    ("sbt test", None),
    ("rake test", None),
    ("rails test", None),
    ("dotnet test", None),
    ("swift test", None),
    ("mvn test", None),
    ("./mvnw verify", None),
    ("gradle test", None),
    ("./gradlew test", None),
    ("dart test", None),
    ("flutter test", None),
    ("mix test", None),
    ("node --test", None),
    ("vitest run", None),
    ("jest", None),
    ("mocha", None),
    ("rspec", None),
    ("vendor/bin/phpunit", None),
    ("pest", None),
    ("ctest", None),
    ("unittest", None),
    ("npm test", None),
    ("bun test", None),
    ("pnpm run lint", None),
    ("yarn test", None),
    ("uv run pytest", Some("pytest")),
    ("python -m unittest", Some("unittest")),
    ("bundle exec rspec", Some("rspec")),
    ("php vendor/bin/pest", Some("pest")),
];

#[test]
fn every_recognised_program_is_listed() {
    for (sample, nested) in PROGRAM_SAMPLES {
        let parsed = parse(sample).unwrap_or_else(|error| panic!("{sample}: {error}"));
        let command = &parsed.commands[0];
        assert!(
            check_command(Role::Subagent, command).is_some(),
            "{sample:?} is not recognised"
        );
        for program in command.program().into_iter().chain(*nested) {
            let program = program.to_ascii_lowercase();
            assert!(
                VERIFY_PROGRAMS.contains(&program.as_str()),
                "{sample:?}: {program} is missing from VERIFY_PROGRAMS"
            );
        }
    }
    for program in VERIFY_PROGRAMS {
        assert_eq!(*program, program.to_ascii_lowercase());
    }
}

fn subagent_cases(blocked: &[&str], allowed: &[&str]) {
    for (commands, expected) in [(blocked, true), (allowed, false)] {
        for command in commands {
            let parsed = parse(command).unwrap_or_else(|error| panic!("{command}: {error}"));
            let hit = parsed
                .commands
                .iter()
                .any(|command| check_command(Role::Subagent, command).is_some());
            assert_eq!(hit, expected, "{command:?}");
        }
    }
}

#[test]
fn cargo_test() {
    subagent_cases(
        &[
            "cargo test",
            "cargo +nightly test",
            "cargo test --manifest-path loom/Cargo.toml",
            "cargo test --all",
            "cargo test --all -p loom",
            "cargo test --workspace",
            "cargo test --all-targets",
            "cargo test --doc",
            "cargo test -- --no-run",
        ],
        &[
            "cargo test signals::",
            "cargo test --manifest-path loom/Cargo.toml --test integration hooks_",
            "cargo test -p loom",
            "cargo test -p loom --all",
            "cargo test --lib --no-run",
            "cargo test --features tracing --bin loom",
            "cargo test -- --exact signals::one",
        ],
    );
}

#[test]
fn cargo_nextest() {
    subagent_cases(
        &["cargo nextest run", "cargo nextest r"],
        &[
            "cargo nextest list",
            "cargo nextest r login::",
            "cargo nextest run -E 'test(login)'",
            "cargo nextest run --filterset 'test(login)'",
            "cargo nextest run --filter-expr='test(login)'",
            "cargo nextest run --partition count:1/2",
        ],
    );
}

#[test]
fn cargo_lint_format_and_compile() {
    subagent_cases(
        &[
            "cargo clippy",
            "cargo fmt",
            "cargo fmt --all",
            "cargo fmt -- src/a.rs",
            "cargo fmt --check",
        ],
        &["cargo build", "cargo check --lib --tests"],
    );
}

#[test]
fn node_package_scripts() {
    subagent_cases(
        &[
            "npm test",
            "npm run-script test",
            "bun test",
            "bun run lint",
            "bun run typecheck",
            "pnpm run lint",
            "yarn typecheck",
        ],
        &[
            "npm run build",
            "npm run lint -- src/a.js",
            "bun run build",
            "bun test src/a.test.ts",
            "bun test --test-name-pattern=login",
            "pnpm run typecheck --package web",
        ],
    );
}

#[test]
fn tsc() {
    subagent_cases(
        &[
            "tsc",
            "tsc -p .",
            "tsc --project tsconfig.json",
            "tsc -b",
            "tsc --build",
            "tsc -w",
            "tsc --noEmit -w",
            "tsc --noEmit --WATCH",
            "tsc --noEmit false -p .",
            "tsc --outDir output",
        ],
        &[
            "tsc src/a.ts",
            "tsc --outDir output src/a.ts",
            "tsc --noEmit",
            "tsc -b --noEmit",
            "bunx tsc --noEmit -p .",
            "node_modules/.bin/tsc --noEmit",
            "tsc --noemit",
        ],
    );
}

#[test]
fn eslint() {
    subagent_cases(
        &[
            "eslint",
            "eslint .",
            "eslint '*'",
            "eslint '**'",
            "eslint '**/*'",
            "eslint --ext .ts --config eslint.config.js",
        ],
        &["eslint src/a.ts", "eslint --ext .ts 'src/**/*'"],
    );
}

#[test]
fn make() {
    subagent_cases(
        &[
            "make test",
            "make build",
            "make check",
            "make -C src -j 4 lint",
        ],
        &["make", "make docs", "make docs > test", "make -f test docs"],
    );
}

#[test]
fn go_test() {
    subagent_cases(
        &[
            "go test",
            "go test .",
            "go test ./",
            "go test -v",
            "go test ./...",
            "go test -v ./...",
            "go test all",
            "go test ./pkg ...",
            "go test -bench . -benchtime 1s",
            "go test ./... -bench=. -benchtime=1s",
        ],
        &[
            "go test ./pkg",
            "go test -v ./pkg",
            "go test ./pkg/...",
            "go test -run TestLogin ./...",
            "go test -run TestLogin",
            "go test -bench . -run TestLogin",
            "go test -skip=TestLogin ./...",
            "go test -test.run=TestLogin ./...",
            "go test -test.skip TestSlow ./...",
            "go test -fuzz FuzzLogin",
            "go test -list=TestLogin",
        ],
    );
}

#[test]
fn go_build_and_vet() {
    subagent_cases(
        &[
            "go build ./...",
            "go build ./... && cargo build",
            "go vet ./...",
        ],
        &["go build", "go vet", "go build ./pkg/...", "go vet ./pkg"],
    );
}

#[test]
fn pytest() {
    subagent_cases(
        &[
            "pytest",
            "/usr/bin/pytest",
            "python -m pytest",
            "python3.12 -m pytest",
        ],
        &[
            "pytest tests/test_foo.py",
            "pytest -m smoke",
            "pytest -k login",
        ],
    );
}

#[test]
fn uv_run() {
    subagent_cases(
        &[
            "uv run pytest",
            "uv run --with pytest --python 3.12 --project path pytest",
            "uv run python -m unittest",
        ],
        &[
            "uv run pytest -k login",
            "uv run pytest tests/test_a.py",
            "uv run python -m unittest tests.test_login",
            "uv tool run pytest",
            "uv run --with pytest",
        ],
    );
}

#[test]
fn unittest() {
    subagent_cases(
        &[
            "unittest",
            "python -m unittest",
            "python3 -m unittest discover",
        ],
        &[
            "unittest tests.test_login",
            "python -m unittest tests.test_login",
            "python -m unittest discover -s tests",
            "python3 -m unittest -k login",
            "unittest discover --pattern=test_login.py",
        ],
    );
}

#[test]
fn js_test_runners() {
    subagent_cases(
        &[
            "vitest run",
            "vitest watch",
            "bunx vitest run",
            "pnpm exec vitest run",
            "pnpm dlx vitest run",
            "jest",
            "npx jest",
            "yarn jest",
            "mocha --reporter dot",
            "mocha",
            "node --test",
        ],
        &[
            "vitest run -t login",
            "bunx vitest run src/a.test.ts",
            "pnpm exec vitest run src/a.test.ts",
            "npx jest --testNamePattern=login",
            "jest --testPathPattern=login",
            "mocha --grep login",
            "node --test test/a.test.js",
            "node --test --test-only",
            "node script.js",
        ],
    );
}

#[test]
fn ruby() {
    subagent_cases(
        &[
            "rake test",
            "rails test",
            "bin/rails test",
            "bundle exec rake test",
            "rspec",
            "bundle exec rspec",
        ],
        &[
            "rake test TEST=test/a_test.rb",
            "rake test TESTOPTS='--name login'",
            "TEST=test/a_test.rb rake test",
            "TESTOPTS='--name login' rake test",
            "env TEST=test/a_test.rb bundle exec rake test",
            "rails test test/models/user_test.rb",
            "rails test -n test_login",
            "rails test --name=test_login",
            "bundle exec rails test test/a_test.rb",
            "ruby -Itest test/a_test.rb",
            "rspec spec/a_spec.rb",
            "rspec -e login",
            "bundle exec rspec spec/a_spec.rb",
        ],
    );
}

#[test]
fn php() {
    subagent_cases(
        &[
            "vendor/bin/phpunit",
            "pest",
            "vendor/bin/pest --parallel",
            "php vendor/bin/phpunit",
            "php vendor/bin/pest",
        ],
        &[
            "vendor/bin/phpunit --filter testLogin",
            "pest tests/Unit/LoginTest.php",
            "vendor/bin/pest --filter login",
            "php vendor/bin/pest --group smoke",
            "php vendor/bin/phpunit --filter testLogin",
            "phpunit --testsuite unit",
            "pest --exclude-group slow",
        ],
    );
}

#[test]
fn jvm() {
    subagent_cases(
        &[
            "mvn clean test",
            "./mvnw verify",
            "gradle clean test",
            "./gradlew test",
            "sbt test",
            "sbt clean test",
            "sbt app/test",
            "sbt 'app/test'",
        ],
        &[
            "mvn test -Dtest=LoginTest",
            "mvn package",
            "./gradlew test --tests LoginTest",
            "gradle build",
            "sbt testOnly com.acme.LoginSpec",
            r#"sbt "testOnly com.acme.LoginSpec""#,
            "sbt app/testOnly com.acme.LoginSpec",
            "sbt test 'testQuick com.acme.LoginSpec'",
            "sbt compile",
        ],
    );
}

#[test]
fn platform_runners() {
    subagent_cases(
        &[
            "dotnet test",
            "ctest --output-on-failure",
            "swift test",
            "dart test",
            "dart run test",
            "flutter test",
            "mix test",
        ],
        &[
            "dotnet test --filter Name~Login",
            "dotnet build",
            "ctest -R login",
            "swift test --filter LoginTests",
            "dart test test/a_test.dart",
            "dart run test test/a_test.dart",
            "dart run test --tags=unit",
            "flutter test --name login",
            "mix test test/a_test.exs",
            "mix test --only unit",
        ],
    );
}

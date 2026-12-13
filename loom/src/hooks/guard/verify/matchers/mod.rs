//! Scope checks for the verification runners recognized by the guard.

mod cargo;
mod go;
mod node;
mod runners;
#[cfg(test)]
mod tests;

use crate::parser::shell_lex::{Command, Word};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Main,
    Subagent,
}

pub(crate) struct Hit;

/// Every program name `check_program` and its helpers recognise, lowercase.
/// Versioned names such as `python3.11` contain `python`. The entry point reads
/// this list to decide whether an unparsable command can name a runner, so a new
/// matcher arm adds its program here.
pub(crate) const VERIFY_PROGRAMS: &[&str] = &[
    "python", "bundle", "php", "uv", "npm", "bun", "pnpm", "yarn", "cargo", "go", "pytest", "tsc",
    "eslint", "make", "sbt", "rake", "rails", "dotnet", "swift", "mvn", "mvnw", "gradle",
    "gradlew", "dart", "flutter", "mix", "node", "vitest", "jest", "mocha", "rspec", "phpunit",
    "pest", "ctest", "unittest",
];

pub(crate) fn check_command(role: Role, command: &Command) -> Option<Hit> {
    let program = command.program()?;
    let args = command.args();
    // Rake and Rails can take their test selector from a leading assignment.
    let prefix = &command.words[..command.words.len() - args.len() - 1];
    let test_assigned = prefix
        .iter()
        .any(|word| matches!(word.assignment_name(), Some("TEST" | "TESTOPTS")));
    check_program(role, program, args, test_assigned)
}

fn check_program<'a>(
    role: Role,
    mut program: &'a str,
    mut args: &'a [Word],
    test_assigned: bool,
) -> Option<Hit> {
    loop {
        let nested = match program {
            "python" => after_verb(args, "-m")?,
            name if versioned_python(name) => after_verb(args, "-m")?,
            "bundle" => after_verb(args, "exec")?,
            "php" => args
                .first()
                .filter(|word| matches!(word.command_name(), "pest" | "phpunit"))
                .map(|_| args)?,
            "uv" => positional_words(after_verb(args, "run")?, UV_VALUE_OPTIONS),
            "npm" | "bun" | "pnpm" | "yarn" => {
                let script = node::package_script(args);
                match first(script) {
                    "vitest" | "jest" | "mocha" | "rspec" | "phpunit" | "ctest" => script,
                    _ => return node::package_blocks(role, script).then_some(Hit),
                }
            }
            _ => return direct_blocks(role, program, args, test_assigned).then_some(Hit),
        };
        let (word, rest) = nested.split_first()?;
        program = word.command_name();
        args = rest;
    }
}

fn direct_blocks(role: Role, program: &str, args: &[Word], test_assigned: bool) -> bool {
    match program {
        "cargo" => cargo::blocks(role, args),
        "go" => go::blocks(role, args),
        "pytest" => !scoped(args),
        "tsc" => role == Role::Subagent && node::tsc_blocks(args),
        "eslint" => role == Role::Subagent && node::eslint_blocks(args),
        "make" => role == Role::Subagent && has_goal(args, &["test", "build", "check", "lint"]),
        "sbt" => runners::sbt_blocks(args),
        "rake" | "rails" => {
            !test_assigned && after_verb(args, "test").is_some_and(runners::ruby_test_blocks)
        }
        _ => runners::blocks(program, args),
    }
}

fn first(args: &[Word]) -> &str {
    args.first().map_or("", |word| word.value.as_str())
}

fn after_verb<'a>(args: &'a [Word], verb: &str) -> Option<&'a [Word]> {
    let (word, rest) = args.split_first()?;
    (word.value == verb).then_some(rest)
}

fn versioned_python(program: &str) -> bool {
    program
        .strip_prefix("python")
        .and_then(|suffix| suffix.as_bytes().first())
        .is_some_and(u8::is_ascii_digit)
}

const UV_VALUE_OPTIONS: &[&str] = &[
    "--with",
    "--python",
    "-p",
    "--project",
    "--directory",
    "--group",
    "--extra",
];

fn positional_words<'a>(args: &'a [Word], value_options: &'static [&'static str]) -> &'a [Word] {
    unconsumed(args, value_options)
        .find(|(_, word)| !word.starts_with('-'))
        .map_or(&[], |(index, _)| &args[index..])
}

fn positional<'a>(args: &'a [Word], value_options: &'static [&'static str]) -> &'a str {
    first(positional_words(args, value_options))
}

fn has_goal(args: &[Word], goals: &[&str]) -> bool {
    unconsumed(args, &["-j", "-C", "-f", "--directory"]).any(|(_, word)| goals.contains(&word))
}

/// Skip options that consume a separate value, along with that value.
fn unconsumed<'a>(
    args: &'a [Word],
    value_options: &'static [&'static str],
) -> impl Iterator<Item = (usize, &'a str)> {
    let mut words = args.iter().enumerate();
    std::iter::from_fn(move || {
        while let Some((index, word)) = words.next() {
            if value_options.contains(&word.value.as_str()) {
                words.next();
            } else {
                return Some((index, word.value.as_str()));
            }
        }
        None
    })
}

/// A trailing `*` in a pattern matches any suffix.
fn matches_pattern(value: &str, patterns: &[&str]) -> bool {
    patterns
        .iter()
        .any(|pattern| match pattern.strip_suffix('*') {
            Some(prefix) => value.starts_with(prefix),
            None => value == *pattern,
        })
}

fn has_option(args: &[Word], patterns: &[&str]) -> bool {
    args.iter()
        .any(|word| matches_pattern(&word.value, patterns))
}

fn scoped(args: &[Word]) -> bool {
    const SCOPE: &[&str] = &[
        "--test",
        "--test=*",
        "--bin",
        "--bin=*",
        "--example",
        "--example=*",
        "--bench",
        "--bench=*",
        "-p",
        "--package",
        "--package=*",
        "-k",
        "-m",
        "--test-name-pattern",
        "--test-name-pattern=*",
    ];
    const VALUE_OPTIONS: &[&str] = &[
        "--manifest-path",
        "--target-dir",
        "--features",
        "-F",
        "--target",
        "--profile",
        "--color",
        "--message-format",
        "--config",
        "-j",
        "--jobs",
    ];
    for (_, word) in unconsumed(args, VALUE_OPTIONS) {
        if matches!(word, "--all" | "--workspace" | "--all-targets" | "--doc") {
            return false;
        }
        if !word.starts_with('-') || matches_pattern(word, SCOPE) {
            return true;
        }
    }
    false
}

//! A JavaScript run's report that a bare package specifier did not resolve.
//!
//! Node, jest and vite print the specifier they could not resolve. A bare one
//! (`zod`, `@scope/pkg`) names a package the run directory cannot see; a
//! relative or absolute one names a file, which a contract's red expects to be
//! missing until the stage writes it.

use std::sync::LazyLock;

use regex::Regex;

use super::recognize::{pattern, strip_ansi};

/// Node's `Cannot find package|module '<name>'` and vite's
/// `Failed to resolve import "<name>"`; the name is the one capture that matched.
static SPECIFIER: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?:Cannot find (?:package|module) '([^'\r\n]+)'|Failed to resolve import "([^"\r\n]+)")"#,
    )
});

/// The bare package name the output reports as unresolvable, or `None`.
pub(crate) fn unresolved_package(stdout: &str, stderr: &str) -> Option<String> {
    let output = format!("{stderr}\n{stdout}");
    let output = strip_ansi(&output);
    SPECIFIER
        .captures_iter(&output)
        .filter_map(|captures| captures.get(1).or_else(|| captures.get(2)))
        .map(|name| name.as_str())
        .find(|name| can_be_package(name))
        .map(str::to_string)
}

/// Whether `name` can be a package: `.` and `/` start a path, and `@/`, `~`,
/// `#` and `$` start a project's path alias, which no registry name does.
fn can_be_package(name: &str) -> bool {
    !(name.starts_with(['.', '/', '~', '#', '$']) || name.starts_with("@/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_package_is_reported_in_each_form() {
        for (stdout, stderr, name) in [
            (
                "",
                "Error: Cannot find package 'zod' imported from /w/a.ts",
                "zod",
            ),
            (
                "Cannot find module 'lodash' from 'src/a.test.js'",
                "",
                "lodash",
            ),
            (
                "",
                "Error: Failed to resolve import \"@scope/pkg\" from \"src/a.ts\".",
                "@scope/pkg",
            ),
            (
                "",
                "\u{1b}[31mCannot find package '\u{1b}[1mzod\u{1b}[22m'\u{1b}[39m",
                "zod",
            ),
        ] {
            assert_eq!(
                unresolved_package(stdout, stderr).as_deref(),
                Some(name),
                "{stdout}{stderr}"
            );
        }
    }

    #[test]
    fn a_relative_or_absolute_specifier_is_not_a_package() {
        for output in [
            "Cannot find module './util'",
            "Cannot find module '/abs/x'",
            "Failed to resolve import \"../x\" from \"src/a.ts\"",
            "Cannot find module '@/x'",
            "Cannot find module '~/x'",
            "Cannot find package '#x'",
            "Failed to resolve import \"$lib/x\" from \"src/a.ts\"",
        ] {
            assert_eq!(unresolved_package("", output), None, "{output}");
        }
    }

    #[test]
    fn a_bare_package_after_a_relative_specifier_is_still_reported() {
        let output = "Cannot find module './util'\nCannot find package 'zod'";

        assert_eq!(unresolved_package(output, "").as_deref(), Some("zod"));
    }
}

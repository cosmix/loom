//! Runner-specific rules for narrowing a criterion's argv to failed tests.

use super::command::{distinct, exact_title_regex, regex_literal};
use super::recognize::{self, has_flag, split_double_dash};

fn split_args(argv: &[String], words: &[&str]) -> Option<(Vec<String>, Vec<String>)> {
    let args = recognize::command_args(argv, words)?;
    let head = argv[..argv.len() - args.len()].to_vec();
    Some((head, args))
}

fn operand_indices(args: &[String], value_flags: &[&str]) -> Vec<usize> {
    let mut operands = Vec::new();
    let mut words = args.iter().enumerate();
    while let Some((index, word)) = words.next() {
        if !word.starts_with('-') {
            operands.push(index);
        } else if value_flags.contains(&word.as_str()) {
            words.next();
        }
    }
    operands
}

fn without_operands<'a>(
    args: &'a [String],
    value_flags: &[&str],
) -> impl Iterator<Item = &'a String> {
    let operands = operand_indices(args, value_flags);
    args.iter()
        .enumerate()
        .filter_map(move |(index, word)| (!operands.contains(&index)).then_some(word))
}

fn valid_names(failed: &[String]) -> bool {
    !failed.is_empty() && failed.iter().all(|name| !name.contains(['\n', '\0']))
}

/// Jest and vitest report a suite that failed to load under this title; it is
/// not a test and no title pattern can select it.
fn names_a_suite_failure(failed: &[String]) -> bool {
    failed
        .iter()
        .any(|name| name.contains("Test suite failed to run"))
}

pub(in crate::testrun) fn pytest(
    argv: &[String],
    failed: &[String],
    value_flags: &[&str],
) -> Option<Vec<String>> {
    // pytest reads an `@file` word as more arguments.
    if !valid_names(failed) || failed.iter().any(|name| name.starts_with(['-', '@'])) {
        return None;
    }
    let (mut head, args) = split_args(argv, &["pytest"])?;
    if args.iter().any(|word| word == "--") {
        return None;
    }
    head.extend(without_operands(&args, value_flags).cloned());
    head.extend_from_slice(failed);
    Some(head)
}

pub(in crate::testrun) fn go_test(
    argv: &[String],
    failed: &[String],
    value_flags: &[&str],
) -> Option<Vec<String>> {
    if !valid_names(failed) {
        return None;
    }
    let (mut head, args) = split_args(argv, &["go", "test"])?;
    let other_modes = [
        "-fuzz",
        "-list",
        "-bench",
        "-test.fuzz",
        "-test.list",
        "-test.bench",
    ];
    if other_modes.iter().any(|flag| has_flag(&args, flag)) {
        return None;
    }
    let mut args = args.into_iter();
    while let Some(word) = args.next() {
        match word.as_str() {
            "-run" | "-test.run" => {
                args.next();
            }
            word if word.starts_with("-run=") || word.starts_with("-test.run=") => {}
            _ => {
                let takes_value = value_flags.contains(&word.as_str());
                head.push(word);
                if takes_value {
                    head.extend(args.next());
                }
            }
        }
    }
    head.extend(["-run".into(), go_pattern(failed)]);
    Some(head)
}

fn go_pattern(failed: &[String]) -> String {
    // Keep a reported parent whole when its failure was caused by a subtest.
    let names: Vec<Vec<&str>> = failed
        .iter()
        .filter(|name| {
            !failed.iter().any(|parent| {
                name.strip_prefix(parent.as_str())
                    .is_some_and(|tail| tail.starts_with('/'))
            })
        })
        .map(|name| name.split('/').collect())
        .collect();
    let first = &names[0];
    let same_shape = names
        .iter()
        .all(|name| name[0] == first[0] && name.len() == first.len());
    let levels = if same_shape { first.len() } else { 1 };
    (0..levels)
        .map(|level| {
            let segments = distinct(names.iter().map(|name| name[level]));
            let patterns: Vec<_> = segments.into_iter().map(regex_literal).collect();
            format!("^({})$", patterns.join("|"))
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn has_title_pattern(args: &[String]) -> bool {
    args.iter().any(|word| word == "-t") || has_flag(args, "--testNamePattern")
}

pub(in crate::testrun) fn jest(
    argv: &[String],
    failed: &[String],
    _value_flags: &[&str],
) -> Option<Vec<String>> {
    if !valid_names(failed) || names_a_suite_failure(failed) {
        return None;
    }
    let (_, args) = split_args(argv, &["jest"])?;
    if has_title_pattern(&args) {
        return None;
    }
    let patterns: Vec<_> = failed
        .iter()
        .map(|name| regex_literal(&name.replace(" › ", " ")))
        .collect();
    let mut narrowed = argv.to_vec();
    narrowed.extend(["-t".into(), format!("^(?:{})$", patterns.join("|"))]);
    Some(narrowed)
}

pub(in crate::testrun) fn vitest(
    argv: &[String],
    failed: &[String],
    _value_flags: &[&str],
) -> Option<Vec<String>> {
    if !valid_names(failed) || names_a_suite_failure(failed) {
        return None;
    }
    let (_, args) = split_args(argv, &["vitest"])?;
    if has_title_pattern(&args) || args.first().is_some_and(|word| word == "watch") {
        return None;
    }
    let patterns = failed
        .iter()
        .map(|name| {
            name.split_once(" > ")
                .map(|(_, title)| exact_title_regex(title))
        })
        .collect::<Option<Vec<_>>>()?;
    let mut narrowed = argv.to_vec();
    narrowed.extend(["-t".into(), patterns.join("|")]);
    Some(narrowed)
}

pub(in crate::testrun) fn cargo_test(
    argv: &[String],
    failed: &[String],
    cargo_value_flags: &[&str],
    libtest_value_flags: &[&str],
) -> Option<Vec<String>> {
    if !valid_names(failed) || failed.iter().any(|name| name.starts_with('-')) {
        return None;
    }
    let (mut head, args) = split_args(argv, &["cargo", "test"])?;
    let (cargo_args, libtest_args) = split_double_dash(&args);
    head.extend(without_operands(cargo_args, cargo_value_flags).cloned());
    head.push("--".into());
    head.extend(
        without_operands(libtest_args, libtest_value_flags)
            .filter(|word| word.as_str() != "--exact")
            .cloned(),
    );
    head.push("--exact".into());
    head.extend_from_slice(failed);
    Some(head)
}

pub(in crate::testrun) fn nextest(
    argv: &[String],
    failed: &[String],
    value_flags: &[&str],
    filter_flags: &[&str],
) -> Option<Vec<String>> {
    if !valid_names(failed) {
        return None;
    }
    let (mut head, args) = split_args(argv, &["cargo", "nextest", "run"])
        .or_else(|| split_args(argv, &["cargo", "nextest", "r"]))?;
    if args.iter().any(|word| word == "--") || filter_flags.iter().any(|flag| has_flag(&args, flag))
    {
        return None;
    }
    let mut paths = Vec::new();
    for name in failed {
        let (_, path) = name.split_once(' ')?;
        if path.is_empty()
            || !path
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_:".contains(&c))
        {
            return None;
        }
        paths.push(path);
    }
    let terms: Vec<_> = distinct(paths)
        .into_iter()
        .map(|path| format!("test(={path})"))
        .collect();
    head.extend(without_operands(&args, value_flags).cloned());
    head.extend(["-E".into(), terms.join(" or ")]);
    Some(head)
}

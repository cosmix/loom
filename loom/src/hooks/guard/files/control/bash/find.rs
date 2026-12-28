//! `find` and `fd`: they read, unless an action deletes what they find or runs
//! a command that does more than read.

use std::fs;
use std::path::Path;

use super::{Command, Site, CHANGERS, READERS};
use crate::hooks::guard::files::control::surfaces::{Found, Touch};
use crate::hooks::guard::files::control::{refuse, After, Refusal};
use crate::hooks::guard::files::sensitive::shell;
use crate::parser::shell_lex::Word;

const EXEC: &[&str] = &[
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-x",
    "-X",
    "--exec",
    "--exec-batch",
];
const NAME_TESTS: &[&str] = &["-name", "-iname", "-path", "-ipath", "-wholename"];

pub(super) fn judge(site: Site, name: &str, command: &Command) -> Option<Refusal> {
    let args = command.args();
    let printed = args
        .windows(2)
        .filter(|pair| pair[0].value.starts_with("-fprint") || pair[0].value == "-fls")
        .find_map(|pair| {
            let file = &pair[1];
            site.judge(file, &file.value, Touch::WRITTEN, &After::Unknown)
        });
    if printed.is_some() || !changes(command) {
        return printed;
    }
    let names: Vec<&str> = args
        .windows(2)
        .filter(|pair| NAME_TESTS.contains(&pair[0].value.as_str()))
        .map(|pair| pair[1].value.rsplit('/').next().unwrap_or_default())
        .collect();
    let here = Word {
        raw: ".".to_owned(),
        value: ".".to_owned(),
        ..Word::default()
    };
    // fd takes its pattern first, and options anywhere.
    let mut roots: Vec<&Word> = if name == "find" {
        args.iter()
            .take_while(|word| !word.value.starts_with(['-', '(', '!']))
            .collect()
    } else {
        args.iter()
            .take_while(|word| !EXEC.contains(&word.value.as_str()))
            .filter(|word| !word.value.starts_with('-'))
            .skip(1)
            .collect()
    };
    if roots.is_empty() {
        roots.push(&here);
    }
    roots.into_iter().find_map(|root| {
        site.reached(root, &root.value, Touch::NAMED.holding(true))
            .into_iter()
            .filter(|found| names.is_empty() || selects(&names, found))
            .find_map(|found| refuse(found, &After::Text(String::new()), site.said))
    })
}

fn changes(command: &Command) -> bool {
    let args = command.args();
    let runs = args
        .iter()
        .position(|word| EXEC.contains(&word.value.as_str()));
    let run = runs.map(|at| Command {
        words: args[at + 1..].to_vec(),
        ..command.clone()
    });
    let reads = |command: &Command| {
        command.program().is_some_and(|name| {
            READERS.contains(&name)
                || (shell::NAMES_ONLY.contains(&name) && !CHANGERS.contains(&name))
        })
    };
    args.iter().any(|word| word.value == "-delete") || run.is_some_and(|run| !reads(&run))
}

/// Whether one of the name patterns selects the protected path or, for a
/// directory, a file in it.
fn selects(names: &[&str], found: &Found) -> bool {
    let path = Path::new(&found.path);
    let inside = fs::read_dir(path).into_iter().flatten().flatten();
    let files = inside.map(|entry| entry.file_name());
    path.file_name()
        .map(ToOwned::to_owned)
        .into_iter()
        .chain(files)
        .any(|file| {
            let file = file.to_string_lossy();
            names
                .iter()
                .any(|name| shell::pattern(name).is_some_and(|glob| glob.matches(&file)))
        })
}

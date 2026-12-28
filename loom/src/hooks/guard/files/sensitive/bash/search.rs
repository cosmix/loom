//! Commands whose first operand is a pattern or a script: `grep` and `rg`,
//! `sed`, `awk` and `jq`. That operand names no file, whatever it spells.

use super::super::judge::Rule;
use super::super::message::Hit;
use super::super::names::Scope;
use super::{git, operands, Site};
use crate::hooks::guard::tools::graph_answer::pattern::Tool;
use crate::parser::shell_lex::Word;

/// A program that takes a script as its first operand.
struct Filter {
    programs: &'static [&'static str],
    /// Options with the count of following words that name no file.
    values: &'static [(&'static str, usize)],
    /// Options that supply the script, so that every operand is a file.
    scripts: &'static [&'static str],
}

const FILTERS: &[Filter] = &[
    Filter {
        programs: &["sed", "gsed"],
        values: &[("-e", 1), ("--expression", 1), ("-l", 1)],
        scripts: &["-e", "--expression", "-f", "--file"],
    },
    Filter {
        programs: &["awk", "gawk", "mawk", "nawk"],
        values: &[
            ("-F", 1),
            ("-v", 1),
            ("--field-separator", 1),
            ("--assign", 1),
        ],
        scripts: &["-f", "--file"],
    },
    Filter {
        programs: &["jq", "yq", "gojq"],
        values: &[("--arg", 2), ("--argjson", 2), ("--indent", 1), ("-L", 1)],
        scripts: &["-f", "--from-file"],
    },
];

/// `jq` options naming a variable and then the file it is read from.
const NAMED_FILES: &[&str] = &["--slurpfile", "--rawfile"];

pub(super) fn handles(program: &str) -> bool {
    tool(program).is_some() || filter(program).is_some()
}

pub(super) fn judge(site: Site, program: &str, args: &[Word]) -> Option<Hit> {
    match tool(program) {
        Some(tool) => {
            let search = Search::read(tool, args);
            search
                .named(site, program, Rule::Exists)
                .or_else(|| search.walked(site, program))
        }
        None => script_operands(site, filter(program)?, args),
    }
}

/// `git grep` searches tracked files only, so it has no recursive rule.
pub(super) fn git_grep(site: Site, args: &[Word]) -> Option<Hit> {
    let search = Search::read(Tool::Grep, args);
    let paths = args.iter().position(|word| word.value == "--");
    let is_path = |word: &Word| {
        args[paths.unwrap_or(args.len())..]
            .iter()
            .any(|w| std::ptr::eq(w, word))
    };
    let mut operands = search
        .paths()
        .iter()
        .filter(|word| !git::excluding(&word.value));
    operands
        .find_map(|word| git::opened(site, word, is_path(word)))
        .or_else(|| {
            search
                .values(&["f", "file"])
                .find_map(|(word, text)| site.open(word, text, Rule::Exists))
        })
}

/// The option grammar `program` follows. `ag` shares ripgrep's short options.
fn tool(program: &str) -> Option<Tool> {
    match program {
        "rg" | "ag" => Some(Tool::Rg),
        "grep" | "egrep" | "fgrep" | "zgrep" => Some(Tool::Grep),
        _ => None,
    }
}

fn filter(program: &str) -> Option<&'static Filter> {
    FILTERS
        .iter()
        .find(|filter| filter.programs.contains(&program))
}

fn script_operands(site: Site, filter: &Filter, args: &[Word]) -> Option<Hit> {
    let mut files = Vec::new();
    let mut scripted = false;
    let mut args = args.iter();
    while let Some(word) = args.next() {
        let value = word.value.as_str();
        let name = value.split_once('=').map_or(value, |(name, _)| name);
        // `-ne` is `-n -e`; in `-es/a/b/` the script is glued on.
        let sed_script = filter.scripts.contains(&"-e")
            && value.starts_with('-')
            && !value.starts_with("--")
            && (value.ends_with('e') || value.starts_with("-e"));
        scripted |= filter.scripts.contains(&name) || sed_script;
        let skipped = filter.values.iter().find(|(flag, _)| *flag == value);
        if let Some((_, count)) = skipped {
            args.nth(count - 1);
        } else if sed_script && !value.starts_with("-e") {
            args.next();
        } else if NAMED_FILES.contains(&value) {
            args.next();
            files.extend(args.next());
        } else if value.starts_with('-') || scripted {
            files.push(word);
        } else if !matches!(value, "e" | "eval" | "ea" | "eval-all") {
            // yq takes its expression after an optional subcommand.
            scripted = true;
        }
    }
    operands::opened(site, files)
}

/// A search command's options, each with its value, and its operands.
pub(super) struct Search<'a> {
    flags: Vec<(&'a str, Option<(&'a Word, &'a str)>)>,
    operands: Vec<&'a Word>,
}

impl<'a> Search<'a> {
    fn read(tool: Tool, words: &'a [Word]) -> Self {
        let mut search = Search {
            flags: Vec::new(),
            operands: Vec::new(),
        };
        let mut words = words.iter();
        while let Some(word) = words.next() {
            let value = word.value.as_str();
            if value == "--" {
                search.operands.extend(words);
                break;
            }
            let mut next = || words.next().map(|word| (word, word.value.as_str()));
            if let Some(long) = value.strip_prefix("--") {
                let (name, inline) = long
                    .split_once('=')
                    .map_or((long, None), |(name, value)| (name, Some((word, value))));
                let takes = matches!(name, "regexp" | "file" | "ignore" | "ignore-dir")
                    || tool.long_values().contains(&name);
                let given = inline.or_else(|| takes.then(&mut next).flatten());
                search.flags.push((name, given));
            } else if let Some(cluster) = value.strip_prefix('-').filter(|c| !c.is_empty()) {
                search.cluster(tool, word, cluster, &mut next);
            } else {
                search.operands.push(word);
            }
        }
        search
    }

    /// A short cluster: the first option taking a value ends it.
    fn cluster(
        &mut self,
        tool: Tool,
        word: &'a Word,
        cluster: &'a str,
        next: &mut impl FnMut() -> Option<(&'a Word, &'a str)>,
    ) {
        for (at, flag) in cluster.char_indices() {
            let end = at + flag.len_utf8();
            let name = &cluster[at..end];
            if !matches!(flag, 'e' | 'f') && !tool.short_values().contains(flag) {
                self.flags.push((name, None));
                continue;
            }
            let rest = &cluster[end..];
            let value = if rest.is_empty() {
                next()
            } else {
                Some((word, rest))
            };
            self.flags.push((name, value));
            return;
        }
    }

    pub(super) fn has(&self, names: &[&str]) -> bool {
        self.count(names) > 0
    }

    pub(super) fn count(&self, names: &[&str]) -> usize {
        let given = self.flags.iter().filter(|(name, _)| names.contains(name));
        given.count()
    }

    pub(super) fn has_prefix(&self, prefix: &str) -> bool {
        self.flags.iter().any(|(name, _)| name.starts_with(prefix))
    }

    pub(super) fn values(
        &self,
        names: &'static [&'static str],
    ) -> impl Iterator<Item = (&'a Word, &'a str)> + '_ {
        self.flags
            .iter()
            .filter(|(name, _)| names.contains(name))
            .filter_map(|(_, value)| *value)
    }

    /// The pattern is given by an option, so that every operand is a path.
    fn pattern_option(&self) -> bool {
        self.has(&["e", "regexp", "f", "file"])
    }

    pub(super) fn has_pattern(&self) -> bool {
        self.pattern_option() || !self.operands.is_empty()
    }

    /// The operands that are files or directories to search.
    pub(super) fn paths(&self) -> &[&'a Word] {
        let pattern = usize::from(!self.pattern_option()).min(self.operands.len());
        &self.operands[pattern..]
    }

    /// A sensitive file named as an operand, a pattern file or a filter.
    fn named(&self, site: Site, program: &str, rule: Rule) -> Option<Hit> {
        if self.lists_names(program) {
            return None;
        }
        let files = self.paths().iter().map(|word| (*word, word.value.as_str()));
        files
            .chain(self.values(&["f", "file"]))
            .find_map(|(word, text)| site.open(word, text, rule))
            .or_else(|| {
                let path = self
                    .included(program)
                    .find_map(|glob| site.judge.filter(glob))?;
                Some(Hit::File { path })
            })
    }

    /// `rg --files` and `ag -g` print names.
    pub(super) fn lists_names(&self, program: &str) -> bool {
        match program {
            "rg" => self.has(&["files"]),
            "ag" => self.has(&["g"]),
            _ => false,
        }
    }

    pub(super) fn included(&self, program: &str) -> impl Iterator<Item = &'a str> + '_ {
        let names: &[&str] = if program == "rg" {
            &["g", "glob", "iglob"]
        } else {
            &["include"]
        };
        self.values(names)
            .map(|(_, glob)| glob)
            .filter(|glob| !glob.starts_with('!'))
    }

    /// The globs that leave files out, each with the part of a path it names.
    pub(super) fn excluded(&self) -> impl Iterator<Item = (&'a str, Scope)> + '_ {
        let negated = self
            .values(&["g", "glob", "iglob"])
            .filter_map(|(_, glob)| Some((glob.strip_prefix('!')?, Scope::Any)));
        let option = |names: &'static [&'static str], scope: Scope| {
            self.values(names).map(move |(_, glob)| (glob, scope))
        };
        option(&["exclude"], Scope::Name)
            .chain(option(&["exclude-dir"], Scope::Directory))
            .chain(option(&["ignore", "ignore-dir"], Scope::Any))
            .chain(negated)
    }
}

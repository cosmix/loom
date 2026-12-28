//! Which directory walks of `grep`, `rg` and `ag` reach a sensitive file.

use std::path::Path;

use super::super::judge::Closed;
use super::super::message::Hit;
use super::super::names::{selects_path, Scope};
use super::super::recursive::exclusions::{exclusions, shown, Left};
use super::super::recursive::types::Types;
use super::super::recursive::{reached, Walk};
use super::search::Search;
use super::Site;

/// Options that print names, counts or nothing in place of lines.
const NO_LINES: &[&str] = &[
    "l",
    "files-with-matches",
    "files-without-match",
    "files-without-matches",
    "c",
    "count",
    "count-matches",
    "q",
    "quiet",
    "silent",
    "type-list",
];

impl Search<'_> {
    /// Whether the search walks directories and reads the hidden or ignored
    /// files in them.
    fn reads_everything(&self, program: &str) -> bool {
        match program {
            "rg" => self.has(&[
                "hidden",
                ".",
                "u",
                "unrestricted",
                "no-ignore",
                "no-ignore-vcs",
            ]),
            "ag" => self.has(&["hidden", "u", "unrestricted"]),
            _ => {
                self.has(&["r", "R", "recursive", "dereference-recursive"])
                    || self
                        .values(&["d", "directories"])
                        .any(|(_, action)| action == "recurse")
            }
        }
    }

    /// Whether a walk that reads ignored files reads hidden ones too: `rg`
    /// needs its own option or a second `-u` for those.
    fn reads_hidden(&self, program: &str) -> bool {
        let unrestricted = self.count(&["u", "unrestricted"]);
        program != "rg" || self.has(&["hidden", "."]) || unrestricted > 1
    }

    /// Whether ignore files hold for the search.
    fn skips_ignored(&self, program: &str) -> bool {
        let unignoring: &[&str] = match program {
            "rg" => &["u", "unrestricted"],
            "ag" => &[
                "u",
                "unrestricted",
                "U",
                "skip-vcs-ignores",
                "a",
                "all-types",
            ],
            _ => return false,
        };
        !self.has(unignoring) && !self.has_prefix("no-ignore")
    }

    /// Whether the search prints the lines of files it finds by itself.
    fn prints_lines(&self, program: &str) -> bool {
        let walks = matches!(program, "rg" | "ag") || self.reads_everything(program);
        // `-L` lists the files without a match; ripgrep's follows links.
        let names = self.has(NO_LINES) || (program != "rg" && self.has(&["L"]));
        walks && self.has_pattern() && !names
    }

    fn follows(&self, program: &str) -> bool {
        match program {
            "rg" => self.has(&["L", "follow"]),
            "ag" => self.has(&["f", "follow"]),
            _ => self.has(&["R", "dereference-recursive"]),
        }
    }

    /// Whether the search's name filters let it read the file at `relative`.
    fn selects(&self, program: &str, relative: &str) -> bool {
        let scope = if program == "rg" {
            Scope::Any
        } else {
            Scope::Name
        };
        let mut included = self.included(program).peekable();
        let wanted =
            included.peek().is_none() || included.any(|glob| selects_path(glob, relative, scope));
        wanted
            && !self
                .excluded()
                .any(|(glob, scope)| selects_path(glob, relative, scope))
    }

    /// Whether the search, which prints lines, is refused over the file at
    /// `relative`, which `closed` closes. A file the user listed always counts. One with a built-in name may be a committed test certificate,
    /// which a plain search reads too, so it counts only for a search told to
    /// read hidden or ignored files; one that asked for hidden files alone is
    /// judged by those.
    fn reads(&self, program: &str, types: &Types, relative: &str, closed: Closed) -> bool {
        let hidden = relative.split('/').any(|part| part.starts_with('.'));
        let listed = || {
            let unhidden = match program {
                "ag" => self.reads_everything(program),
                _ => self.reads_hidden(program),
            };
            closed == Closed::Extra && (unhidden || !hidden) && types.select(relative)
        };
        // A type filter selects source files, hardly one of the built-in names.
        let built_in = || {
            self.reads_everything(program)
                && !self.typed(program)
                && (self.reads_hidden(program) || !hidden)
                && (hidden || !(self.skips_ignored(program) && self.has(&["hidden", "."])))
        };
        self.selects(program, relative) && (built_in() || listed())
    }

    fn typed(&self, program: &str) -> bool {
        program == "rg" && self.has(&["t", "type"])
    }

    /// A walk that reaches a sensitive file nothing leaves out.
    pub(super) fn walked(&self, site: Site, program: &str) -> Option<Hit> {
        if self.lists_names(program) || !self.prints_lines(program) {
            return None;
        }
        let built_in = self.reads_everything(program) && !self.typed(program);
        if !built_in && !site.judge.policy().has_extras() {
            return None;
        }
        if !self.paths().is_empty() {
            return self
                .paths()
                .iter()
                .filter_map(|word| site.judge.directory(site.dir, word))
                .find_map(|root| self.unguarded(site, program, &root));
        }
        // Without a path, `rg` and `ag` search what is piped into them.
        let reads_input = site.piped && matches!(program, "rg" | "ag");
        let root = site.dir.filter(|_| !reads_input)?;
        self.unguarded(site, program, root)
    }

    fn unguarded(&self, site: Site, program: &str, root: &Path) -> Option<Hit> {
        if site.judge.closes_directory(root) {
            let path = root.display().to_string();
            return Some(Hit::File { path });
        }
        let named = self.values(&["t", "type"]).map(|(_, name)| name);
        let types = match program {
            "rg" => named.collect(),
            _ => Vec::new(),
        };
        let types = Types::new(site.ctx, types);
        let reads = |relative: &str, closed| self.reads(program, &types, relative, closed);
        let walk = Walk {
            root,
            reads: &reads,
            skips_ignored: self.skips_ignored(program),
            deep: true,
            follows: self.follows(program),
        };
        let names = reached(site.judge, site.ctx, &walk);
        if names.is_empty() {
            return None;
        }
        let left = exclusions(site.judge, root, &names);
        let flags: Vec<String> = left
            .iter()
            .map(|left| Left::option(left, program))
            .collect();
        Some(Hit::Search {
            root: root.display().to_string(),
            names: shown(site.judge, root, &names),
            flags: flags.join(" "),
        })
    }
}

//! Which directory walks of `grep`, `rg` and `ag` reach a sensitive file.

use std::path::Path;

use super::super::message::Hit;
use super::super::names::{selects_path, Scope};
use super::super::recursive::{reached, Walk};
use super::search::Search;
use super::Site;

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

    /// Whether ignore files still hold: only hidden files were asked for.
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
        self.has(&["hidden", "."]) && !self.has(unignoring) && !self.has_prefix("no-ignore")
    }

    fn follows(&self, program: &str) -> bool {
        match program {
            "rg" => self.has(&["L", "follow"]),
            "ag" => self.has(&["f", "follow"]),
            _ => self.has(&["R", "dereference-recursive"]),
        }
    }

    /// Whether the search's filters let it read the file at `relative`. When
    /// only hidden files were asked for, those alone count: the same search
    /// without the option reads the others too and is allowed.
    fn selects(&self, program: &str, relative: &str) -> bool {
        let scope = if program == "rg" {
            Scope::Any
        } else {
            Scope::Name
        };
        let mut included = self.included(program).peekable();
        let wanted =
            included.peek().is_none() || included.any(|glob| selects_path(glob, relative, scope));
        let hidden = relative.split('/').any(|part| part.starts_with('.'));
        wanted
            && (self.reads_hidden(program) || !hidden)
            && (hidden || !self.skips_ignored(program))
            && !self
                .excluded()
                .any(|(glob, scope)| selects_path(glob, relative, scope))
    }

    /// A walk that reaches a sensitive file nothing leaves out.
    pub(super) fn walked(&self, site: Site, program: &str) -> Option<Hit> {
        if !self.reads_everything(program) || self.lists_names(program) {
            return None;
        }
        // A type filter selects source files, never a file of the policy.
        if program == "rg" && self.has(&["t", "type"]) {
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
        let reads = |relative: &str| self.selects(program, relative);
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
        let flags: Vec<String> = names
            .iter()
            .map(|path| {
                let name = path.rsplit('/').next().unwrap_or(path);
                match program {
                    "rg" => format!("-g '!{name}'"),
                    "ag" => format!("--ignore '{name}'"),
                    _ => format!("--exclude='{name}'"),
                }
            })
            .collect();
        Some(Hit::Search {
            root: root.display().to_string(),
            names,
            flags: flags.join(" "),
        })
    }
}

//! Ripgrep's file types: which files a `-t` filter lets a search read.

use std::cell::OnceCell;
use std::time::Duration;

use super::super::names::{selects_path, Scope};
use crate::hooks::guard::context::Context;
use crate::process::run_bounded;

const BOUND: Duration = Duration::from_secs(2);

/// The type filter of one search.
pub(in super::super) struct Types<'a> {
    ctx: &'a Context<'a>,
    names: Vec<&'a str>,
    /// `rg --type-list`, asked once a file has to be told apart.
    list: OnceCell<Option<String>>,
}

impl<'a> Types<'a> {
    pub(in super::super) fn new(ctx: &'a Context<'a>, names: Vec<&'a str>) -> Self {
        let list = OnceCell::new();
        Types { ctx, names, list }
    }

    /// Whether the filter lets the search read the file at `relative`. A type
    /// ripgrep cannot be asked about counts as matching.
    pub(in super::super) fn select(&self, relative: &str) -> bool {
        if self.names.is_empty() {
            return true;
        }
        let Some(list) = self.list.get_or_init(|| listed(self.ctx)) else {
            return true;
        };
        self.names.iter().any(|wanted| {
            let globs = list
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name == wanted);
            globs.is_none_or(|(_, globs)| {
                globs
                    .split(',')
                    .any(|glob| selects_path(glob.trim(), relative, Scope::Name))
            })
        })
    }
}

fn listed(ctx: &Context) -> Option<String> {
    let mut rg = ctx.command_for("rg")?;
    let output = run_bounded(rg.arg("--type-list"), BOUND)
        .ok()?
        .completed()?;
    let ran = output.status.success();
    ran.then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

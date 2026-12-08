//! Validate metaplan coverage and finding ids named by plans or metaplans.

use std::collections::HashSet;
use std::path::Path;

use super::plans::unresolved_anchor;
use super::{problem, unlocked, Problem};
use crate::planning::metaplan::MetaplanEntry;
use crate::planning::project::Project;
use crate::planning::resolves;

pub(super) fn collect(project: &Project, found: &mut Vec<Problem>) {
    for feature in &project.features {
        let known: HashSet<&str> = feature
            .trace
            .findings
            .iter()
            .map(|found| found.finding.id.as_str())
            .collect();
        plan_resolves_problems(project, &feature.name, &known, found);
        for (path, entries) in &feature.metaplans {
            if !unlocked(project, path) {
                continue;
            }
            for entry in entries {
                entry_problems(project, (path, &feature.name), entry, found);
                let missing = entry
                    .resolves
                    .iter()
                    .filter(|id| !known.contains(id.as_str()));
                found.extend(missing.map(|id| unknown_resolves(path, Some(entry.line + 1), id)));
            }
        }
    }
}

fn plan_resolves_problems(
    project: &Project,
    feature: &str,
    known: &HashSet<&str>,
    found: &mut Vec<Problem>,
) {
    for plan in project.tree.plans.values() {
        if plan.feature.as_deref() != Some(feature) || !unlocked(project, &plan.path) {
            continue;
        }
        let ids = project.resolves.get(&plan.slug).into_iter().flatten();
        let mut missing = ids.filter(|id| !known.contains(id.as_str())).peekable();
        if missing.peek().is_none() {
            continue;
        }
        let line = project
            .text(&plan.path)
            .and_then(resolves::declaration)
            .map(|(index, _)| index + 1);
        found.extend(missing.map(|id| unknown_resolves(&plan.path, line, id)));
    }
}

fn unknown_resolves(path: &Path, line: Option<usize>, id: &str) -> Problem {
    problem(
        "findings-unknown-resolves",
        path,
        line,
        format!("Resolves: names unknown finding {id}"),
    )
}

fn entry_problems(
    project: &Project,
    (path, feature): (&Path, &str),
    entry: &MetaplanEntry,
    found: &mut Vec<Problem>,
) {
    let at = Some(entry.line + 1);
    let heading = &entry.heading;
    for token in &entry.bad_covers {
        let message = format!(
            "metaplan entry \"{heading}\": Covers: token `{token}` does not name a product section"
        );
        found.push(problem("covers-bad-token", path, at, message));
    }
    for section in &entry.covers {
        let Some(anchor) = &section.anchor else {
            continue;
        };
        if let Some(reason) = unresolved_anchor(project, feature, section.number, anchor) {
            let message = format!("metaplan entry \"{heading}\": Covers: {reason}");
            found.push(problem("covers-anchor-missing", path, at, message));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use crate::planning::project::Project;

    fn load(metaplan: &str) -> Project {
        load_with(metaplan, &[])
    }

    fn load_with(metaplan: &str, extra: &[(&str, &str)]) -> Project {
        let temp = tempfile::tempdir().unwrap();
        let files = [
            (
                "doc/product/a/index.md",
                "# V\n\n## Specification sections\n\n| # | Name |\n| --- | --- |\n| 01 | S1 |\n",
            ),
            ("doc/product/a/section_01.md", "# S1\n\n## One\n\nText.\n"),
            ("doc/plans/a/index.md", metaplan),
        ];
        for (rel, text) in files.iter().chain(extra) {
            let path = temp.path().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        Project::load(temp.path()).unwrap()
    }

    fn messages(project: &Project, code: &str) -> Vec<(Option<usize>, String)> {
        let wanted = project.problems.iter().filter(|p| p.code == code);
        wanted.map(|p| (p.line, p.message.clone())).collect()
    }

    #[test]
    fn resolving_covers_report_nothing() {
        let project = load("# M\n\n## 1. A (`PLAN-a.md`)\n\nCovers: section_01#one, section_01\n");
        assert!(messages(&project, "covers-bad-token").is_empty());
        assert!(messages(&project, "covers-anchor-missing").is_empty());
    }

    #[test]
    fn bad_tokens_and_missing_anchors_are_reported_on_the_entry() {
        let project = load(
            "# M\n\n## 1. A (`PLAN-a.md`)\n\nCovers: section_01#gone, section_04#x, vision, Up\n",
        );
        let bad = messages(&project, "covers-bad-token");
        assert_eq!(bad.len(), 2, "{bad:?}");
        assert!(bad[0].1.contains("`vision`") && bad[1].1.contains("`Up`"));
        assert_eq!(bad[0].0, Some(3));
        let missing = messages(&project, "covers-anchor-missing");
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!(missing[0].1.contains("no heading `gone`"), "{missing:?}");
        assert!(
            missing[1].1.contains("section_04 does not exist"),
            "{missing:?}"
        );
    }

    #[test]
    fn resolves_checks_the_feature_ledger_and_skips_locked_plans() {
        let project = load_with(
            "# M\n\n## 1. A (`PLAN-a.md`)\n\nResolves: F-1, F-4\n\n\
             ## 2. B (`PLAN-b.md`)\n\n~~~md\nResolves: F-8\n~~~\n\n\
             ## 3. C (`PLAN-c.md`)\n\nResolves: F-1\n",
            &[
                (
                    "doc/plans/a/findings.md",
                    "# Findings\n\n## F-1 Known\n\nStatus: open\n\nText.",
                ),
                ("doc/plans/a/PLAN-a.md", "# A\n\nResolves: F-1, F-2, F-2"),
                ("doc/plans/a/DONE-PLAN-b.md", "# B\n\nResolves: F-3"),
                (
                    "doc/plans/b/findings.md",
                    "# Findings\n\n## F-2 Other\n\nStatus: open\n\nText.",
                ),
            ],
        );
        let missing: Vec<_> = project
            .problems
            .iter()
            .filter(|problem| problem.code == "findings-unknown-resolves")
            .collect();
        assert_eq!(missing.len(), 2);
        assert_eq!(missing[0].path, Path::new("doc/plans/a/PLAN-a.md"));
        assert_eq!(missing[0].line, Some(3));
        assert!(missing[0].message.ends_with("F-2"));
        assert_eq!(missing[1].path, Path::new("doc/plans/a/index.md"));
        assert_eq!(missing[1].line, Some(3));
        assert!(missing[1].message.ends_with("F-4"));
    }
}

//! Feature-card facts and the six planning-step counters.

use std::collections::BTreeSet;

use super::rows::document_rows;
use super::{ChecklistView, OfferKind, PlanCountsView, SectionView};
use crate::planning::checklist::{ItemStatus, ProjectState};
use crate::planning::guidance::StartError;
use crate::planning::kinds::{section_path, vision_path};
use crate::planning::project::{Feature, Project};
use crate::planning::slug::PlanState;
use crate::planning::trace::gate::metaplan_settled;

pub(super) fn block_plan_offers(feature: &Feature, view: &mut ChecklistView) {
    if metaplan_settled(feature) {
        return;
    }
    for offer in view
        .primary
        .iter_mut()
        .chain(&mut view.secondary)
        .chain(view.items.iter_mut().filter_map(|item| item.offer.as_mut()))
    {
        if matches!(offer.kind, OfferKind::WritePlan | OfferKind::DraftAllPlans) {
            offer.blocked_reason = Some(StartError::MetaplanUnsettled.to_string());
        }
    }
}

pub(super) fn card_facts(project: &Project, feature: &str, view: &mut ChecklistView) {
    let Some(data) = project.feature(feature) else {
        return;
    };
    let state = &data.checklist.state;
    let vision = vision_path(feature, &project.tree.docs_root);
    view.has_product = project.docs.contains_key(&vision);
    view.sections = sections(project, data);

    let listed: BTreeSet<_> = data
        .metaplans
        .iter()
        .flat_map(|(_, entries)| entries)
        .filter_map(|entry| entry.slug.as_deref())
        .collect();
    let existing = listed
        .iter()
        .filter(|slug| project.tree.plan(slug).is_some())
        .count();
    let count = |plan_state| wire_count(*state.plans_by_state.get(&plan_state).unwrap_or(&0));
    view.plans = PlanCountsView {
        listed: wire_count(listed.len()),
        total: wire_count(state.plans_by_state.values().sum()),
        written: count(PlanState::Written),
        running: count(PlanState::Running),
        done: count(PlanState::Done),
    };
    view.untested = wire_count(
        data.checklist
            .items
            .iter()
            .filter(|item| item.status == ItemStatus::Untested)
            .count(),
    );
    step_facts(state, existing, view);
    (view.metaplans, view.plan_rows) = document_rows(project, data);
}

fn sections(project: &Project, feature: &Feature) -> Vec<SectionView> {
    let Ok(rows) = &feature.vision_rows else {
        return Vec::new();
    };
    rows.iter()
        .map(|row| SectionView {
            number: format!("{:02}", row.number),
            name: row.name.clone(),
            written: feature
                .checklist
                .state
                .sections_written
                .contains(&row.number),
            open_questions: project
                .docs
                .get(&section_path(
                    &feature.name,
                    row.number,
                    &project.tree.docs_root,
                ))
                .map_or(0, |doc| wire_count(doc.open_questions)),
        })
        .collect()
}

fn step_facts(state: &ProjectState, existing: usize, view: &mut ChecklistView) {
    let written = view
        .sections
        .iter()
        .filter(|section| section.written)
        .count();
    let listed = view.sections.len();
    for step in &mut view.steps {
        let (count, label) = match step.number {
            1 => (view.has_product.then(|| "1".into()), "Vision"),
            2 => (
                (listed > 0).then(|| format!("{written}/{listed}")),
                "Product spec",
            ),
            3 => (
                (!state.metaplans.is_empty()).then(|| state.metaplans.len().to_string()),
                "Metaplan",
            ),
            4 => (
                if view.plans.listed > 0 {
                    Some(format!("{existing}/{}", view.plans.listed))
                } else {
                    (view.plans.total > 0).then(|| view.plans.total.to_string())
                },
                "Plans",
            ),
            5 if view.untested > 0 => (Some(view.untested.to_string()), "Untested"),
            5 => (None, "Pressure test"),
            6 if view.plans.running > 0 => (Some(view.plans.running.to_string()), "Running"),
            6 if view.plans.done > 0 => (Some(view.plans.done.to_string()), "Done"),
            6 => (None, "Run"),
            _ => continue,
        };
        step.count = count;
        step.label = label.into();
    }
}

fn wire_count(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use crate::plan_server::wire::checklist::{
        ChecklistView, OfferKind, ProjectChecklistView, StepView,
    };
    use crate::planning::project::Project;
    use crate::planning::trace::{settle, DocRole};
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn tree(files: &[(&str, &str)]) -> TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join("doc")).unwrap();
        for (rel, text) in files {
            let path = temp.path().join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        temp
    }

    fn card(root: &Path, feature: &str) -> ChecklistView {
        let project = Project::load(root).unwrap();
        ProjectChecklistView::from(&project)
            .checklists
            .into_iter()
            .find(|view| view.feature == feature)
            .unwrap()
    }

    fn step(view: &ChecklistView, number: u8) -> &StepView {
        view.steps
            .iter()
            .find(|step| step.number == number)
            .unwrap()
    }

    #[test]
    fn plan_offers_wait_for_the_current_metaplan_in_every_checklist_position() {
        let meta = "# Metaplan\n\n## 1. Alpha (`PLAN-a.md`)\n\n## 2. Beta (`PLAN-b.md`)\n";
        let temp = tree(&[
            (
                "doc/product/demo/index.md",
                "# Demo\n\n## Specification sections\n\n\
                | # | Section |\n| --- | --- |\n| 01 | Alpha |\n",
            ),
            ("doc/product/demo/section_01.md", "# Alpha\n"),
            ("doc/plans/demo/index.md", meta),
        ]);
        let mut project = Project::load(temp.path()).unwrap();
        assert_plan_blocks(&project, true);
        let doc = project.features[0]
            .trace
            .documents
            .iter()
            .find(|doc| doc.role == DocRole::Metaplan)
            .unwrap();
        let path = temp.path().join("doc/plans/demo/index.md");
        let marked = settle::mark(meta, &doc.current);
        fs::write(&path, &marked).unwrap();
        project = Project::load(temp.path()).unwrap();
        assert_plan_blocks(&project, false);
        fs::write(&path, format!("{marked}\nChanged scope.\n")).unwrap();
        project = Project::load(temp.path()).unwrap();
        assert_plan_blocks(&project, true);
    }

    fn assert_plan_blocks(project: &Project, blocked: bool) {
        let view = ProjectChecklistView::from(project).checklists.remove(0);
        let offers: Vec<_> = view
            .primary
            .iter()
            .chain(&view.secondary)
            .chain(view.items.iter().filter_map(|item| item.offer.as_ref()))
            .collect();
        assert!(view.primary.is_some());
        assert!(!view.secondary.is_empty());
        assert!(view.items.iter().any(|item| item.offer.is_some()));
        for kind in [OfferKind::WritePlan, OfferKind::DraftAllPlans] {
            assert!(offers.iter().any(|offer| offer.kind == kind));
        }
        for offer in offers {
            let expected = (blocked
                && matches!(offer.kind, OfferKind::WritePlan | OfferKind::DraftAllPlans))
            .then_some("Settle the metaplan first");
            assert_eq!(offer.blocked_reason.as_deref(), expected, "{}", offer.id);
            assert_eq!(
                serde_json::to_value(offer).unwrap()["blocked_reason"],
                serde_json::json!(expected)
            );
        }
    }

    #[test]
    fn test_step_two_counts_only_sections_listed_in_vision() {
        let vision = "# Demo\n\n## Specification sections\n\n\
                      | # | Section |\n| --- | --- |\n\
                      | 01 | Alpha |\n| 02 | Beta |\n| 03 | Gamma |\n";
        let temp = tree(&[
            ("doc/product/demo/index.md", vision),
            ("doc/product/demo/section_01.md", "# Alpha\n\nBody.\n"),
            ("doc/product/demo/section_02.md", "# Beta\n\nBody.\n"),
            ("doc/product/demo/section_04.md", "# Delta\n\nBody.\n"),
        ]);

        let view = card(temp.path(), "demo");

        assert_eq!(step(&view, 2).count.as_deref(), Some("2/3"));
    }

    #[test]
    fn test_step_two_has_no_count_without_listed_sections() {
        let temp = tree(&[
            ("doc/product/demo/index.md", "# Demo\n"),
            ("doc/product/demo/section_01.md", "# Alpha\n\nBody.\n"),
        ]);

        let view = card(temp.path(), "demo");

        assert_eq!(step(&view, 2).count, None);
    }

    #[test]
    fn test_step_four_counts_existing_listed_plans() {
        let meta = "# Metaplan\n\n## 1. Alpha (`PLAN-a.md`)\n\n\
                    ## 2. Missing (`PLAN-missing.md`)\n";
        let temp = tree(&[
            ("doc/plans/demo/index.md", meta),
            ("doc/plans/demo/PLAN-a.md", "# Alpha\n"),
            ("doc/plans/demo/PLAN-unlisted.md", "# Unlisted\n"),
        ]);

        let view = card(temp.path(), "demo");

        assert_eq!(step(&view, 4).count.as_deref(), Some("1/2"));
    }

    #[test]
    fn test_step_four_falls_back_to_total_without_listed_plans() {
        let temp = tree(&[
            ("doc/plans/demo/PLAN-a.md", "# Alpha\n"),
            ("doc/plans/demo/DONE-PLAN-b.md", "# Beta\n"),
        ]);

        let view = card(temp.path(), "demo");

        assert_eq!(step(&view, 4).count.as_deref(), Some("2"));
    }

    #[test]
    fn test_step_five_counts_written_plans_without_pressure_records() {
        let temp = tree(&[("doc/plans/demo/PLAN-a.md", "# Alpha\n")]);

        let view = card(temp.path(), "demo");
        let pressure = step(&view, 5);

        assert_eq!(
            (pressure.label.as_str(), pressure.count.as_deref()),
            ("Untested", Some("1"))
        );
    }

    #[test]
    fn test_step_five_uses_pressure_test_label_with_record() {
        let plan = "# Alpha\n\n## Pressure tests\n\n- 2026-10-26: Reviewed; 1 round\n";
        let temp = tree(&[("doc/plans/demo/PLAN-a.md", plan)]);

        let view = card(temp.path(), "demo");
        let pressure = step(&view, 5);

        assert_eq!(
            (pressure.label.as_str(), pressure.count.as_deref()),
            ("Pressure test", None)
        );
    }

    #[test]
    fn test_step_six_running_takes_priority_over_done() {
        let temp = tree(&[
            ("doc/plans/demo/IN_PROGRESS-PLAN-a.md", "# Alpha\n"),
            ("doc/plans/demo/DONE-PLAN-b.md", "# Beta\n"),
        ]);

        let view = card(temp.path(), "demo");
        let run = step(&view, 6);

        assert_eq!(
            (run.label.as_str(), run.count.as_deref()),
            ("Running", Some("1"))
        );
    }

    #[test]
    fn test_listed_plan_count_deduplicates_within_the_metaplan() {
        let meta = "# Metaplan\n\n## 1. Alpha (`PLAN-a.md`)\n\n## Follow-ups\n\n\
                    ## 2. Alpha again (`PLAN-a.md`)\n";
        let temp = tree(&[
            ("doc/plans/demo/index.md", meta),
            ("doc/plans/demo/PLAN-a.md", "# Alpha\n"),
        ]);

        let view = card(temp.path(), "demo");

        assert_eq!(
            (step(&view, 3).count.as_deref(), view.plans.listed),
            (Some("1"), 1)
        );
    }
}

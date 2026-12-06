//! The checklist's items: one per expected document, unlisted document and untested plan.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::{ChecklistItem, Facts, ItemStatus, Offer, ParsedDocs, Step};
use crate::planning::discover::DocTree;
use crate::planning::kinds::{plan_path, section_path, vision_path, DocKind};
use crate::planning::vision::VisionRow;

/// Every metaplan entry naming a plan: `(metaplan, slug)`.
pub(super) fn metaplan_entries(parsed: &ParsedDocs) -> Vec<(&Path, &str)> {
    parsed
        .metaplans
        .iter()
        .flat_map(|(path, list)| {
            list.iter()
                .filter_map(move |e| Some((path.as_path(), e.slug.as_deref()?)))
        })
        .collect()
}

pub(super) fn unlisted_sections<'a>(
    tree: &'a DocTree,
    feature: &str,
    rows: Option<&[VisionRow]>,
) -> Vec<(u32, &'a Path)> {
    let listed: BTreeSet<u32> = rows.unwrap_or_default().iter().map(|r| r.number).collect();
    tree.docs
        .iter()
        .filter(|doc| doc.kind.feature() == Some(feature))
        .filter_map(|doc| match &doc.kind {
            DocKind::ProductSection { number, .. } if !listed.contains(number) => {
                Some((*number, doc.path.as_path()))
            }
            _ => None,
        })
        .collect()
}

impl Facts<'_> {
    /// Every item in step order.
    pub(super) fn items(&self) -> Vec<ChecklistItem> {
        let mut items = vec![self.vision_item()];
        items.extend(self.section_items());
        items.extend(self.plan_items());
        items.extend(self.untested.iter().map(|plan| {
            let label = format!("plan {} has no pressure-test record", plan.slug);
            let offer = Some(Offer::PressureTest {
                feature: self.feature.to_string(),
                slug: plan.slug.clone(),
            });
            let path = Some(plan.path.clone());
            item(Step::PressureTest, ItemStatus::Untested, path, label, offer)
        }));
        items
    }

    fn vision_item(&self) -> ChecklistItem {
        let status = if self.vision {
            ItemStatus::Present
        } else {
            ItemStatus::Gap
        };
        let offer = (!self.vision).then(|| Offer::StartVision {
            feature: self.feature.to_string(),
        });
        let path = Some(vision_path(self.feature, &self.tree.docs_root));
        item(
            Step::Vision,
            status,
            path,
            "product vision".to_string(),
            offer,
        )
    }

    fn section_items(&self) -> Vec<ChecklistItem> {
        let section = |status, path: PathBuf, label, offer| {
            item(Step::ProductSpec, status, Some(path), label, offer)
        };
        let mut items = Vec::new();
        match self.rows {
            Some(rows) => items.extend(rows.iter().map(|row| self.section_item(row))),
            None if self.vision => {
                let label = "the vision lists no sections in a form the app can read".to_string();
                let offer = Some(Offer::FixVisionTable {
                    feature: self.feature.to_string(),
                });
                items.push(section(
                    ItemStatus::Gap,
                    vision_path(self.feature, &self.tree.docs_root),
                    label,
                    offer,
                ));
            }
            None => {}
        }
        for &(number, path) in &self.unlisted_sections {
            let label = format!("section {number:02} is not in the vision's table");
            let offer = self.vision.then(|| Offer::AddSectionToVision {
                feature: self.feature.to_string(),
                number,
            });
            items.push(section(
                ItemStatus::Unlisted,
                path.to_path_buf(),
                label,
                offer,
            ));
        }
        items
    }

    fn section_item(&self, row: &VisionRow) -> ChecklistItem {
        let number = row.number;
        let missing = self.missing_sections.contains(&number);
        let status = if missing {
            ItemStatus::Gap
        } else {
            ItemStatus::Present
        };
        let offer = missing.then(|| Offer::WriteSection {
            feature: self.feature.to_string(),
            number,
        });
        let path = section_path(self.feature, number, &self.tree.docs_root);
        item(
            Step::ProductSpec,
            status,
            Some(path),
            format!("section {number:02}: {}", row.name),
            offer,
        )
    }

    fn plan_items(&self) -> Vec<ChecklistItem> {
        let metaplans = self.parsed.metaplans.iter().map(|(path, _)| {
            let label = format!("metaplan {}", path.display());
            item(
                Step::Metaplan,
                ItemStatus::Present,
                Some(path.clone()),
                label,
                None,
            )
        });
        let mut items: Vec<ChecklistItem> = metaplans.collect();
        if !self.has_metaplan() {
            let offer = Some(Offer::StartMetaplan {
                feature: self.feature.to_string(),
            });
            let label = "no metaplan".to_string();
            items.push(item(Step::Metaplan, ItemStatus::Gap, None, label, offer));
        }
        items.extend(
            self.entries
                .iter()
                .map(|&(metaplan, slug)| self.entry_item(metaplan, slug)),
        );
        for plan in &self.unlisted_plans {
            let label = format!("plan {} is not in a metaplan", plan.slug);
            let path = Some(plan.path.clone());
            items.push(item(Step::Plans, ItemStatus::Unlisted, path, label, None));
        }
        items
    }

    /// The item for one metaplan entry: the plan when written, else an offer to write it.
    fn entry_item(&self, metaplan: &Path, slug: &str) -> ChecklistItem {
        match self.plan(slug) {
            Some(plan) => {
                let path = Some(plan.path.clone());
                item(
                    Step::Plans,
                    ItemStatus::Present,
                    path,
                    format!("plan {slug}"),
                    None,
                )
            }
            None => {
                let named_in = metaplan.display();
                let label = format!("plan {slug} named in {named_in} is not written");
                let offer = Offer::WritePlan {
                    feature: self.feature.to_string(),
                    metaplan: metaplan.to_path_buf(),
                    slug: slug.to_string(),
                };
                let path = Some(plan_path(Some(self.feature), slug, &self.tree.docs_root));
                item(Step::Plans, ItemStatus::Gap, path, label, Some(offer))
            }
        }
    }
}

fn item(
    step: Step,
    status: ItemStatus,
    path: Option<PathBuf>,
    label: String,
    offer: Option<Offer>,
) -> ChecklistItem {
    ChecklistItem {
        step,
        status,
        path,
        label,
        offer,
    }
}

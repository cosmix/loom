//! Overview estimates sum only the members of their own feature and document family.

use std::sync::Arc;

use super::*;
use crate::plan_server::context::PlanContext;
use crate::plan_server::summaries::spawner::RealSpawner;
use crate::planning::summary::evaluate::{evaluate, fixtures};
use crate::planning::summary::store::is_overview;

#[test]
fn overview_sizes_use_each_features_own_members() {
    let fixture = fixtures::two_features();
    let extra = fixtures::section(2, "Unlisted.", "Extra.");
    fixtures::put(&fixture.root, fixtures::S2, &extra);
    let ctx = PlanContext::for_test(&fixture.root);
    let evaluation = evaluate(&ctx.project(), &[]);
    let rebuilds = Rebuilds::with_spawner(&ctx, Arc::new(RealSpawner::new(&ctx)));

    let sizes = rebuilds.source_sizes(&evaluation).unwrap();
    assert_eq!(sizes.len(), evaluation.summaries.len());
    assert!(sizes.keys().all(|id| !id.ends_with("/engineering")));
    let overviews: BTreeMap<_, _> = sizes
        .into_iter()
        .filter(|(id, _)| is_overview(id))
        .collect();
    let expected = [
        (
            "overview/demo/product",
            fixtures::section(1, "Alpha.", "Beta.").len(),
        ),
        (
            "overview/other/product",
            fixtures::section(1, "Other alpha.", "Other beta.").len(),
        ),
    ];
    let expected: BTreeMap<_, _> = expected
        .into_iter()
        .map(|(id, bytes)| (id.to_owned(), u64::try_from(bytes).unwrap()))
        .collect();

    assert_eq!(overviews, expected);
}

//! Contract for the overview model default and explicit override.

use super::{parse_document, UserConfig};

#[test]
fn overview_model_defaults_to_haiku() {
    let unset = parse_document("[plan]\noverview_effort = \"high\"\n").unwrap();
    assert_eq!(unset.plan_overview_model(), "haiku");
    assert_eq!(UserConfig::default().plan_overview_model(), "haiku");

    let set = parse_document("[plan]\noverview_model = \"sonnet\"\n").unwrap();
    assert_eq!(set.plan_overview_model(), "sonnet");
}

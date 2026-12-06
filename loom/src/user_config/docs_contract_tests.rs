//! Contract test: `docs.root` is a project-scoped key whose value check runs
//! on every write path, the CLI parser and the dashboard's `checked` alike.

use crate::user_config::keys::spec;
use crate::user_config::keys::ValueKind;
use crate::user_config::workspace::backs;
use crate::user_config::ConfigValue;

#[test]
fn docs_root_key_is_project_scoped() {
    let spec = spec("docs.root").expect("docs.root must be a registered key");
    assert_eq!(spec.section, "docs");
    assert_eq!(spec.field, "root");
    assert!(matches!(spec.kind, ValueKind::String));
    assert!(backs(spec), "the project tier must back docs.root");

    assert!(spec.parse("docs").is_ok(), "\"docs\" is a valid root");
    assert!(spec.parse("../x").is_err(), "the CLI must refuse \"../x\"");
    assert!(
        ConfigValue::Text("../x".into())
            .checked(&spec.kind, "docs.root")
            .is_err(),
        "the dashboard's value check must refuse \"../x\""
    );
}

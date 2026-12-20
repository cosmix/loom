//! Contract: the statistics quota series reads agy history like the other
//! providers'.

use super::super::ProjectDir;
use super::series;
use serde_json::json;
use std::fs;

#[test]
fn agy_statistics_series() {
    let home = tempfile::tempdir().expect("tempdir");
    let path = home.path().join("alpha");
    let history = path.join("quota").join("history");
    fs::create_dir_all(&history).expect("history dir");
    let five = json!({"kind": "five-hour", "used_percent": 30.0, "resets_at": 1_792_010_000});
    let row =
        json!({"schema_version": 1, "observed_at": 1_792_000_000, "windows": [five], "plan": null});
    fs::write(history.join("agy.jsonl"), format!("{row}\n")).expect("agy history");

    let got = series(&[ProjectDir {
        name: "alpha".to_string(),
        path,
    }]);
    assert_eq!(got.len(), 1, "one series: {got:?}");
    assert_eq!(got[0].provider, "agy");
    assert_eq!(got[0].points.len(), 1, "{got:?}");
}

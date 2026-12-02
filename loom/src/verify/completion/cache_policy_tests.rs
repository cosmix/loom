use crate::verify::criteria::CachePolicy;
use crate::verify::impact_tests::criteria_config;

#[test]
#[serial_test::serial]
fn impact_tests_use_explicit_cache_policy_or_environment_default() {
    let work_dir = tempfile::tempdir().unwrap();
    let config = |cache| criteria_config(work_dir.path(), None, None, cache);

    assert_eq!(
        config(Some(CachePolicy::Refresh)).cache,
        CachePolicy::Refresh
    );
    assert_eq!(config(Some(CachePolicy::Bypass)).cache, CachePolicy::Bypass);
    assert_eq!(config(None).cache, CachePolicy::from_env());
}

//! `--static` selects the tree-reading gates alone and refuses a mix.

use clap::Parser;

use crate::commands::verify::{check_selection, CheckArgs, CheckSelection};

#[derive(Parser)]
struct Probe {
    #[command(flatten)]
    check: CheckArgs,
}

fn args(flags: &[&str]) -> CheckArgs {
    Probe::try_parse_from(std::iter::once("check").chain(flags.iter().copied()))
        .expect("flags parse")
        .check
}

#[test]
fn static_refuses_a_mix() {
    for mix in [
        &["--static", "--criterion", "0"][..],
        &["--static", "--contracts"],
        &["--static", "--at-base"],
        &["--static", "--replacement", "a=b"],
    ] {
        let refused = check_selection(&args(mix)).expect_err("a mix is refused");
        assert!(refused.to_string().contains("--static"), "{mix:?}");
    }
    assert_eq!(
        check_selection(&args(&["--static"])).unwrap(),
        CheckSelection::Static
    );
}

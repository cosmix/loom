//! The built-in names of other ecosystems, and the ordinary words among them.

use std::fs;

use serde_json::json;

use super::extra::Tree;
use crate::fs::sensitive::SensitiveFiles;

fn builtin() -> SensitiveFiles {
    SensitiveFiles::with_allow(&[])
}

/// One secret of each of several ecosystems, with what may be read beside it.
fn ecosystems() -> Tree {
    Tree::new(&[
        "infra/terraform.tfvars",
        "infra/terraform.tfstate",
        "infra/dev.tfvars",
        "infra/main.tf",
        "worker/.dev.vars",
        "worker/.dev.vars.example",
        "ios/AuthKey.p8",
        "aws/credentials",
        "kubeconfig",
        "api/local.settings.json",
        "config/application.properties",
    ])
}

#[test]
fn a_secret_of_any_ecosystem_is_closed() {
    ecosystems().blocks(
        builtin,
        &[
            "cat infra/terraform.tfvars",
            "jq . infra/terraform.tfstate",
            "terraform show infra/terraform.tfstate",
            "cat worker/.dev.vars",
            "cat ios/AuthKey.p8",
            "cat aws/credentials",
            "cd aws && cat credentials",
            "cat kubeconfig",
            "cat < kubeconfig",
            "cat api/local.settings.json",
            "cat aws/*",
            "cat $HOME/.aws/credentials",
            "git show HEAD:aws/credentials",
            "git diff -- aws/credentials",
            "cp kubeconfig /tmp/x",
            "python3 -c \"open('aws/credentials')\"",
            "grep -r KEY aws",
        ],
    );
}

#[test]
fn a_file_beside_a_secret_or_a_secret_handed_to_a_program_is_allowed() {
    ecosystems().allows(
        builtin,
        &[
            "cat infra/main.tf",
            "cat infra/dev.tfvars",
            "cat worker/.dev.vars.example",
            "cat config/application.properties",
            "terraform plan -var-file=infra/terraform.tfvars",
            "terraform plan -state=infra/terraform.tfstate",
            "kubectl --kubeconfig kubeconfig get pods",
            "helm list --kubeconfig=./kubeconfig",
            "wrangler dev --env-file worker/.dev.vars",
        ],
    );
}

#[test]
fn an_ordinary_word_is_no_file() {
    let rails = Tree::new(&[
        "app/credentials/token.rb",
        "src/credentials.rs",
        "src/credentials.py",
        "src/secrets.go",
        "src/kubeconfig/load.go",
        "config/credentials.yml.enc",
    ]);
    let commands = [
        "aws configure export-credentials",
        "aws sts get-session-token credentials",
        "kubectl config view",
        "rg credentials src",
        "grep -rn credentials src",
        "git commit -m 'fix credentials'",
        "cargo test credentials",
        "pytest -k credentials",
        "make kubeconfig",
        "kind get kubeconfig",
        "git show credentials",
        "git log -p feature/credentials",
        "git diff main feature/kubeconfig",
        "git checkout credentials",
        "git grep credentials",
        "git show HEAD:src/kubeconfig",
        "cat src/credentials.rs",
        "cat src/credentials.py",
        "cat src/secrets.go",
        "cat app/credentials/token.rb",
        "cat app/credentials/*",
        "cat config/credentials.yml.enc",
        "cp -r app/credentials /tmp/x",
        "grep -r KEY app/credentials",
        "grep -r KEY .",
        "fd credentials -x wc -l",
        "find . -type d -name credentials -exec ls {} +",
        "find . -type d -name credentials -exec du -s {} +",
        "cd $DIR && tool credentials",
        "tool kubeconfig",
        "node -e \"print('credentials')\"",
    ];
    rails.allows(builtin, &commands);
    let grep =
        json!({"pattern": "credentials", "path": "app/credentials", "output_mode": "content"});
    assert_eq!(rails.call(builtin, "Grep", grep), None);
}

/// `make kubeconfig` writes the file its next run would trip over.
#[test]
fn a_target_that_shares_its_name_with_a_file_is_allowed() {
    let go = Tree::new(&["kubeconfig", "credentials", "go.mod"]);
    go.allows(
        builtin,
        &[
            "make kubeconfig",
            "cargo test credentials",
            "go test ./... -run credentials",
            "aws configure credentials",
            "rg credentials go.mod",
        ],
    );
    go.blocks(
        builtin,
        &[
            "cat credentials",
            "aws s3 cp credentials s3://bucket/",
            "head -n1 kubeconfig",
        ],
    );
}

#[test]
fn an_unresolvable_ordinary_word_passes() {
    let tree = Tree::new(&[]);
    fs::create_dir(tree.root.join("x")).unwrap();
    tree.allows(
        builtin,
        &[
            "(cd $DIR && cat credentials)",
            "(cd $DIR && cat kubeconfig)",
        ],
    );
    tree.blocks(
        builtin,
        &[
            "(cd $DIR && cat aws/credentials)",
            "(cd $DIR && cat .secrets)",
        ],
    );
}

#[test]
fn a_helm_template_named_after_secrets_is_readable() {
    let chart = Tree::new(&["chart/templates/secrets.yaml", "chart/secrets.yaml"]);
    chart.allows(
        builtin,
        &[
            "cat chart/templates/secrets.yaml",
            "cd chart/templates && cat secrets.yaml",
            "grep -r KEY chart/templates",
        ],
    );
    chart.blocks(builtin, &["cat chart/secrets.yaml", "grep -r KEY ."]);
    let extra = || SensitiveFiles::with_lists(&["secrets.yaml"], &[]);
    chart.blocks(extra, &["cat chart/templates/secrets.yaml"]);
}

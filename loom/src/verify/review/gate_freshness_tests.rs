use super::*;

#[test]
fn multiline_string_edits_are_due() {
    let exempt = Exempt::default();
    for (path, before) in [
        ("a.rs", "let s = r#\"\n// old\n\"#;\n"),
        ("a.js", "const s = `\n// old\n`;\n"),
        ("a.ts", "const s = `\n// old\n`;\n"),
        ("a.py", "s = '''\n# old\n'''\n"),
        ("a.go", "var s = `\n// old\n`\n"),
    ] {
        let reviewed = snapshot(path, Some(before));
        let rounds = [round(1, &reviewed, &[], &[])];
        for after in [
            before.replace("old", "new"),
            before.replace("old\n", "old\n\n"),
        ] {
            assert_eq!(
                due_files(&rounds, &snapshot(path, Some(&after)), &exempt),
                [path],
                "{path}"
            );
        }
        assert!(due_files(&rounds, &reviewed, &exempt).is_empty(), "{path}");
    }
}

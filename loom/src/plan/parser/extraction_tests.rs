//! Plan title and metadata extraction tests.

use super::*;

#[test]
fn test_extract_plan_name() {
    let content = "# PLAN: Test Plan\n\nSome content";
    assert_eq!(extract_plan_name(content).unwrap(), "Test Plan");

    let content2 = "# My Plan\n\nContent";
    assert_eq!(extract_plan_name(content2).unwrap(), "My Plan");

    // Mixed-case "Plan:" / "plan:" should also be stripped so we don't
    // render "Plan: Plan: Foo" in the status header.
    let content3 = "# Plan: GitHub Integration\n";
    assert_eq!(extract_plan_name(content3).unwrap(), "GitHub Integration");

    let content4 = "# plan: lower case\n";
    assert_eq!(extract_plan_name(content4).unwrap(), "lower case");
}

#[test]
fn test_extract_plan_name_no_header() {
    let content = "Some content without header";
    assert!(extract_plan_name(content).is_err());
}

#[test]
fn test_extract_yaml_metadata() {
    let content = r#"
# Test Plan

Some content

---

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "Test Stage"
```

<!-- END loom METADATA -->
"#;

    let yaml = extract_yaml_metadata(content).unwrap();
    assert!(yaml.contains("loom:"));
    assert!(yaml.contains("stage-1"));
}

#[test]
fn test_extract_yaml_no_metadata_block() {
    let content = "# Plan\n\nNo metadata here";
    assert!(extract_yaml_metadata(content).is_err());
}

#[test]
fn test_extract_yaml_no_end_marker() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
```
"#;
    assert!(extract_yaml_metadata(content).is_err());
}

#[test]
fn test_extract_yaml_metadata_four_backticks() {
    // Plans with embedded code examples use 4 backticks for the outer fence
    let content = r#"
# Test Plan

Some content with code:
```rust
fn example() {}
```

<!-- loom METADATA -->

````yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "Stage with code"
      description: |
        Example code:
        ```rust
        fn inner() {}
        ```
      dependencies: []
````

<!-- END loom METADATA -->
"#;

    let yaml = extract_yaml_metadata(content).unwrap();
    assert!(yaml.contains("loom:"));
    assert!(yaml.contains("stage-1"));
    assert!(yaml.contains("```rust")); // Inner code block preserved
}

#[test]
fn test_find_yaml_fence() {
    // 3 backticks
    let content = "```yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(pos, 0);
    assert_eq!(len, 3);

    // 4 backticks
    let content = "````yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(pos, 0);
    assert_eq!(len, 4);

    // 5 backticks
    let content = "`````yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(pos, 0);
    assert_eq!(len, 5);

    // With leading content
    let content = "some text\n````yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(pos, 10);
    assert_eq!(len, 4);

    // Skip non-yaml fences
    let content = "```rust\ncode\n```\n````yaml\nfoo";
    let (_pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(len, 4);
}

#[test]
fn test_find_yaml_fence_with_utf8_before() {
    // Non-ASCII content before the fence (emoji are 4 bytes each)
    let content = "🎉🎊🎁 heading\n\n```yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(len, 3);
    // Verify the position is correct:
    // 3 emoji × 4 bytes = 12 bytes
    // " heading" = 8 bytes
    // "\n\n" = 2 bytes
    // Total = 22 bytes
    assert_eq!(pos, 22);
    // Verify we can slice at this position
    assert_eq!(&content[pos..pos + len], "```");
}

#[test]
fn test_find_yaml_fence_with_cjk_before() {
    // CJK characters (3 bytes each)
    let content = "你好世界\n\n```yaml\nfoo";
    let (pos, len) = find_yaml_fence(content).unwrap();
    assert_eq!(len, 3);
    // 12 bytes for CJK + 2 bytes for newlines
    assert_eq!(pos, 14);
    assert_eq!(&content[pos..pos + len], "```");
}

#[test]
fn test_extract_yaml_metadata_with_ranges_basic() {
    let content = "PREFIX\n<!-- loom METADATA -->\n\n```yaml\nfoo: 1\n```\n\n<!-- END loom METADATA -->\nSUFFIX";
    let extracted = extract_yaml_metadata_with_ranges(content).unwrap();
    assert_eq!(extracted.yaml.trim(), "foo: 1");

    // metadata_block_range must span from START marker to (excl) END marker
    let start = content.find("<!-- loom METADATA").unwrap();
    let end = content.find("<!-- END loom METADATA").unwrap();
    assert_eq!(extracted.metadata_block_range, start..end);

    // yaml_fence_range must cover the opening fence through (excl) closing fence
    let fence_open = content.find("```yaml").unwrap();
    let yaml_body_start = fence_open + "```yaml".len();
    let fence_close = content[yaml_body_start..].find("```").unwrap() + yaml_body_start;
    assert_eq!(extracted.yaml_fence_range, fence_open..fence_close);
}

#[test]
fn test_extract_yaml_metadata_with_ranges_four_backticks() {
    let content =
        "<!-- loom METADATA -->\n\n````yaml\nfoo: 1\n```inner\n````\n\n<!-- END loom METADATA -->";
    let extracted = extract_yaml_metadata_with_ranges(content).unwrap();
    // 4-backtick fence is recognised; the inner 3-backtick is NOT a close.
    assert!(extracted.yaml.contains("```inner"));
    // The fence range should end where the 4-backtick closing fence starts,
    // not where the inner 3-backtick lives.
    let close_pos = content.rfind("````").unwrap();
    assert_eq!(extracted.yaml_fence_range.end, close_pos);
}

#[test]
fn test_extract_yaml_metadata_with_ranges_crlf_preserved() {
    // CRLF line endings: ranges must be byte-accurate so splicing leaves
    // the surrounding prose's \r\n intact.
    let content = "PREFIX\r\n<!-- loom METADATA -->\r\n\r\n```yaml\r\nfoo: 1\r\n```\r\n\r\n<!-- END loom METADATA -->\r\nSUFFIX";
    let extracted = extract_yaml_metadata_with_ranges(content).unwrap();
    // Body still contains the CR before \n
    assert!(extracted.yaml.contains("foo: 1"));
    let start = content.find("<!-- loom METADATA").unwrap();
    let end = content.find("<!-- END loom METADATA").unwrap();
    assert_eq!(extracted.metadata_block_range, start..end);
    // Reconstruct: prefix + metadata_block + END suffix must equal original
    let prefix = &content[..extracted.metadata_block_range.start];
    let block = &content[extracted.metadata_block_range.clone()];
    let suffix = &content[extracted.metadata_block_range.end..];
    let recon: String = [prefix, block, suffix].concat();
    assert_eq!(recon, content);
}

#[test]
fn test_extract_yaml_metadata_with_ranges_ignores_prose_mention() {
    // A prose mention of "loom METADATA" without the HTML-comment opener
    // must not be picked as the START marker.
    let content = "First we mention the loom METADATA block in prose.\n\n<!-- loom METADATA -->\n\n```yaml\nfoo: 1\n```\n\n<!-- END loom METADATA -->";
    let extracted = extract_yaml_metadata_with_ranges(content).unwrap();
    let real_start = content.find("<!-- loom METADATA").unwrap();
    assert_eq!(extracted.metadata_block_range.start, real_start);
}

#[test]
fn test_extract_yaml_metadata_with_utf8() {
    let content = r#"
# 测试计划 🎉

Some content with emoji 🚀

---

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "テスト"
```

<!-- END loom METADATA -->
"#;

    let yaml = extract_yaml_metadata(content).unwrap();
    assert!(yaml.contains("loom:"));
    assert!(yaml.contains("stage-1"));
    assert!(yaml.contains("テスト"));
}

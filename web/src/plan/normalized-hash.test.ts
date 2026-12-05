import { expect, it } from "vitest";

import { normalizedHash } from "./normalized-hash";

it("test_hashes_the_empty_text_as_sha256", () => {
  expect(normalizedHash("")).toBe(
    "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
  );
});

it("test_ignores_line_endings_and_trailing_blanks_but_keeps_the_final_newline", () => {
  expect(normalizedHash("a \r\nb\t")).toBe(normalizedHash("a\nb"));
  expect(normalizedHash("a\nb\n")).not.toBe(normalizedHash("a\nb"));
});

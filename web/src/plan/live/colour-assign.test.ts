import { describe, expect, it } from "vitest";

import fixture from "@/plan/api/fixtures/presence-colours.json";

import { assignColour } from "./colour-assign";
import { hueOfName, nameKey } from "./hue";

describe("assigning a colour to a name", () => {
  // The Rust side reads the same file (`colours_tests.rs`), so the two cannot drift apart.
  it("test_assign_matches_the_fixture_the_server_is_tested_against", () => {
    expect(fixture.cases.length).toBeGreaterThan(40);
    for (const { name, present, colour } of fixture.cases) {
      expect(
        assignColour(present, name),
        `${JSON.stringify(name)} among ${present.length}`,
      ).toEqual(colour);
    }
  });

  it("test_the_fixture_covers_the_hashed_colour_and_the_moved_one", () => {
    const moved = fixture.cases.filter(
      ({ name, colour }) => colour.l !== 1 || colour.c !== 1 || colour.hue !== hueOfName(name),
    );
    expect(moved.length).toBeGreaterThan(5);
    expect(fixture.cases.length - moved.length).toBeGreaterThan(10);
  });

  it("test_a_name_is_keyed_by_unicode_white_space_and_lower_case", () => {
    expect(nameKey("  Ada ")).toBe("ada");
    // String.trim strips U+FEFF; the server's trim does not.
    expect(nameKey("﻿Ada")).toBe("﻿ada");
    expect(nameKey("\u0085Ada ")).toBe("ada");
  });
});

import { cleanup, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { configResponseSchema } from "@/api/config";
import { entry, fakeClient, renderAt, snapshot } from "@/test/settings-kit";

const NOTE = "this project keeps its docs in doc/";
const originalMatchMedia = window.matchMedia;

/// The snapshot passes through the wire schema first, so a schema that
/// strips `note` leaves the dialog nothing to render.
function noteClient() {
  const data = snapshot();
  data.entries.push(
    entry({
      name: "docs.root",
      kind: { type: "string" },
      default: "doc",
      user: { value: "doc", set: false },
      effective: { value: "doc", source: "default" },
      note: NOTE,
    }),
  );
  return fakeClient(configResponseSchema.parse(data)).client;
}

function forcePhoneWidth() {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: (query: string) => ({
      matches: query === "(max-width: 699px)",
      media: query,
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    }),
  });
}

async function noteTexts(): Promise<string[]> {
  await screen.findByText("root", { selector: ".settings-key-name" });
  return Array.from(document.querySelectorAll(".settings-note"), (node) => node.textContent);
}

afterEach(() => {
  cleanup();
  Object.defineProperty(window, "matchMedia", { configurable: true, value: originalMatchMedia });
});

describe("settings docs root note", () => {
  it("shows the docs.root note in the lanes table and in the phone cards", async () => {
    renderAt("?settings=1", noteClient());
    expect(await noteTexts()).toEqual([NOTE]);
    expect(document.querySelector("table")).toBeTruthy();
    cleanup();

    forcePhoneWidth();
    renderAt("?settings=1", noteClient());
    expect(await noteTexts()).toEqual([NOTE]);
    expect(document.querySelector(".settings-cards")).toBeTruthy();
  });
});

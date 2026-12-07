import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { atom, type createStore } from "jotai";
import { useAtomValue } from "jotai/react";
import { MemoryRouter } from "react-router";
import { expect, it, vi } from "vitest";

import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { hashesAtom } from "@/plan/review/live";
import { serverInfoAtom } from "@/plan/state/atoms";

import { SettleControl } from "./settle-control";
import { S01, renderWithProject, useContractFixtures } from "./trace-ui.contracts.helpers";

useContractFixtures();

const BUILT = { kind: "changed_after", slug: "demo-first", built: "2026-10-17", base_commit: "b" };
const COMPARISON = {
  feature: "demo",
  before: "Earlier.",
  after: "Now.",
  from: "1".repeat(40),
  to: "current",
  passages: [],
  contributors: [],
};
const DIALOG = { name: "Changed after demo-first was built" };

/** The opened document's save hash, which the page sets when `/api/doc` answers. */
const hashAtom = atom<string | null>(null);

function Harness({ locked }: { locked?: boolean }) {
  const hash = useAtomValue(hashAtom);
  return (
    <MemoryRouter>
      <SettleControl feature="demo" path={S01} hash={hash} locked={locked} />
    </MemoryRouter>
  );
}

/** Mounts the heading's control with the build notes answering `built.ok` or a server error. */
function mount(role: "owner" | "viewer" = "owner") {
  const built = { ok: true };
  const stubbed = globalThis.fetch;
  const asked: URL[] = [];
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
    const url = new URL(String(input), "http://localhost");
    asked.push(url);
    if (url.pathname === "/api/built") {
      return Promise.resolve(
        built.ok
          ? Response.json({ notes: [BUILT] })
          : Response.json({ error: "internal", message: "boom" }, { status: 500 }),
      );
    }
    if (url.pathname === "/api/history/compare") return Promise.resolve(Response.json(COMPARISON));
    if (url.pathname === "/api/at-commit") {
      return Promise.resolve(
        Response.json({ path: url.searchParams.get("path"), text: "Before." }),
      );
    }
    return stubbed(input, init);
  });
  let held: ReturnType<typeof createStore> | undefined;
  renderWithProject(<Harness />, (store) => {
    held = store;
    store.set(hashAtom, null);
    store.set(serverInfoAtom, hostedInfo({ hosted: { open: role === "owner" } }));
    store.set(featureRolesAtom, new Map([["demo", role]]));
  });
  const store = held!;
  const builtAsked = () => asked.filter(({ pathname }) => pathname === "/api/built").length;
  return { store, built, builtAsked };
}

const changesButton = () => screen.findByRole("button", { name: "See what changed" });
const interactive = () => document.querySelector(".trace-settle-button");

it("keeps the dialog open when the document's hash loads under it", async () => {
  const { store } = mount();
  fireEvent.click(await changesButton());
  await screen.findByRole("dialog", DIALOG);
  expect(interactive()).toBeNull();

  act(() => store.set(hashAtom, "sha256:5e771ed0c0ffee"));

  await waitFor(() => expect(interactive()).not.toBeNull());
  expect(screen.getByRole("dialog", DIALOG)).toBeTruthy();
});

it("keeps focus on the button when the document's hash loads beside it", async () => {
  const { store } = mount();
  const button = await changesButton();
  button.focus();

  act(() => store.set(hashAtom, "sha256:5e771ed0c0ffee"));

  await waitFor(() => expect(interactive()).not.toBeNull());
  expect(await changesButton()).toBe(button);
  expect(document.activeElement).toBe(button);
  expect(screen.getAllByRole("button", { name: "See what changed" })).toHaveLength(1);
});

it("keeps the dialog open when the build notes refetch fails under it", async () => {
  const { store, built, builtAsked } = mount();
  fireEvent.click(await changesButton());
  await screen.findByRole("dialog", DIALOG);
  built.ok = false;

  act(() => store.set(hashesAtom, { head: "c2", docs: {} }));

  await waitFor(() => expect(builtAsked()).toBe(2));
  await act(async () => {});
  expect(screen.getByRole("dialog", DIALOG)).toBeTruthy();
});

it("keeps a non-owner's dialog open when the build notes refetch fails under it", async () => {
  const { store, built, builtAsked } = mount("viewer");
  fireEvent.click(await changesButton());
  await screen.findByRole("dialog", DIALOG);
  built.ok = false;

  act(() => store.set(hashesAtom, { head: "c2", docs: {} }));

  await waitFor(() => expect(builtAsked()).toBe(2));
  await act(async () => {});
  expect(screen.getByRole("dialog", DIALOG)).toBeTruthy();
});

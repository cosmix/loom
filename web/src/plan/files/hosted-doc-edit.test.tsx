import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import { TooltipProvider } from "@/components/ui/tooltip";
import tree from "@/plan/api/fixtures/files-tree.json";
import { doc as section, fake, source } from "@/plan/editor/edit-mode-kit";
import { FeatureLayout } from "@/plan/feature/feature-layout";
import { FileMode } from "@/plan/files/file-mode";
import { desktopMedia, hostedInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";

import { HeadingActions } from "./doc-heading-view";

vi.mock("@/plan/editor/load", () => ({ loadCodeMirror: () => Promise.resolve(fake) }));

const doc = { ...section, path: "doc/product/demo/index.md", kind: "vision" as const };

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  localStorage.clear();
});

function stubFiles() {
  let current = doc;
  const save = vi.fn((path: string | null, text: string) => {
    if (path !== "product/demo/index.md") return new Response(null, { status: 404 });
    current = { ...current, hash: "sha256:saved", text };
    return Response.json({ result: "saved", hash: current.hash, validation: null });
  });
  vi.stubGlobal("fetch", async (input: string, init?: RequestInit) => {
    const { pathname, searchParams } = new URL(input, "http://localhost");
    if (pathname === "/api/doc") return Response.json(current);
    if (pathname === "/api/tree") return Response.json(tree);
    if (pathname === "/api/save") return save(searchParams.get("path"), String(init?.body));
    return Response.json({ error: "not_found" }, { status: 404 });
  });
  return save;
}

it("test_save_feature_document_from_files_without_claude_or_planner_level", async () => {
  desktopMedia();
  const save = stubFiles();
  const store = storeWithServer(hostedInfo());
  store.set(featureRolesAtom, new Map([["demo", "editor"]]));
  const router = createMemoryRouter(
    [
      {
        path: "/f/:feature",
        element: <FeatureLayout />,
        children: [{ index: true, element: <HeadingActions doc={doc} pressureActive={false} /> }],
      },
      { path: "/files/*", element: <FileMode /> },
      { path: "/", element: <p>Home</p> },
    ],
    { initialEntries: ["/f/demo"] },
  );
  render(
    <Provider store={store}>
      <TooltipProvider>
        <RouterProvider router={router} />
      </TooltipProvider>
    </Provider>,
  );
  fireEvent.click(screen.getByRole("link", { name: "Edit" }));
  expect((await source()).readOnly).toBe(false);
  const text = "# Product\n\nEdited without Claude.\n";
  fireEvent.input(await source(), { target: { value: text } });
  act(() => store.set(featureRolesAtom, new Map([["demo", "viewer"]])));
  await waitFor(async () => expect((await source()).readOnly).toBe(true));
  act(() => store.set(featureRolesAtom, new Map([["demo", "editor"]])));
  await waitFor(async () => expect((await source()).readOnly).toBe(false));
  expect((await source()).value).toBe(text);
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  fireEvent.click(await screen.findByRole("button", { name: "Save and close" }));
  await waitFor(() => expect(save).toHaveBeenCalledWith("product/demo/index.md", text));
  await screen.findByText("Edited without Claude.");
  expect(store.get(roleFeatureAtom)).toBe("demo");
  await act(() => router.navigate("/"));
  expect(store.get(roleFeatureAtom)).toBeNull();
});

import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider } from "jotai/react";
import * as decoding from "lib0/decoding";
import * as encoding from "lib0/encoding";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeAll, expect, it, onTestFinished, vi } from "vitest";
import * as sync from "y-protocols/sync";
import * as Y from "yjs";

import { TooltipProvider } from "@/components/ui/tooltip";
import tree from "@/plan/api/fixtures/files-tree.json";
import { doc as section } from "@/plan/editor/edit-mode-kit";
import { FeatureLayout } from "@/plan/feature/feature-layout";
import { FileMode } from "@/plan/files/file-mode";
import { desktopMedia, hostedInfo, storeWithServer } from "@/plan/hosted/hosted-core-contracts-kit";
import { decodeFrame, encodeFrame, FrameKind } from "@/plan/live/frames";
import { featureRolesAtom, roleFeatureAtom } from "@/plan/members/role-atoms";
import { connectionAtom, planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { docRel } from "./address";
import { HeadingActions } from "./doc-heading-view";

const doc = { ...section, path: "doc/product/demo/index.md", kind: "vision" as const };
const path = docRel(doc.path);

beforeAll(() => {
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  localStorage.clear();
});

function stubFiles() {
  const save = vi.fn(() => new Response(null, { status: 500 }));
  vi.stubGlobal("fetch", async (input: string, init?: RequestInit) => {
    const { pathname } = new URL(input, "http://localhost");
    if (pathname === "/api/doc") return Response.json(doc);
    if (pathname === "/api/tree") return Response.json(tree);
    if (pathname === "/api/save" && init?.method === "POST") return save();
    return Response.json({ error: "not_found" }, { status: 404 });
  });
  return save;
}

function renderHostedFiles() {
  desktopMedia();
  const save = stubFiles();
  const store = storeWithServer(hostedInfo());
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(connectionAtom, (current) => ({ ...current, phase: "open" }));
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
  return { router, store, socket, save };
}

async function syncDocument(
  socket: ReturnType<typeof fakePlanSocket>,
  server: Y.Doc,
  channel: number,
) {
  await waitFor(() =>
    expect(socket.send).toHaveBeenCalledWith({ type: "live", command: "open", path }),
  );
  socket.receive({
    type: "live",
    event: "opened",
    path,
    channel,
    incarnation: "test",
    editable: true,
  });
  const encoder = encoding.createEncoder();
  sync.writeSyncStep2(encoder, server);
  socket.receiveBinary(
    encodeFrame(FrameKind.Sync, channel, encoding.toUint8Array(encoder)).slice().buffer,
  );
}

function applyClientEdits(
  socket: ReturnType<typeof fakePlanSocket>,
  server: Y.Doc,
  channel: number,
) {
  for (const [bytes] of socket.sendBinary.mock.calls) {
    const frame = decodeFrame(bytes);
    if (frame?.kind !== FrameKind.Sync || frame.channel !== channel) continue;
    const decoder = decoding.createDecoder(frame.payload);
    if (decoding.readVarUint(decoder) === sync.messageYjsUpdate)
      sync.readUpdate(decoder, server, null);
  }
}

function sourceView(editor: HTMLElement) {
  const root = editor.closest<HTMLElement>(".cm-editor");
  const view = root && EditorView.findFromDOM(root);
  if (!view) throw new Error("Missing editor");
  return view;
}

it("test_sync_feature_document_from_files_without_claude_or_planner_level", async () => {
  const { router, store, socket, save } = renderHostedFiles();
  const server = new Y.Doc();
  onTestFinished(() => server.destroy());
  const ytext = server.getText("text");
  ytext.insert(0, "# Product\n\nLive text.\n");
  fireEvent.click(screen.getByRole("link", { name: "Edit" }));
  await syncDocument(socket, server, 1);
  const editor = await screen.findByLabelText("Document source");
  const view = sourceView(editor);
  expect(editor.getAttribute("contenteditable")).toBe("true");
  expect(view.state.doc.toString()).toBe(ytext.toString());

  socket.sendBinary.mockClear();
  const text = "# Product\n\nEdited without Claude.\n";
  act(() => view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } }));
  applyClientEdits(socket, server, 1);
  expect(ytext.toString()).toBe(text);

  act(() => store.set(featureRolesAtom, new Map([["demo", "viewer"]])));
  const source = () => screen.getByLabelText("Document source");
  await waitFor(() => expect(source().getAttribute("contenteditable")).toBe("false"));
  act(() => store.set(featureRolesAtom, new Map([["demo", "editor"]])));
  await waitFor(() => expect(source().getAttribute("contenteditable")).toBe("true"));
  expect(sourceView(source()).state.doc.toString()).toBe(text);
  expect(screen.queryByRole("button", { name: /^save$/i })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("button", { name: /^save and close$/i })).toBeNull();
  // The reader takes over the editor's live channel when Done is clicked.
  expect(await screen.findByText("Edited without Claude.", { selector: "p" })).toBeTruthy();
  expect(store.get(roleFeatureAtom)).toBe("demo");
  const closeChannel = { type: "live", command: "close", channel: 1 };
  expect(socket.send).not.toHaveBeenCalledWith(closeChannel);
  await act(() => router.navigate("/"));
  expect(store.get(roleFeatureAtom)).toBeNull();
  await waitFor(() => expect(socket.send).toHaveBeenCalledWith(closeChannel));
  expect(save).not.toHaveBeenCalled();
});

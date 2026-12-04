import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { atom, createStore } from "jotai/vanilla";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider, useSearchParams } from "react-router";
import { afterEach, beforeAll, expect, it, vi } from "vitest";
import { Awareness } from "y-protocols/awareness";
import { Doc } from "yjs";

import { TooltipProvider } from "@/components/ui/tooltip";
import planFixture from "@/plan/api/fixtures/files-doc-plan.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import { docViewSchema } from "@/plan/api/schema-files";
import { EditMode } from "@/plan/editor/edit-mode";
import { docRel, toAddress } from "@/plan/files/address";
import { docChangedAtom } from "@/plan/files/atoms";
import { planRecordOffset } from "@/plan/files/plan/source-offset";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { openLiveDoc, type LiveDocHandle } from "./provider";

vi.mock("./provider", () => ({
  openLiveDoc: vi.fn(),
  ORIGIN_LOCAL: Symbol("live local"),
}));

const doc = docViewSchema.parse(docFixture);
const liveSource =
  "# Product\n\nA new introduction\n\n## Purpose\n\nText received over live sync\n";
const documents: Doc[] = [];

beforeAll(() => {
  Range.prototype.getBoundingClientRect = () => new DOMRect();
  Range.prototype.getClientRects = () => [] as unknown as DOMRectList;
});

afterEach(() => {
  cleanup();
  for (const ydoc of documents.splice(0)) ydoc.destroy();
  vi.restoreAllMocks();
});

function EditRoute({ openedDoc }: { openedDoc: typeof doc }) {
  const [params] = useSearchParams();
  return params.get("edit") === "1" ? <EditMode doc={openedDoc} /> : null;
}

function renderHosted({ editable = true, openedDoc = doc, source = liveSource } = {}) {
  const store = createStore();
  const socket = fakePlanSocket();
  store.set(planSocketAtom, socket.socket);
  store.set(serverInfoAtom, {
    project: "example",
    project_key: "example",
    port: 7272,
    remote: false,
    read_only: [],
    stopping: false,
    you: { public_id: "ada", name: "Ada" },
    hosted: { open: true, may_create: true, needs_nickname: false, email_identifies: false },
  });
  const ydoc = new Doc();
  documents.push(ydoc);
  const ytext = ydoc.getText("text");
  ytext.insert(0, source);
  const live: LiveDocHandle = {
    path: docRel(openedDoc.path),
    ydoc,
    ytext,
    awareness: new Awareness(ydoc),
    incarnation: "test",
    editable,
    synced: Promise.resolve(),
    status: atom("saved" as const),
    close: vi.fn(),
    onAck: () => () => {},
    onReplaced: () => () => {},
  };
  vi.mocked(openLiveDoc).mockReturnValue(live);
  const router = createMemoryRouter(
    [{ path: "/files/*", element: <EditRoute openedDoc={openedDoc} /> }],
    { initialEntries: [`${toAddress(openedDoc.path)}?edit=1`] },
  );
  render(
    <Provider store={store}>
      <TooltipProvider>
        <main>
          <RouterProvider router={router} />
        </main>
      </TooltipProvider>
    </Provider>,
  );
  return { live, router, socket, store, ytext };
}

it("test_render_document_when_feature_role_drops", async () => {
  const { live, socket, ytext } = renderHosted();
  await screen.findByLabelText("Document source");
  socket.receive({ type: "live", event: "role_changed", feature: "other", role: "commenter" });
  socket.receive({ type: "live", event: "role_changed", feature: "demo", role: "editor" });
  expect(screen.getByLabelText("Document source")).toBeTruthy();

  socket.receive({ type: "live", event: "role_changed", feature: "demo", role: "commenter" });

  expect(screen.queryByLabelText("Document source")).toBeNull();
  expect(vi.mocked(openLiveDoc).mock.invocationCallOrder.at(-1)).toBeLessThan(
    vi.mocked(live.close).mock.invocationCallOrder[0],
  );
  expect(screen.getByRole("status").textContent).toBe(
    "Your role in this feature changed to commenter",
  );
  expect(await screen.findByText("Text received over live sync", { selector: "p" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Purpose" }).id).toBe("purpose");
  act(() => ytext.insert(ytext.length, "\nA later remote edit\n"));
  expect(await screen.findByText("A later remote edit", { selector: "p" })).toBeTruthy();
});

it("test_keep_reading_position_after_feature_role_drops", async () => {
  const { socket, ytext } = renderHosted();
  await screen.findByLabelText("Document source");
  socket.receive({ type: "live", event: "role_changed", feature: "demo", role: "commenter" });
  const scroller = screen.getByRole("main");
  const passage = "Text received over live sync";
  await screen.findByText(passage);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (
    this: HTMLElement,
  ) {
    if (this === scroller) return new DOMRect(0, 0, 400, 200);
    if (this.textContent !== passage) return new DOMRect();
    const top = screen.queryByText("Inserted above the passage") ? 100 : 60;
    return new DOMRect(0, top, 400, 20);
  });

  act(() => ytext.insert(0, "Inserted above the passage\n\n"));

  await screen.findByText("Inserted above the passage");
  expect(scroller.scrollTop).toBe(40);
});

it("test_render_plan_record_with_full_source_offsets_after_feature_role_drops", async () => {
  const plan = docViewSchema.parse(planFixture);
  const openedDoc = { ...doc, kind: plan.kind, plan: plan.plan };
  const prefix = "😀 Plan introduction\n\n<!-- loom METADATA -->\n<!-- END loom METADATA -->\n\n";
  const passage = "Pressure test record";
  const { socket, ytext } = renderHosted({ openedDoc, source: `${prefix}${passage}\n` });
  await screen.findByLabelText("Document source");

  socket.receive({ type: "live", event: "role_changed", feature: "demo", role: "commenter" });

  const record = await screen.findByText(passage, { selector: "p" });
  const prose = screen.getByText("😀 Plan introduction", { selector: "p" });
  expect(planRecordOffset(record) + Number(record.dataset.srcStart)).toBe(prefix.length);
  expect(planRecordOffset(prose)).toBe(0);

  const insertion = "New prose\n\n";
  act(() => ytext.insert(0, insertion));
  await screen.findByText("New prose");
  const updatedRecord = screen.getByText(passage, { selector: "p" });
  expect(planRecordOffset(updatedRecord) + Number(updatedRecord.dataset.srcStart)).toBe(
    prefix.length + insertion.length,
  );
});

it("test_leave_hosted_edit_after_changes_without_saving", async () => {
  const { router, store } = renderHosted();
  const editor = await screen.findByLabelText("Document source");
  const view = EditorView.findFromDOM(editor.closest(".cm-editor") as HTMLElement);
  if (!view) throw new Error("Missing editor");
  const storeDraft = vi.spyOn(Storage.prototype, "setItem");
  const confirm = vi.spyOn(window, "confirm");
  act(() => view.dispatch({ changes: { from: 0, insert: "My edit\n" } }));
  act(() => store.set(docChangedAtom, { [doc.path]: "sha256:new" }));
  fireEvent.blur(window);

  expect(storeDraft).not.toHaveBeenCalled();
  expect(screen.queryByText(/Changed on disk/)).toBeNull();
  expect(screen.queryByRole("button", { name: /^Save$/ })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Done" }));
  expect(screen.queryByRole("alertdialog", { name: "Unsaved changes" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Save and close$/ })).toBeNull();
  expect(router.state.location.search).toBe("");
  expect(confirm).not.toHaveBeenCalled();
});

it("test_open_read_only_when_live_handle_is_read_only", async () => {
  renderHosted({ editable: false });
  const editor = await screen.findByLabelText("Document source");
  expect(editor.getAttribute("contenteditable")).toBe("false");
});

it("test_update_read_only_when_same_handle_reopens", async () => {
  const { live, socket } = renderHosted();
  const editor = await screen.findByLabelText("Document source");
  expect(editor.getAttribute("contenteditable")).toBe("true");
  Object.assign(live, { editable: false });
  socket.receive({
    type: "live",
    event: "opened",
    path: live.path,
    channel: 2,
    incarnation: live.incarnation,
    editable: false,
  });
  expect(editor.getAttribute("contenteditable")).toBe("false");
});

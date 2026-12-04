import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";
import { clearDrafts, findDrafts, loadDraft, saveDraft } from "./drafts";

function useProject(project_key: string) {
  store.set(serverInfoAtom, {
    project: project_key,
    project_key,
    port: 7272,
    remote: false,
    read_only: [],
    stopping: false,
    you: { public_id: "aaaaaaaaaaaaaaaa", name: "Ada" },
  });
}

function useHostedPerson(id: string) {
  const server = store.get(serverInfoAtom)!;
  store.set(serverInfoAtom, {
    ...server,
    hosted: { open: false, needs_nickname: false, may_create: true, email_identifies: true },
  });
  store.set(youAtom, { ...server.you, person: { id, display_name: "Ada" } });
}

beforeEach(() => {
  localStorage.clear();
  useProject("first");
});

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
  store.set(serverInfoAtom, null);
  store.set(youAtom, null);
});

describe("draft storage", () => {
  it("test_keeps_the_solo_key_even_when_you_has_a_person", () => {
    const solo = store.get(serverInfoAtom)!;
    store.set(youAtom, { ...solo.you, person: { id: "ada", display_name: "Ada" } });
    expect(saveDraft("doc/a.md", "h1", "solo text", "editor")).toBe("saved");
    expect(localStorage.key(0)).toBe("loom-plan-draft:first:doc/a.md:h1:editor");
    expect(loadDraft("doc/a.md", "h1")).toBe("solo text");
  });

  it("test_isolates_hosted_drafts_by_person_id_in_one_project", () => {
    useHostedPerson("nick:one");
    expect(saveDraft("doc/a.md", "h1", "private draft", "editor")).toBe("saved");
    expect(localStorage.key(0)).toBe("loom-plan-draft:nick:one:first:doc/a.md:h1:editor");

    useHostedPerson("nick:two");
    expect(findDrafts("doc/a.md")).toEqual([]);
    expect(saveDraft("doc/a.md", "h1", "other draft", "editor")).toBe("saved");
    clearDrafts("doc/a.md", "editor");
    expect(findDrafts("doc/a.md")).toEqual([]);

    useHostedPerson("nick:one");
    expect(loadDraft("doc/a.md", "h1")).toBe("private draft");
  });

  it("test_hides_solo_drafts_and_skips_writes_without_a_hosted_identity", () => {
    expect(saveDraft("doc/a.md", "h1", "solo draft", "editor")).toBe("saved");
    useHostedPerson("ada");
    store.set(youAtom, null);
    expect(loadDraft("doc/a.md", "h1")).toBeNull();
    expect(saveDraft("doc/a.md", "h1", "hosted draft", "editor")).toBe("unavailable");
    clearDrafts("doc/a.md", "editor");

    useProject("first");
    expect(loadDraft("doc/a.md", "h1")).toBe("solo draft");
  });

  it("isolates projects, paths and hashes, lists newest first, and clears only the path", () => {
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(1);
    expect(saveDraft("a.md", "h1", "one")).toBe("saved");
    now.mockReturnValue(2);
    expect(saveDraft("a.md", "h2", "two")).toBe("saved");
    saveDraft("a.md:other", "h1", "other path");
    useProject("second");
    saveDraft("a.md", "h1", "other project");
    expect(loadDraft("a.md", "h1")).toBe("other project");
    useProject("first");
    expect(findDrafts("a.md")).toEqual([
      { openedHash: "h2", text: "two", savedAt: 2, editorId: expect.any(String) },
      { openedHash: "h1", text: "one", savedAt: 1, editorId: expect.any(String) },
    ]);
    clearDrafts("a.md");
    expect(loadDraft("a.md", "h1")).toBeNull();
    expect(loadDraft("a.md:other", "h1")).toBe("other path");
    useProject("second");
    expect(loadDraft("a.md", "h1")).toBe("other project");
  });

  it("keeps one copy per tab and clears only the calling tab's copy", () => {
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(1);
    saveDraft("a.md", "h1", "tab one", "tab-1");
    now.mockReturnValue(2);
    saveDraft("a.md", "h1", "tab two", "tab-2");
    expect(findDrafts("a.md").map((draft) => draft.text)).toEqual(["tab two", "tab one"]);
    clearDrafts("a.md", "tab-1");
    expect(findDrafts("a.md").map((draft) => draft.text)).toEqual(["tab two"]);
    clearDrafts("a.md", "tab-2");
    expect(findDrafts("a.md")).toEqual([]);
  });

  it("names the editor that wrote each copy", () => {
    saveDraft("a.md", "h1", "tab one", "tab-1");
    expect(findDrafts("a.md").map((draft) => draft.editorId)).toEqual(["tab-1"]);
  });

  it("handles unavailable storage and missing project information", () => {
    store.set(serverInfoAtom, null);
    expect(saveDraft("a", "h", "text")).toBe("unavailable");
    useProject("first");
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    localStorage.setItem("loom-plan-draft:broken", "x");
    expect(loadDraft("a", "h")).toBeNull();
    expect(findDrafts("a")).toEqual([]);
    expect(saveDraft("a", "h", "text")).toBe("unavailable");
    expect(() => clearDrafts("a")).not.toThrow();
  });

  it("enforces byte limits and evicts the oldest drafts across projects", () => {
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(1);
    saveDraft("a", "h", "a".repeat(1024 * 1024));
    now.mockReturnValue(2);
    useProject("second");
    saveDraft("b", "h", "b".repeat(1024 * 1024));
    now.mockReturnValue(3);
    expect(saveDraft("c", "h", "é")).toBe("saved");
    useProject("first");
    expect(loadDraft("a", "h")).toBeNull();
    useProject("second");
    expect(loadDraft("b", "h")).not.toBeNull();
    expect(saveDraft("c", "h", "é".repeat(524289))).toBe("too_large");
    expect(loadDraft("c", "h")).toBe("é");
  });

  it("evicts oldest drafts on quota errors without touching other keys", () => {
    const now = vi.spyOn(Date, "now");
    now.mockReturnValue(1);
    saveDraft("old", "h", "old");
    now.mockReturnValue(2);
    saveDraft("new", "h", "new");
    localStorage.setItem("other-module", "keep");
    const original = Storage.prototype.setItem;
    let failures = 1;
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (
      this: Storage,
      key: string,
      value: string,
    ) {
      if (failures-- > 0) throw new DOMException("full", "QuotaExceededError");
      return original.call(this, key, value);
    });
    expect(saveDraft("target", "h", "target")).toBe("saved");
    expect(loadDraft("old", "h")).toBeNull();
    expect(loadDraft("new", "h")).toBe("new");
    expect(localStorage.getItem("other-module")).toBe("keep");
    failures = 10;
    expect(saveDraft("last", "h", "last")).toBe("storage_full");
    expect(localStorage.getItem("other-module")).toBe("keep");
  });
});

describe("draft paths", () => {
  it("keys one document the same whether its path is doc-relative or repo-relative", () => {
    expect(saveDraft("product/a.md", "h1", "from doc-relative")).toBe("saved");
    expect(loadDraft("doc/product/a.md", "h1")).toBe("from doc-relative");
    expect(saveDraft("doc/product/a.md", "h1", "from repo-relative")).toBe("saved");
    expect(findDrafts("product/a.md")).toEqual([
      {
        openedHash: "h1",
        text: "from repo-relative",
        savedAt: expect.any(Number),
        editorId: expect.any(String),
      },
    ]);
    expect(localStorage.length).toBe(1);

    clearDrafts("product/a.md");
    expect(findDrafts("doc/product/a.md")).toEqual([]);
  });
});

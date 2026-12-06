import { cleanup, render } from "@testing-library/react";
import { Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, beforeEach, expect, it } from "vitest";

import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import { AssistantProse } from "@/plan/chat/items";
import { serverInfoAtom } from "@/plan/state/atoms";
import { store } from "@/state/store";

beforeEach(() => {
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, docs_root: "docs" }));
});

afterEach(() => {
  cleanup();
  store.set(serverInfoAtom, null);
});

function hrefs(markdown: string): (string | null)[] {
  const { container } = render(
    <Provider store={store}>
      <MemoryRouter>
        <AssistantProse markdown={markdown} />
      </MemoryRouter>
    </Provider>,
  );
  return Array.from(container.querySelectorAll("a"), (link) => link.getAttribute("href"));
}

it("a repository path under the docs root opens as a document", () => {
  expect(hrefs("[plan](docs/plans/PLAN-a.md)")).toEqual(["/files/plans/PLAN-a.md"]);
});

it("a relative link resolves from the docs root's README", () => {
  expect(hrefs("[plan](plans/PLAN-a.md)")).toEqual(["/files/plans/PLAN-a.md"]);
});

it("a path under the default directory is no document once the root is docs", () => {
  expect(hrefs("[plan](doc/plans/PLAN-a.md)")).not.toEqual(["/files/plans/PLAN-a.md"]);
});

import { useCallback, useEffect, useRef, useState } from "react";

// Where focus goes on the Findings page. A change can take the button that made it off the screen
// (the row left the tile, the bar closed, the finding moved to another block), which would drop
// focus on the body.

/** The button being pressed, for a dialog to give focus back to. */
export function focused(): HTMLElement | null {
  return document.activeElement instanceof HTMLElement ? document.activeElement : null;
}

/** Called as a change of `ids` starts; the answer is called with what to say once it is saved. */
export type Follow = (ids: readonly string[]) => (message: string) => void;

/** The rows focus may go to, best first: the changed ones, those after them, those before. */
function targetsOf(ids: readonly string[]): string[] {
  const rows = [...document.querySelectorAll(".findings-row")].map((row) => row.id);
  const changed = ids.map((id) => `finding-${id}`);
  const first = rows.findIndex((row) => changed.includes(row));
  const rest = first < 0 ? rows : [...rows.slice(first + 1), ...rows.slice(0, first).reverse()];
  return [...changed, ...rest];
}

/** The first target still on screen; with no row left, a block's heading or the chosen tile. */
function land(targets: readonly string[]): void {
  for (const id of targets) {
    const row = document.getElementById(id);
    if (row === null || row.closest("[hidden]") !== null) continue;
    const control = row.querySelector<HTMLElement>("input:not(:disabled), button");
    if (control === null) continue;
    control.focus();
    return;
  }
  const heading = document.querySelector<HTMLElement>(".findings-block__title");
  const tile = document.querySelector<HTMLElement>('.coverage-tile[aria-pressed="true"]');
  (heading ?? tile)?.focus();
}

/**
 * `follow` for the page's changes, and the words its status region announces. `drawn` is whatever
 * changes when the rows on screen do: a saved change may reach them later than its answer.
 */
export function useFollowFocus(drawn: unknown): { notice: string; follow: Follow } {
  const waiting = useRef<readonly string[] | null>(null);
  const [said, setSaid] = useState({ text: "" });
  useEffect(() => {
    // The reader's own next press says where they are; the page then leaves focus alone.
    const release = () => {
      waiting.current = null;
    };
    document.addEventListener("pointerdown", release, true);
    document.addEventListener("keydown", release, true);
    return () => {
      document.removeEventListener("pointerdown", release, true);
      document.removeEventListener("keydown", release, true);
    };
  }, []);
  useEffect(() => {
    const active = document.activeElement;
    if (waiting.current === null || (active !== null && active !== document.body)) return;
    land(waiting.current);
  }, [drawn, said]);
  const follow = useCallback<Follow>((ids) => {
    waiting.current = targetsOf(ids);
    // Emptied first, so the same words are announced again.
    setSaid({ text: "" });
    return (text) => setSaid({ text });
  }, []);
  return { notice: said.text, follow };
}

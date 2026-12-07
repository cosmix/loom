import { atom } from "jotai/vanilla";
import { atomWithStorage } from "jotai/utils";

import { z } from "@/api/zod";
import { serverInfoAtom } from "@/plan/state/atoms";
import { PANEL_DEFAULT_REM, PANEL_MAX_REM, PANEL_MIN_REM } from "./panel-width";
import { storageKey, validatedStorage } from "./storage";

const clampWidth = (width: number) => Math.min(PANEL_MAX_REM, Math.max(PANEL_MIN_REM, width));

type Update<Value> = Value | ((previous: Value) => Value);

/**
 * A per-project preference kept in validated localStorage. Before the first hello there is no
 * project key, so the value lives in memory only rather than under a key shared by every project
 * on the origin.
 */
export function projectPref<Value>(name: string, fallback: Value, schema: z.ZodType<Value>) {
  const storage = validatedStorage(schema);
  const keyed = new Map<string, ReturnType<typeof atomWithStorage<Value>>>();
  const unkeyed = atom(fallback);
  const targetFor = (projectKey: string | undefined) => {
    if (projectKey == null) return unkeyed;
    let value = keyed.get(projectKey);
    if (!value) {
      value = atomWithStorage<Value>(storageKey(projectKey, name), fallback, storage, {
        getOnInit: true,
      });
      keyed.set(projectKey, value);
    }
    return value;
  };
  return atom(
    (get) => get(targetFor(get(serverInfoAtom)?.project_key)),
    (get, set, update: Update<Value>) => {
      const target = targetFor(get(serverInfoAtom)?.project_key);
      const next =
        typeof update === "function" ? (update as (previous: Value) => Value)(get(target)) : update;
      set(target, next);
    },
  );
}

// The width the reader dragged the panel to, in rem. A stored width outside the range is clamped;
// anything that is not a number reads as the default. The panel shows less when the window cannot
// spare the width (panel-width.ts); this stays what the reader chose.
const widthAtom = projectPref("panel-width", PANEL_DEFAULT_REM, z.number().transform(clampWidth));

export const panelWidthAtom = atom(
  (get) => get(widthAtom),
  (get, set, update: Update<number>) => {
    const width = typeof update === "function" ? update(get(widthAtom)) : update;
    set(widthAtom, Number.isFinite(width) ? clampWidth(width) : PANEL_DEFAULT_REM);
  },
);

/** Set once the first-hold note has been shown, per project. */
export const holdNoteSeenAtom = projectPref("hold-note-seen", false, z.boolean());

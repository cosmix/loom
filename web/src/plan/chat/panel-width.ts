import { useSyncExternalStore, type CSSProperties } from "react";

/*
 * The chat panel's width rule, in one place. The panel wants PANEL_MAX_REM and takes less when the
 * window cannot spare it: the document column keeps DOC_MIN_REM, the panel gets what is left (never
 * under PANEL_MIN_REM), and when even that does not fit the panel is the overlay sheet instead.
 *
 * DOC_MIN_REM is the document column at its narrowest: the 18rem spine, its 1px rule, the page's
 * 3.5rem gutters (the gutter is 4vw up to 3.5rem) and a 36rem reading column, which is about 60
 * characters of the reading face at its default size. The full 68ch measure needs about 67.75rem;
 * that would leave a 1440px laptop 22rem for the panel, so the column is allowed to narrow instead.
 * Revisit when the spine's or the page gutter's width (feature.css, design.css) changes.
 */
export const PANEL_MIN_REM = 20;
export const PANEL_MAX_REM = 40;
export const PANEL_DEFAULT_REM = PANEL_MAX_REM;
export const DOC_MIN_REM = 61;
/** The page left visible beside the overlay sheet, so the sheet reads as lying over the document. */
export const SHEET_STRIP_REM = 3;

/** The window width from which the panel docks: the least it takes, with the document at its least. */
export const DOCK_FROM_REM = PANEL_MIN_REM + DOC_MIN_REM;

/** The numbers chat.css reads, so the stylesheet repeats none of them. */
export const PANEL_VARS = {
  "--chat-min": `${PANEL_MIN_REM}rem`,
  "--chat-max": `${PANEL_MAX_REM}rem`,
  "--chat-doc-min": `${DOC_MIN_REM}rem`,
  "--chat-strip": `${SHEET_STRIP_REM}rem`,
} as CSSProperties;

/** The most the window allows the docked panel, in rem, for a window `viewportRem` wide. */
export function maxShownRem(viewportRem: number): number {
  return Math.max(PANEL_MIN_REM, Math.min(PANEL_MAX_REM, viewportRem - DOC_MIN_REM));
}

/** What the docked panel measures, in rem: chat.css's `clamp()` on the same numbers. */
export function shownRem(preferredRem: number, viewportRem: number): number {
  return Math.min(preferredRem, maxShownRem(viewportRem));
}

function onResize(callback: () => void): () => void {
  window.addEventListener("resize", callback);
  return () => window.removeEventListener("resize", callback);
}

/**
 * The window's width in rem, read again on every resize. Only the resize handle needs it, to say
 * what the window allows; the panel's own width is chat.css's `clamp()`, so it moves with no
 * script.
 */
export function useViewportRem(): number {
  const px = useSyncExternalStore(
    onResize,
    () => window.innerWidth,
    () => 0,
  );
  const root = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
  return px / root;
}

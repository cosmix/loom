/** The CSS length of one device pixel: "0.8px" on a screen scaled to 125%. */
export function devicePixel(ratio: number): string {
  return `${1 / (Number.isFinite(ratio) && ratio > 0 ? ratio : 1)}px`;
}

/**
 * Keeps `--device-px` on the document root at the length of one device pixel, for the page's
 * lifetime: through a browser zoom and a move to another screen. A row of small equal marks sizes
 * itself in whole device pixels with it (`round(up, 4px, var(--device-px, 1px))`): at a fractional
 * scale the browser otherwise snaps each mark's edges on its own, and equal marks come out a
 * device pixel apart in width and gap. A resolution query only reports leaving the ratio it names,
 * so each change arms a query for the new ratio.
 */
export function watchDevicePixel(view: Window = window): void {
  const arm = () => {
    view.document.documentElement.style.setProperty(
      "--device-px",
      devicePixel(view.devicePixelRatio),
    );
    if (typeof view.matchMedia !== "function") return;
    view
      .matchMedia(`(resolution: ${view.devicePixelRatio}dppx)`)
      .addEventListener("change", arm, { once: true });
  };
  arm();
}

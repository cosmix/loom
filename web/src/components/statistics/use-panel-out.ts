import { useEffect, useState, type RefObject } from "react";

/// Whether `ref`'s element has scrolled out of view past the top of the page: it is not in view
/// and its bottom edge is above the top of the scroller. The strip under the selection panel
/// shows only then. It is the one mechanism for every browser: `scroll-state` container queries
/// would tell the same for the browsers that have them, but not for the rest.
///
/// The page scrolls inside the shell's `<main>`, under the header, so the observer's root is that
/// element: against the viewport it would fire once, as the panel crossed the header's height, and
/// never again. Where no `<main>` holds the element, the viewport is the scroller.
export function usePanelOut(ref: RefObject<Element | null>): boolean {
  const [out, setOut] = useState(false);
  useEffect(() => {
    const node = ref.current;
    if (!node || typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry) return;
        const top = entry.rootBounds?.top ?? 0;
        setOut(!entry.isIntersecting && entry.boundingClientRect.bottom <= top);
      },
      { root: node.closest("main") },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [ref]);
  return out;
}

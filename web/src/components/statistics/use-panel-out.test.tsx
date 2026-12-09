import { act, cleanup, render, screen } from "@testing-library/react";
import { useRef } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { usePanelOut } from "./use-panel-out";

type Callback = (entries: Partial<IntersectionObserverEntry>[]) => void;

const observers: {
  callback: Callback;
  options: IntersectionObserverInit | undefined;
  observe: () => void;
  disconnect: () => void;
}[] = [];

class MockObserver {
  observe = vi.fn();
  disconnect = vi.fn();
  constructor(callback: Callback, options?: IntersectionObserverInit) {
    observers.push({ callback, options, observe: this.observe, disconnect: this.disconnect });
  }
}

function Probe() {
  const ref = useRef<HTMLDivElement>(null);
  const out = usePanelOut(ref);
  return (
    <div>
      <div ref={ref} />
      <output>{out ? "out" : "in"}</output>
    </div>
  );
}

/// An entry for an element at `bottom`, in a root whose top edge is at `rootTop`.
const entry = (
  isIntersecting: boolean,
  bottom: number,
  rootTop = 0,
): Partial<IntersectionObserverEntry> => ({
  isIntersecting,
  boundingClientRect: { bottom } as DOMRectReadOnly,
  rootBounds: { top: rootTop } as DOMRectReadOnly,
});

beforeEach(() => {
  observers.length = 0;
  vi.stubGlobal("IntersectionObserver", MockObserver);
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("usePanelOut", () => {
  it("is out only once the element is out of view above the top of the page", () => {
    render(<Probe />);
    const [{ callback, observe }] = observers;
    expect(observe).toHaveBeenCalledOnce();
    expect(screen.getByRole("status").textContent).toBe("in");

    act(() => callback([entry(false, -40)]));
    expect(screen.getByRole("status").textContent).toBe("out");

    act(() => callback([entry(true, 120)]));
    expect(screen.getByRole("status").textContent).toBe("in");

    // Below the viewport, not yet scrolled to: the strip has nothing to say.
    act(() => callback([entry(false, 1400)]));
    expect(screen.getByRole("status").textContent).toBe("in");
  });

  it("measures against the scrolling <main>, whose top edge is under the header", () => {
    render(
      <main>
        <Probe />
      </main>,
    );
    const [{ callback, options }] = observers;
    // The page scrolls inside main, not the viewport: observing the viewport would fire once, as
    // the panel's bottom crossed main's top edge, and never again.
    expect(options?.root).toBe(document.querySelector("main"));

    // Scrolled past the panel: its bottom is above main's top (120, below the header).
    act(() => callback([entry(false, 80, 120)]));
    expect(screen.getByRole("status").textContent).toBe("out");

    // Scrolled back up until the panel shows again.
    act(() => callback([entry(true, 300, 120)]));
    expect(screen.getByRole("status").textContent).toBe("in");

    // The panel below the fold of main is not scrolled past.
    act(() => callback([entry(false, 1400, 120)]));
    expect(screen.getByRole("status").textContent).toBe("in");
  });

  it("falls back to the viewport where no <main> holds the element", () => {
    render(<Probe />);

    expect(observers[0].options?.root).toBeNull();
  });

  it("stops observing when the element goes", () => {
    const { unmount } = render(<Probe />);

    unmount();

    expect(observers[0].disconnect).toHaveBeenCalledOnce();
  });

  it("stays in, without throwing, where there is no IntersectionObserver", () => {
    vi.stubGlobal("IntersectionObserver", undefined);

    render(<Probe />);

    expect(screen.getByRole("status").textContent).toBe("in");
  });
});

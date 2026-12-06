import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, MousePointer2 } from "lucide-react";
import { useLayoutEffect, useRef, type CSSProperties } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";

import { SAMPLE_INTERVAL_MS, type PointerSample } from "./pointer-frames";
import type { PointerLayout } from "./pointer-layout";

const ARROWS = { up: ArrowUp, down: ArrowDown, left: ArrowLeft, right: ArrowRight };

/** The name chip: the person's colour with the ink the palette pairs with it. */
const CHIP_STYLE: CSSProperties = {
  background: "var(--pointer-colour)",
  color: "var(--pointer-ink)",
};

/** The ink that reads on `colour`, which is a `var(--live-colour-N)` reference. */
function inkOf(colour: string): string {
  return colour.replace("--live-colour-", "--live-colour-ink-");
}

function useGlide(x: number, y: number, jump: boolean, sample: PointerSample) {
  const marker = useRef<HTMLDivElement>(null);
  const lastSample = useRef<PointerSample | null>(null);
  const shown = useRef<{ x: number; y: number } | null>(null);
  useLayoutEffect(() => {
    const element = marker.current!;
    const place = (px: number, py: number) => {
      shown.current = { x: px, y: py };
      element.style.transform = `translate(${px}px, ${py}px)`;
    };
    const start = shown.current;
    const moved = lastSample.current !== sample;
    lastSample.current = sample;
    if (jump || !start || !moved || (start.x === x && start.y === y)) {
      place(x, y);
      return;
    }
    let frame: number;
    const startAt = performance.now();
    const move = (now: number) => {
      // Constant speed over exactly one sample interval: the next sample takes over from where
      // the marker is, so a steady stream reads as one continuous motion, never stop and go.
      const progress = Math.min(1, Math.max(0, (now - startAt) / SAMPLE_INTERVAL_MS));
      place(start.x + (x - start.x) * progress, start.y + (y - start.y) * progress);
      if (progress < 1) frame = requestAnimationFrame(move);
    };
    frame = requestAnimationFrame(move);
    return () => cancelAnimationFrame(frame);
  }, [x, y, jump, sample]);
  return marker;
}

type PointerDisplayProps = {
  layout: PointerLayout;
  sample: PointerSample;
  name: string;
  colour: string;
  selectionColour?: string;
  reducedMotion: boolean;
  origin: { x: number; y: number };
};

export function PointerDisplay({
  layout,
  sample,
  name,
  colour,
  selectionColour,
  reducedMotion,
  origin,
}: PointerDisplayProps) {
  const { direction, alignRight, maxWidth, scroll, selection } = layout;
  const marker = useGlide(
    layout.x - origin.x,
    layout.y - origin.y,
    reducedMotion || !!direction,
    sample,
  );
  const Arrow = direction && ARROWS[direction];
  return (
    <div style={{ "--pointer-colour": colour, "--pointer-ink": inkOf(colour) } as CSSProperties}>
      {selection.map(({ left, top, right, bottom }, index) => (
        <div
          key={index}
          className="live-pointer-selection"
          style={{
            left: left - origin.x,
            top: top - origin.y,
            width: right - left,
            height: bottom - top,
            background: selectionColour,
          }}
        />
      ))}
      <div ref={marker} className="live-pointer-marker" data-direction={direction}>
        {Arrow ? (
          <button
            type="button"
            tabIndex={-1}
            className="live-pointer-edge"
            data-align-right={alignRight || undefined}
            style={{ ...CHIP_STYLE, "--pointer-edge-width": `${maxWidth}px` } as CSSProperties}
            onMouseDown={(event) => event.preventDefault()}
            onClick={scroll}
          >
            <Arrow size={14} aria-hidden="true" />
            <Untrusted text={name} />
          </button>
        ) : (
          <>
            <MousePointer2 size={18} fill="currentColor" stroke="currentColor" aria-hidden="true" />
            <span className="live-pointer-name" style={CHIP_STYLE}>
              <Untrusted text={name} />
            </span>
          </>
        )}
      </div>
    </div>
  );
}

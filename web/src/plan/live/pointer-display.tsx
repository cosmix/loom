import { ArrowDown, ArrowLeft, ArrowRight, ArrowUp, MousePointer2 } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, type CSSProperties } from "react";

import { Untrusted } from "@/plan/chat/visible-controls";

import type { PointerSample } from "./pointer-frames";
import type { PointerLayout } from "./pointer-layout";
import { createGlide } from "./pointer-motion";

const ARROWS = { up: ArrowUp, down: ArrowDown, left: ArrowLeft, right: ArrowRight };

/** The name chip: filled with the person's colour, in the ink that reads on it. */
const CHIP_STYLE: CSSProperties = {
  background: "var(--pointer-colour)",
  color: "var(--pointer-ink)",
};

/**
 * Springs the marker toward each new sample. A relayout with the same sample (scroll, resize)
 * moved the document under the marker, so the marker moves with it instead of gliding there.
 */
function useGlide(x: number, y: number, jump: boolean, sample: PointerSample) {
  const marker = useRef<HTMLDivElement>(null);
  const glide = useRef<ReturnType<typeof createGlide> | null>(null);
  const aimed = useRef<{ x: number; y: number; sample: PointerSample } | null>(null);
  useLayoutEffect(() => {
    glide.current ??= createGlide((px, py) => {
      // A frame can land after the marker unmounts and before the effect cleanup stops the glide.
      if (marker.current) marker.current.style.transform = `translate(${px}px, ${py}px)`;
    });
    const previous = aimed.current;
    aimed.current = { x, y, sample };
    if (jump || !previous) glide.current.jump(x, y);
    else if (previous.sample === sample) glide.current.shift(x - previous.x, y - previous.y);
    else glide.current.aim(x, y);
  }, [x, y, jump, sample]);
  useEffect(() => () => glide.current?.stop(), []);
  return marker;
}

type PointerDisplayProps = {
  layout: PointerLayout;
  sample: PointerSample;
  name: string;
  colour: string;
  ink: string;
  selectionColour?: string;
  reducedMotion: boolean;
  origin: { x: number; y: number };
};

type MarkerProps = Pick<
  PointerDisplayProps,
  "layout" | "sample" | "name" | "reducedMotion" | "origin"
>;

function Marker({ layout, sample, name, reducedMotion, origin }: MarkerProps) {
  const { direction, alignRight, maxWidth, scroll } = layout;
  const marker = useGlide(
    layout.x - origin.x,
    layout.y - origin.y,
    reducedMotion || !!direction,
    sample,
  );
  const Arrow = direction && ARROWS[direction];
  return (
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
  );
}

export function PointerDisplay({
  layout,
  sample,
  name,
  colour,
  ink,
  selectionColour,
  reducedMotion,
  origin,
}: PointerDisplayProps) {
  return (
    <div style={{ "--pointer-colour": colour, "--pointer-ink": ink } as CSSProperties}>
      {layout.selection.map(({ left, top, right, bottom }, index) => (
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
      {!layout.markerless && <Marker {...{ layout, sample, name, reducedMotion, origin }} />}
    </div>
  );
}

// A monospace text layout for jsdom, which lays nothing out: every character of a container's
// text gets a box, lines wrap at the container's width, and each block starts a new line. The
// browser calls the pointer code relies on (character rects, range and element boxes, the caret
// at a point) answer from it, so a test can lay one document out at two widths or zooms.
import { vi } from "vitest";

export type TextLayout = {
  left: number;
  top: number;
  width: number;
  /** One character's width. */
  char: number;
  /** One line's height. */
  line: number;
};

const BLOCK = /^(P|DIV|LI|H[1-6]|PRE|BLOCKQUOTE|ARTICLE|SECTION)$/;

type Placed = { node: Text; rects: DOMRect[] };

function blockOf(node: Node): Element | null {
  let element = node.parentElement;
  while (element && !BLOCK.test(element.tagName)) element = element.parentElement;
  return element;
}

function flow(container: Element, layout: TextLayout): Placed[] {
  const { left, top, width, char, line } = layout;
  const walker = container.ownerDocument.createTreeWalker(container, NodeFilter.SHOW_TEXT);
  const placed: Placed[] = [];
  let [x, y] = [left, top];
  let block: Element | null | undefined;
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    const owner = blockOf(node);
    if (block !== undefined && owner !== block && x > left) [x, y] = [left, y + line];
    block = owner;
    const rects = [...node.data].map(() => {
      if (x + char > left + width) [x, y] = [left, y + line];
      const rect = new DOMRect(x, y, char, line);
      x += char;
      return rect;
    });
    placed.push({ node, rects });
  }
  return placed;
}

function union(rects: DOMRect[]): DOMRect {
  if (rects.length === 0) return new DOMRect();
  const left = Math.min(...rects.map((rect) => rect.left));
  const top = Math.min(...rects.map((rect) => rect.top));
  const right = Math.max(...rects.map((rect) => rect.right));
  const bottom = Math.max(...rects.map((rect) => rect.bottom));
  return new DOMRect(left, top, right - left, bottom - top);
}

function rangeRects(range: Range, placed: Placed[], layout: TextLayout): DOMRect[] {
  if (range.collapsed) {
    const spot = placed.find(({ node }) => node === range.startContainer);
    const at = spot?.rects[range.startOffset] ?? spot?.rects[range.startOffset - 1];
    if (!spot || !at) return [];
    const x = spot.rects[range.startOffset] ? at.left : at.right;
    return [new DOMRect(x, at.top, 0, layout.line)];
  }
  return placed.flatMap(({ node, rects }) =>
    rects.filter((_, index) => {
      return range.comparePoint(node, index) >= 0 && range.comparePoint(node, index + 1) <= 0;
    }),
  );
}

/** The caret nearest `x` on the line at `y`; nothing between or beside lines. */
function caretFrom(placed: Placed[], x: number, y: number) {
  let best: { offsetNode: Node; offset: number; far: number } | null = null;
  for (const { node, rects } of placed) {
    for (const [index, rect] of rects.entries()) {
      if (y < rect.top || y >= rect.bottom) continue;
      const far = Math.abs(x - (rect.left + rect.width / 2));
      if (best && best.far <= far) continue;
      const offset = x < rect.left + rect.width / 2 ? index : index + 1;
      best = { offsetNode: node, offset, far };
    }
  }
  return best && { offsetNode: best.offsetNode, offset: best.offset };
}

/**
 * Lay `container`'s text out at `initial` until the test's mocks are restored. `relayout`
 * changes the layout; the DOM is read again on every call, so edits reflow too.
 */
export function layOutText(container: Element, initial: TextLayout) {
  let layout = initial;
  const placed = () => flow(container, layout);
  const original = Element.prototype.getBoundingClientRect;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (!container.contains(this)) return original.call(this);
    const inside = placed().filter(({ node }) => this.contains(node));
    const box = union(inside.flatMap(({ rects }) => rects));
    if (this !== container) return box;
    return new DOMRect(layout.left, layout.top, layout.width, box.bottom - layout.top);
  });
  Object.defineProperty(Range.prototype, "getClientRects", {
    configurable: true,
    value(this: Range) {
      return rangeRects(this, placed(), layout);
    },
  });
  Object.defineProperty(Range.prototype, "getBoundingClientRect", {
    configurable: true,
    value(this: Range) {
      return union(rangeRects(this, placed(), layout));
    },
  });
  Object.defineProperty(container.ownerDocument, "caretPositionFromPoint", {
    configurable: true,
    value: (x: number, y: number) => caretFrom(placed(), x, y),
  });
  const rects = () => placed().flatMap(({ rects }) => rects);
  return {
    relayout: (next: Partial<TextLayout>) => void (layout = { ...layout, ...next }),
    /** The box of the first character of `text` in the container. */
    rectOf(text: string): DOMRect {
      const index = (container.textContent ?? "").indexOf(text);
      if (index < 0) throw new Error(`No text ${text}`);
      return rects()[index];
    },
    /** The box of the character `offset` characters into the container's text. */
    rectAt: (offset: number): DOMRect => rects()[offset],
    /**
     * The boxes a tint over each `[text, start, end]` run shows as: its characters `start` to
     * `end`, joined along each line while they touch, top to bottom.
     */
    boxesOf(runs: [string, number, number][]): { left: number; top: number; width: number }[] {
      const all = rects();
      const content = container.textContent ?? "";
      const chars = runs.flatMap(([text, start, end]) => {
        const index = content.indexOf(text);
        if (index < 0) throw new Error(`No text ${text}`);
        return all.slice(index + start, index + end);
      });
      chars.sort((a, b) => a.top - b.top || a.left - b.left);
      const boxes: { left: number; top: number; width: number }[] = [];
      for (const rect of chars) {
        const last = boxes.at(-1);
        if (last && last.top === rect.top && last.left + last.width === rect.left) {
          last.width += rect.width;
        } else {
          boxes.push({ left: rect.left, top: rect.top, width: rect.width });
        }
      }
      return boxes;
    },
  };
}

/** Undo `layOutText`'s properties; `vi.restoreAllMocks` undoes its spy. */
export function forgetTextLayout(doc: Document = document): void {
  Reflect.deleteProperty(Range.prototype, "getClientRects");
  Reflect.deleteProperty(Range.prototype, "getBoundingClientRect");
  Reflect.deleteProperty(doc, "caretPositionFromPoint");
}

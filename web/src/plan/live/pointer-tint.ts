type Bounds = { top: number; right: number; bottom: number; left: number };

/**
 * At most this many text nodes of one selection are measured per layout. A rendered paragraph
 * is a few text nodes (one per run of formatting), so the bound covers a document of several
 * hundred paragraphs; past it, a whole-document selection shows no tint on its tail. Layout
 * runs on every scroll frame, so the bound keeps such a selection from stalling scrolling.
 */
const MAX_TINT_TEXTS = 2000;

const lastIn = (node: Node): Node => (node.lastChild ? lastIn(node.lastChild) : node);

/**
 * The text nodes `range` covers that `within` accepts, from its start (or its end, `forward`
 * off) toward the other end. The walk starts at the range's own edge, never at the common
 * ancestor's first text, and stops at the other edge or after `limit` text nodes visited,
 * accepted or not, so a range late in a large page costs what it covers.
 */
function* walkTexts(
  range: Range,
  forward: boolean,
  within: (text: Text) => boolean,
  limit: number,
): Generator<Text> {
  const walker = range.commonAncestorContainer.ownerDocument!.createTreeWalker(
    range.commonAncestorContainer,
    NodeFilter.SHOW_TEXT,
  );
  const edge = forward ? range.startContainer : range.endContainer;
  const offset = forward ? range.startOffset : range.endOffset;
  const step = () => (forward ? walker.nextNode() : walker.previousNode());
  let node: Node | null;
  if (edge instanceof Text) {
    node = walker.currentNode = edge;
  } else if (forward) {
    const child = edge.childNodes[offset];
    walker.currentNode = child ?? lastIn(edge);
    node = child instanceof Text ? child : step();
  } else {
    const child = edge.childNodes[offset - 1];
    walker.currentNode = child ? lastIn(child) : edge;
    node = child && walker.currentNode instanceof Text ? walker.currentNode : step();
  }
  for (let visited = 0; node && visited < limit; visited++, node = step()) {
    const text = node as Text;
    if (range.intersectsNode(text)) {
      if (within(text)) yield text;
    } else if (
      forward ? range.comparePoint(text, 0) > 0 : range.comparePoint(text, text.length) < 0
    ) {
      return;
    }
  }
}

/** The text nodes `range` covers, in document order, that `within` accepts. */
export function textsOf(
  range: Range,
  within: (text: Text) => boolean = () => true,
  limit = Infinity,
): Generator<Text> {
  return walkTexts(range, true, within, limit);
}

/** The text nodes `range` covers, from its last to its first, that `within` accepts. */
export function textsBackward(
  range: Range,
  within: (text: Text) => boolean = () => true,
  limit = Infinity,
): Generator<Text> {
  return walkTexts(range, false, within, limit);
}

/** The client rects of the text inside `range` that `within` accepts, never element boxes. */
export function textRects(range: Range, within: (text: Text) => boolean = () => true): DOMRect[] {
  const doc = range.startContainer.ownerDocument ?? (range.startContainer as Document);
  const rects: DOMRect[] = [];
  for (const text of textsOf(range, within, MAX_TINT_TEXTS)) {
    const start = text === range.startContainer ? range.startOffset : 0;
    const end = text === range.endContainer ? range.endOffset : text.length;
    if (start >= end) continue;
    const part = doc.createRange();
    part.setStart(text, start);
    part.setEnd(text, end);
    rects.push(...(part.getClientRects?.() ?? []));
  }
  return rects;
}

const sameLine = (a: Bounds, b: Bounds) =>
  Math.abs(a.top - b.top) < 1 && Math.abs(a.bottom - b.bottom) < 1;

/** One box per run of touching rects on a line, so the tint reads as one band per line. */
export function lineBoxes(rects: readonly Bounds[]): Bounds[] {
  const sorted = rects
    .filter((rect) => rect.right > rect.left && rect.bottom > rect.top)
    .toSorted((a, b) => a.top - b.top || a.left - b.left);
  const lines: Bounds[] = [];
  for (const { left, top, right, bottom } of sorted) {
    const last = lines.at(-1);
    if (last && sameLine(last, { left, top, right, bottom }) && left <= last.right + 1) {
      last.right = Math.max(last.right, right);
    } else {
      lines.push({ left, top, right, bottom });
    }
  }
  return lines;
}

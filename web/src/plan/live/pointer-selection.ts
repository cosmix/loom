import {
  SENTENCE,
  sampleAt,
  sentenceKeyOf,
  targetFor,
  type ReadingAnchor,
  type Target,
  type TextPoint,
} from "./pointer-anchors";
import {
  emptySelection,
  type AnchorKind,
  type PointerSample,
  type SelectionSample,
  type TextAnchor,
} from "./pointer-frames";
import { textsBackward, textsOf } from "./pointer-tint";

/** At most this many text nodes are tried for an anchorable end of a selection. */
const MAX_CLAMP_TEXTS = 20_000;
/** What holds a resolved end's text, when the other end has no place in this view. */
const OWNER = `${SENTENCE}, [data-pointer-side]`;

/**
 * The anchored position nearest one end of `range` inside it: the end itself when its text has
 * an anchor, else the first such text after the start or the last before the end. A selection
 * can begin over an image, a gap or text no anchor names, such as a heading in concept mode.
 */
function boundary(root: HTMLElement, view: ReadingAnchor, range: Range, forward: boolean) {
  const node = forward ? range.startContainer : range.endContainer;
  const offset = forward ? range.startOffset : range.endOffset;
  const direct = node instanceof Text && sampleAt(root, view, { node, offset });
  if (direct) return direct;
  const texts = forward
    ? textsOf(range, undefined, MAX_CLAMP_TEXTS)
    : textsBackward(range, undefined, MAX_CLAMP_TEXTS);
  for (const text of texts) {
    const at = text === node ? offset : forward ? 0 : text.length;
    const sample = sampleAt(root, view, { node: text, offset: at });
    if (sample) return sample;
  }
  return null;
}

const anchorOf = ({ key, offset }: PointerSample): TextAnchor => ({ key, offset });

/**
 * The reader's selection in `root` from its start to its end in document order, whichever way it
 * was dragged. Its ends can lie under different anchors, such as two sentences in concept mode.
 */
export function selectionAt(root: HTMLElement, view: ReadingAnchor): SelectionSample | null {
  const selection = root.ownerDocument.getSelection();
  if (!selection || selection.rangeCount === 0 || selection.isCollapsed) return null;
  const range = selection.getRangeAt(0);
  const start = boundary(root, view, range, true);
  const end = start && boundary(root, view, range, false);
  if (!start || !end || start.kind !== end.kind) return null;
  const sample = { kind: start.kind, start: anchorOf(start), end: anchorOf(end) };
  return emptySelection(sample) ? null : sample;
}

type End = { point?: TextPoint; folded?: Element; parts?: Element[] };

function endOf(root: HTMLElement, view: ReadingAnchor, kind: AnchorKind, at: TextAnchor): End {
  const target = targetFor(root, view, { kind, ...at });
  if (!target) return {};
  return "folded" in target ? { folded: target.folded } : target;
}

const indexIn = (node: Node) => Array.prototype.indexOf.call(node.parentNode!.childNodes, node);
const before = (node: Node): TextPoint => ({ node: node.parentNode!, offset: indexIn(node) });
const after = (node: Node): TextPoint => ({ node: node.parentNode!, offset: indexIn(node) + 1 });

/** Whether `b` lies after `a` in document order. */
function follows(a: TextPoint, b: TextPoint): boolean {
  const range = a.node.ownerDocument!.createRange();
  range.setStart(a.node, a.offset);
  return range.comparePoint(b.node, b.offset) > 0;
}

/** The start or the end of the sentence or diff side around `point`. */
function ownerEdge(root: HTMLElement, point: TextPoint, atEnd: boolean): TextPoint {
  const element = point.node instanceof Element ? point.node : point.node.parentElement;
  const found = element?.closest(OWNER);
  const owner = found && root.contains(found) ? found : root;
  return { node: owner, offset: atEnd ? owner.childNodes.length : 0 };
}

const keyPrefix = (key: string) => key.slice(0, key.lastIndexOf("#"));

/**
 * Concept text a selection between `selection`'s ends covers: sentences of the documents its
 * ends belong to. A summary run this viewer opened between them shows another document's
 * sentences, which the sharer did not select, and marks and chips are not sentence text.
 */
function conceptText(root: HTMLElement, view: ReadingAnchor, selection: SelectionSample) {
  const allowed = new Set([keyPrefix(selection.start.key), keyPrefix(selection.end.key)]);
  const keys = new Map<Element, string | null>();
  return (text: Text) => {
    const sentence = text.parentElement?.closest<HTMLElement>(SENTENCE);
    if (!sentence || !root.contains(sentence)) return false;
    if (!keys.has(sentence)) keys.set(sentence, sentenceKeyOf(view, sentence));
    const key = keys.get(sentence);
    return !!key && allowed.has(keyPrefix(key));
  };
}

/**
 * The selection lies wholly inside folded text: tint the folded parts that hold it, as a pointer
 * in folded text shows on the part that holds it.
 */
function foldedTint(view: ReadingAnchor, first: Element, last: Element): Target {
  if (first.compareDocumentPosition(last) & Node.DOCUMENT_POSITION_PRECEDING) {
    [first, last] = [last, first];
  }
  const within =
    view.mode === "concept" ? (text: Text) => !!text.parentElement?.closest(SENTENCE) : undefined;
  return {
    point: { node: first, offset: 0 },
    end: { node: last, offset: last.childNodes.length },
    within,
  };
}

/** The text between two ends under different anchors, clamped to what this view shows. */
function spanTarget(root: HTMLElement, view: ReadingAnchor, selection: SelectionSample) {
  const { kind } = selection;
  const from = endOf(root, view, kind, selection.start);
  const to = endOf(root, view, kind, selection.end);
  const within = view.mode === "concept" ? conceptText(root, view, selection) : undefined;
  const parts = from.parts || to.parts ? [...(from.parts ?? []), ...(to.parts ?? [])] : undefined;
  // A folded end clamps to the text after or before the part that folds it.
  const a = from.point ?? (from.folded && after(from.folded));
  const b = to.point ?? (to.folded && before(to.folded));
  const folded = from.folded ?? to.folded;
  if (a && b && follows(a, b)) return { point: a, end: b, parts, within };
  if (a && b && !folded) return { point: b, end: a, parts, within };
  if (folded) {
    if (!from.point && !to.point) return foldedTint(view, folded, to.folded ?? folded);
    if (a && b) return foldedTint(view, from.folded ?? to.folded!, to.folded ?? from.folded!);
  }
  // One end has no place here: the other end's sentence or side stands in for the range.
  if (from.point)
    return { point: from.point, end: ownerEdge(root, from.point, true), parts, within };
  if (to.point) return { point: ownerEdge(root, to.point, false), end: to.point, parts, within };
  return null;
}

/** Where `selection` shows in `root`: the text between its ends that this view shows. */
export function selectionTarget(
  root: HTMLElement,
  view: ReadingAnchor,
  selection: SelectionSample,
): Target | null {
  const { kind, start, end } = selection;
  if (emptySelection(selection)) return null;
  if (start.key !== end.key) return spanTarget(root, view, selection);
  const range = { kind, key: start.key, offset: start.offset, selectionEnd: end.offset };
  const target = targetFor(root, view, range);
  if (!target || "point" in target) return target;
  return foldedTint(view, target.folded, target.folded);
}

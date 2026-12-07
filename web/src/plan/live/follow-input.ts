import { OWN_CHOICE } from "@/plan/chat/room-nav";

const SCROLL_KEYS = new Set(["ArrowUp", "ArrowDown", "PageUp", "PageDown", "Home", "End", " "]);
const FORM_FIELD = "input, textarea, select, [contenteditable]:not([contenteditable=false])";
const TEXT = `main :is(.md, .concept-column, .cm-content, pre, .diff-rendered), .chat-transcript, .${OWN_CHOICE}, [data-chat-sheet-trigger], [data-chat-collapse]`;
/**
 * Where a scroll key moves the focus or a caret rather than the page: a chat row, a form field
 * (not the document editor, whose text is the page being read), a menu, a list box or a dialog.
 */
const KEY_OWNERS = `.${OWN_CHOICE}, input, textarea, select, [contenteditable]:not([contenteditable=false], .cm-content), [role=menu], [role=listbox], [role=dialog]`;

function scrollbar(event: PointerEvent): boolean {
  if (!(event.target instanceof HTMLElement) || event.button !== 0) return false;
  const element = event.target;
  const { left, right, bottom } = element.getBoundingClientRect();
  const style = getComputedStyle(element);
  const x = event.clientX;
  const y = event.clientY;
  const vertical =
    element.offsetWidth -
    element.clientWidth -
    (parseFloat(style.borderLeftWidth) || 0) -
    (parseFloat(style.borderRightWidth) || 0);
  const horizontal =
    element.offsetHeight -
    element.clientHeight -
    (parseFloat(style.borderTopWidth) || 0) -
    (parseFloat(style.borderBottomWidth) || 0);
  return (
    (vertical > 0 &&
      element.scrollHeight > element.clientHeight &&
      (style.direction === "rtl" ? x < left + element.clientLeft : x >= right - vertical)) ||
    (horizontal > 0 && element.scrollWidth > element.clientWidth && y >= bottom - horizontal)
  );
}

export function watchFollowInput(stop: () => boolean): () => void {
  const abort = new AbortController();
  const { signal } = abort;
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape") {
        if (stop()) {
          event.preventDefault();
          event.stopImmediatePropagation();
        }
        return;
      }
      const target = event.target instanceof Element ? event.target : null;
      const activation = event.key === " " && target?.closest("button, a[href], [role=button]");
      if (activation) return;
      const typing =
        event.isComposing ||
        (event.key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey);
      if (
        typing ||
        (SCROLL_KEYS.has(event.key) && !target?.closest(KEY_OWNERS)) ||
        (target?.closest(FORM_FIELD) && (event.key === "Backspace" || event.key === "Delete"))
      )
        stop();
    },
    { capture: true, signal },
  );
  window.addEventListener("beforeinput", stop, { capture: true, signal });
  window.addEventListener("wheel", stop, { capture: true, passive: true, signal });
  window.addEventListener("touchmove", stop, { capture: true, passive: true, signal });
  window.addEventListener(
    "pointerdown",
    (event) => {
      if (scrollbar(event)) stop();
    },
    { capture: true, signal },
  );
  window.addEventListener(
    "click",
    (event) => {
      if (event.target instanceof Element && event.target.closest(TEXT)) stop();
    },
    { capture: true, signal },
  );
  return () => abort.abort();
}

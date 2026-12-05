import { useRef, useState, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { useMediaQuery } from "@/lib/use-media-query";
import { CommentSheet } from "@/plan/comments/comment-sheet";
import { Popover, PopoverContent, PopoverTrigger } from "@/plan/header/popover";

function restoreFocus(button: HTMLButtonElement | null) {
  if (!button?.hidden) {
    button?.focus();
    return;
  }
  const owner = button.closest<HTMLElement>(
    "[data-focus], .concept-sentence-wrap, .concept-column",
  );
  const sentence = owner?.querySelector<HTMLElement>("[data-focus]");
  (sentence ?? owner)?.focus();
}

export function SummaryCommentPopup({
  label,
  trigger,
  onOpen,
  children,
}: {
  label: string;
  trigger: ReactNode;
  onOpen?: (button: HTMLButtonElement) => void;
  children: (close: () => void) => ReactNode;
}) {
  const wide = useMediaQuery("(min-width: 900px)");
  const [surface, setSurface] = useState<"popover" | "sheet" | null>(null);
  const open = surface !== null;
  const usePopover = surface === null ? wide : surface === "popover";
  const button = useRef<HTMLButtonElement>(null);
  const close = () => setSurface(null);
  const visibleTrigger = trigger ?? (open ? label : null);
  const changeOpen = (next: boolean) => {
    if (next && button.current) onOpen?.(button.current);
    setSurface(next ? (wide ? "popover" : "sheet") : null);
  };
  const control = (
    <Button
      ref={button}
      type="button"
      size="sm"
      variant="ghost"
      className={
        visibleTrigger === null
          ? "hidden"
          : "ml-1 inline-flex h-6 gap-1 px-1.5 align-middle font-sans text-xs text-muted-foreground"
      }
      aria-label={label}
      aria-haspopup="dialog"
      aria-expanded={open}
      hidden={visibleTrigger === null}
      onMouseDown={(event) => {
        if (onOpen && window.getSelection()?.isCollapsed === false) event.preventDefault();
      }}
      onClick={usePopover ? undefined : () => changeOpen(true)}
    >
      {visibleTrigger}
    </Button>
  );
  return usePopover ? (
    <Popover modal open={open} onOpenChange={changeOpen}>
      <PopoverTrigger asChild>{control}</PopoverTrigger>
      <PopoverContent
        side="right"
        align="start"
        aria-label={label}
        className="max-h-[75dvh] w-96 overflow-y-auto"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreFocus(button.current);
        }}
      >
        <Button type="button" size="sm" variant="ghost" className="self-end" onClick={close}>
          Close
        </Button>
        {open && children(close)}
      </PopoverContent>
    </Popover>
  ) : (
    <>
      {control}
      <CommentSheet open={open} onClose={close} restoreFocus={() => restoreFocus(button.current)}>
        {open && children(close)}
      </CommentSheet>
    </>
  );
}

import { X } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";

import "./comments.css";

/*
 * Comments read as a long column beside the document they discuss, so the sheet stands at the
 * window's right edge at full height from 640px, leaving the document's start in view, and rises
 * from the bottom as a sheet below that. Only the body scrolls: the title, the close button and
 * the filters stay put.
 */
const SHEET =
  "comments-sheet top-auto right-0 bottom-0 left-0 flex max-h-[90dvh] w-full max-w-none " +
  "translate-x-0 translate-y-0 flex-col gap-0 rounded-b-none p-0 sm:top-2 sm:right-2 " +
  "sm:bottom-2 sm:left-auto sm:max-h-none sm:w-[min(32rem,calc(100vw-1rem))] sm:max-w-none " +
  "sm:rounded-xl data-open:zoom-in-100 data-open:slide-in-from-bottom-4 " +
  "sm:data-open:slide-in-from-bottom-0 sm:data-open:slide-in-from-right-4 " +
  "data-closed:zoom-out-100 " +
  // Plain motion-reduce:animate-none sorts before data-open:animate-in and would lose to it.
  "motion-reduce:data-open:animate-none motion-reduce:data-closed:animate-none";

/** The sheet's content: a head with the title and Close, then the scrolling body. */
export function CommentSheetContent({
  title = "Comments",
  description,
  restoreFocus,
  children,
}: {
  title?: string;
  description?: ReactNode;
  restoreFocus?: () => void;
  children: ReactNode;
}) {
  return (
    <DialogContent
      data-loom-plan
      showCloseButton={false}
      // Radix describes the dialog by its description; without one, say there is none.
      {...(description ? {} : { "aria-describedby": undefined })}
      className={SHEET}
      // Radix hears Escape first (capture phase): inside a composer it is the composer's to take.
      onEscapeKeyDown={(event) => {
        if (event.target instanceof Element && event.target.closest("[data-comment-composer]")) {
          event.preventDefault();
        }
      }}
      onCloseAutoFocus={
        restoreFocus &&
        ((event) => {
          event.preventDefault();
          restoreFocus();
        })
      }
    >
      <header className="comments-sheet__head">
        <div className="comments-sheet__titles">
          <DialogTitle className="comments-sheet__title">{title}</DialogTitle>
          {description && (
            <DialogDescription className="comments-sheet__description">
              {description}
            </DialogDescription>
          )}
        </div>
        <DialogClose asChild>
          <Button type="button" variant="ghost" size="icon-sm" aria-label="Close">
            <X aria-hidden="true" />
          </Button>
        </DialogClose>
      </header>
      <div className="comments-sheet__body">{children}</div>
    </DialogContent>
  );
}

export function CommentSheet({
  open,
  onClose,
  restoreFocus,
  children,
}: {
  open: boolean;
  onClose: () => void;
  restoreFocus: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <CommentSheetContent restoreFocus={restoreFocus}>{children}</CommentSheetContent>
    </Dialog>
  );
}

import type { ReactNode } from "react";

import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";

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
      <DialogContent
        aria-describedby={undefined}
        className="top-auto right-0 bottom-0 left-0 max-h-[85dvh] w-full max-w-none
          translate-x-0 translate-y-0 overflow-y-auto rounded-b-none sm:max-w-none"
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          restoreFocus();
        }}
      >
        <DialogTitle>Comments</DialogTitle>
        {children}
      </DialogContent>
    </Dialog>
  );
}

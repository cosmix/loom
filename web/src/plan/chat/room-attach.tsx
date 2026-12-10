import { useAtomValue } from "jotai";
import { FileText, Paperclip, Upload } from "lucide-react";
import { DropdownMenu, Popover as PopoverPrimitive } from "radix-ui";
import {
  useId,
  useRef,
  useState,
  type ComponentProps,
  type ReactNode,
  type RefObject,
} from "react";

import { Button } from "@/components/ui/button";
import { UPLOAD_ACCEPT } from "@/plan/attachments/upload";
import { Popover, PopoverContent } from "@/plan/header/popover";
import { canAuthorAtom, hostedStoppingReasonAtom } from "@/plan/state/atoms";
import { useTakeFiles } from "./composer-hooks";
import { ATTACHMENT_LIMIT_NOTE, MAX_ATTACHMENTS } from "./drafts";
import { RoomDocumentPicker } from "./room-attach-document";
import { roomAudienceAtom } from "./room-audience";
import { roomDraftAtom, type RoomTarget } from "./room-drafts";

const UPLOAD_LIMITS = "PNG, JPEG, GIF, WebP, PDF, text or Markdown, up to 10 MiB each";
const UPLOAD_ROLE_NOTE = "Editors and owners can upload files";

/** One choice of the menu: its glyph, its name and, under it, what it takes or why it is off. */
function AttachChoice({
  icon,
  label,
  note,
  disabled,
  onSelect,
}: {
  icon: ReactNode;
  label: string;
  note: string;
  disabled: boolean;
  onSelect: () => void;
}) {
  const id = useId();
  return (
    <DropdownMenu.Item
      className="chat-room-attach-choice"
      aria-labelledby={`${id}-label`}
      aria-describedby={`${id}-note`}
      disabled={disabled}
      onSelect={onSelect}
    >
      {icon}
      <span id={`${id}-label`}>{label}</span>
      <span id={`${id}-note`} className="chat-room-attach-note">
        {note}
      </span>
    </DropdownMenu.Item>
  );
}

/** The menu's two choices. At the attachment cap both are off and say so. */
function AttachMenu({
  target,
  onUpload,
  onDocuments,
  onCloseAutoFocus,
}: {
  target: RoomTarget;
  onUpload: () => void;
  onDocuments: () => void;
  onCloseAutoFocus: (event: Event) => void;
}) {
  const mayUpload = useAtomValue(canAuthorAtom);
  // Not only a role: the hosted server stopping turns uploads off too. That reason, not
  // authorBlockReasonAtom's generic role sentence, which would hide this note's role names.
  const uploadOff = useAtomValue(hostedStoppingReasonAtom) ?? UPLOAD_ROLE_NOTE;
  const full = useAtomValue(roomDraftAtom(target)).attachments.length >= MAX_ATTACHMENTS;
  return (
    <DropdownMenu.Portal>
      <DropdownMenu.Content
        className="chat-room-attach-menu"
        data-loom-plan
        side="top"
        align="start"
        sideOffset={6}
        collisionPadding={8}
        onCloseAutoFocus={onCloseAutoFocus}
      >
        <AttachChoice
          icon={<Upload aria-hidden="true" />}
          label="Upload from your computer"
          note={full ? ATTACHMENT_LIMIT_NOTE : mayUpload ? UPLOAD_LIMITS : uploadOff}
          disabled={full || !mayUpload}
          onSelect={onUpload}
        />
        <AttachChoice
          icon={<FileText aria-hidden="true" />}
          label="Attach a project document"
          note={full ? ATTACHMENT_LIMIT_NOTE : "Search this project's documents"}
          disabled={full}
          onSelect={onDocuments}
        />
      </DropdownMenu.Content>
    </DropdownMenu.Portal>
  );
}

/**
 * The quiet pill that opens the menu. The menu's trigger hands it its own props (the pointer and
 * key handlers, `aria-expanded`), so they pass through to the button. Its word gives way to the
 * glyph alone when the tools row is short of width (room.css); the title then names it on hover.
 * The trigger's `disabled` gates opening, so the button is never natively disabled: it stays
 * focusable and says it is off with `aria-disabled` (DESIGN.md, Buttons).
 */
function AttachButton({ disabled, ...props }: ComponentProps<typeof Button>) {
  return (
    <Button
      type="button"
      variant="ghost"
      data-look="quiet"
      data-shape="pill"
      className="plan-button chat-room-attach aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
      title="Attach a file or document"
      aria-disabled={disabled || undefined}
      {...props}
    >
      <Paperclip aria-hidden="true" />
      <span className="chat-room-attach-word">Attach</span>
    </Button>
  );
}

/** The hidden file input the upload choice opens: the solo composer's types, several at once. */
function FilePicker({
  ref,
  target,
}: {
  ref: RefObject<HTMLInputElement | null>;
  target: RoomTarget;
}) {
  const take = useTakeFiles(target);
  return (
    <input
      ref={ref}
      type="file"
      multiple
      hidden
      accept={UPLOAD_ACCEPT}
      onChange={(event) => {
        const chosen = Array.from(event.currentTarget.files ?? []);
        event.currentTarget.value = "";
        take(chosen);
      }}
    />
  );
}

/**
 * The room composer's Attach button and its menu: a file from this computer (the solo upload
 * path, so the same types, size limit and chips) or a document of this project, picked from a
 * searchable list. Either adds a chip to `target`'s draft. The file input and the document list
 * stand outside the menu, so an upload or a pick outlives it. A solo browser that does not hold
 * authoring writes nothing, so its button is off, and `reasonId` (the composer's foot line, which
 * holds the reason) describes it.
 */
export function RoomAttach({ target, reasonId }: { target: RoomTarget; reasonId: string }) {
  const writes = useAtomValue(canAuthorAtom);
  const off = useAtomValue(roomAudienceAtom) === "claude" && !writes;
  const [picking, setPicking] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  // Set by the document choice: the closing menu must not take focus back from the list it opens.
  const toPicker = useRef(false);
  return (
    <Popover open={picking} onOpenChange={setPicking}>
      <DropdownMenu.Root>
        <PopoverPrimitive.Anchor asChild>
          <DropdownMenu.Trigger asChild disabled={off}>
            <AttachButton ref={trigger} aria-describedby={off ? reasonId : undefined} />
          </DropdownMenu.Trigger>
        </PopoverPrimitive.Anchor>
        <AttachMenu
          target={target}
          onUpload={() => input.current?.click()}
          onDocuments={() => {
            toPicker.current = true;
            setPicking(true);
          }}
          onCloseAutoFocus={(event) => {
            if (toPicker.current) event.preventDefault();
            toPicker.current = false;
          }}
        />
      </DropdownMenu.Root>
      <PopoverContent
        aria-label="Attach a project document"
        data-loom-plan
        side="top"
        align="start"
        collisionPadding={8}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          trigger.current?.focus();
        }}
      >
        <RoomDocumentPicker target={target} onDone={() => setPicking(false)} />
      </PopoverContent>
      <FilePicker ref={input} target={target} />
    </Popover>
  );
}

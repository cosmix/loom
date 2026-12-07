import { useAtom, useAtomValue, useSetAtom, useStore } from "jotai/react";
import { useId, useState, type FormEvent } from "react";

import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { apiPost } from "@/plan/api/client";
import { youSchema } from "@/plan/api/schema";
import { MAX_NAME_CHARS } from "@/plan/header/name-prompt";
import { nicknameDialogOpenAtom, nicknameReturnFocusAtom } from "@/plan/header/person-menu";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";
import { DisabledReason } from "@/plan/ui/disabled-reason";

import { useStoredNickname } from "./nickname-check";
import { NicknamePreview } from "./nickname-preview";

import "./nickname-dialog.css";

export function NicknameDialog() {
  const server = useAtomValue(serverInfoAtom);
  const you = useAtomValue(youAtom) ?? server?.you;
  const requested = useAtomValue(nicknameDialogOpenAtom);
  const hosted = server?.hosted;
  if (!hosted?.open || (!hosted.needs_nickname && !requested)) return null;

  const required = hosted.needs_nickname;
  const initialName = required ? "" : (you?.person?.display_name ?? "");
  return <NicknameForm required={required} initialName={initialName} />;
}

const NICKNAME_RULE = `1 to ${MAX_NAME_CHARS} characters.`;

/** The server counts characters, not UTF-16 units, so the count here does too. */
function characters(text: string): number {
  return Array.from(text).length;
}

function useNicknameForm(initialName: string) {
  const store = useStore();
  const [draft, setDraft] = useState(initialName);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const nickname = draft.trim();
  const length = characters(nickname);
  const canSave = !saving && length > 0 && length <= MAX_NAME_CHARS;

  async function save() {
    if (!canSave) return;
    setSaving(true);
    setError(null);
    const result = await apiPost("/api/nickname", { nickname }, youSchema, { contentType: "json" });
    setSaving(false);
    if (!result.ok) {
      setError(result.message);
      return;
    }
    store.set(youAtom, result.value);
    store.set(nicknameDialogOpenAtom, false);
    store.set(serverInfoAtom, (server) => {
      if (!server?.hosted?.open) return server;
      return { ...server, you: result.value, hosted: { ...server.hosted, needs_nickname: false } };
    });
  }
  return { canSave, draft, error, length, nickname, save, saving, setDraft };
}

type Form = ReturnType<typeof useNicknameForm>;

/**
 * The field, the length rule it is described by, a live count of characters, and the numbered
 * name you will appear as when someone else holds the one typed.
 */
function NicknameField({ form, ruleId, stored }: { form: Form; ruleId: string; stored: string }) {
  const nicknameId = useId();
  const takenId = useId();
  const taken = stored !== form.nickname;
  return (
    <>
      <label htmlFor={nicknameId} className="nickname-label">
        Nickname
      </label>
      <input
        id={nicknameId}
        value={form.draft}
        onChange={(event) => form.setDraft(event.target.value)}
        readOnly={form.saving}
        autoComplete="nickname"
        spellCheck={false}
        aria-describedby={taken ? `${ruleId} ${takenId}` : ruleId}
        className="nickname-field"
      />
      <p id={ruleId} className="nickname-rule">
        <span>{NICKNAME_RULE}</span>
        <span
          className="nickname-count"
          data-over={form.length > MAX_NAME_CHARS || undefined}
          aria-hidden="true"
        >
          {form.length}/{MAX_NAME_CHARS}
        </span>
      </p>
      {taken && (
        <p id={takenId} className="nickname-taken">
          {form.nickname} is taken here. You will appear as {stored}.
        </p>
      )}
    </>
  );
}

function NicknameForm({ required, initialName }: { required: boolean; initialName: string }) {
  const setRequested = useSetAtom(nicknameDialogOpenAtom);
  const [returnFocus, setReturnFocus] = useAtom(nicknameReturnFocusAtom);
  const ruleId = useId();
  const form = useNicknameForm(initialName);
  const stored = useStoredNickname(form.nickname, initialName);
  const dismissible = !required && !form.saving;
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && dismissible) setRequested(false);
      }}
    >
      <DialogContent
        data-loom-plan
        showCloseButton={dismissible}
        className="nickname-dialog"
        // No trigger opened this dialog: the menu that did names where focus goes back to.
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          returnFocus?.current?.focus();
          setReturnFocus(null);
        }}
      >
        <DialogTitle>{required ? "Choose a nickname" : "Change nickname"}</DialogTitle>
        <DialogDescription>
          Everyone with the link to this planner sees you by this name.
        </DialogDescription>
        <NicknamePreview nickname={stored} />
        <form
          onSubmit={(event: FormEvent<HTMLFormElement>) => {
            event.preventDefault();
            void form.save();
          }}
          className="nickname-form"
        >
          <NicknameField form={form} ruleId={ruleId} stored={stored} />
          {form.error !== null && <ActionError message={form.error} />}
          <div className="nickname-actions">
            {/* The rule above describes the button while it waits; it is drawn once, by the field. */}
            <DisabledReason
              reason={form.canSave || form.saving ? null : NICKNAME_RULE}
              reasonId={ruleId}
              busy={form.saving}
              look="primary"
              onClick={() => void form.save()}
            >
              {form.saving ? "Saving…" : "Save"}
            </DisabledReason>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}

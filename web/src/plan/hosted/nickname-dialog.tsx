import { useAtomValue, useSetAtom, useStore } from "jotai/react";
import { useId, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { apiPost } from "@/plan/api/client";
import { youSchema } from "@/plan/api/schema";
import { MAX_NAME_CHARS } from "@/plan/header/name-prompt";
import { nicknameDialogOpenAtom } from "@/plan/header/person-menu";
import { serverInfoAtom, youAtom } from "@/plan/state/atoms";
import { ActionError } from "@/plan/ui/action-error";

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

function useNicknameForm(initialName: string) {
  const store = useStore();
  const [draft, setDraft] = useState(initialName);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const nickname = draft.trim();
  const canSave = !saving && nickname.length > 0 && nickname.length <= MAX_NAME_CHARS;

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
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
  return { canSave, draft, error, save, saving, setDraft };
}

function NicknameForm({ required, initialName }: { required: boolean; initialName: string }) {
  const setRequested = useSetAtom(nicknameDialogOpenAtom);
  const nicknameId = useId();
  const { canSave, draft, error, save, saving, setDraft } = useNicknameForm(initialName);
  const dismissible = !required && !saving;
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && dismissible) setRequested(false);
      }}
    >
      <DialogContent data-loom-plan showCloseButton={dismissible}>
        <DialogTitle>{required ? "Choose a nickname" : "Change nickname"}</DialogTitle>
        <DialogDescription>Other people on this planner will see this name.</DialogDescription>
        <form onSubmit={save} className="grid gap-3">
          <label htmlFor={nicknameId} className="text-sm font-medium">
            Nickname
          </label>
          <input
            id={nicknameId}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            maxLength={MAX_NAME_CHARS}
            readOnly={saving}
            className="h-9 min-w-0 rounded-md border border-border bg-background px-2"
          />
          {error !== null && <ActionError message={error} />}
          <Button
            type="submit"
            disabled={!canSave}
            data-look="primary"
            className="plan-button justify-self-end"
          >
            {saving ? "Saving…" : "Save"}
          </Button>
        </form>
      </DialogContent>
    </Dialog>
  );
}

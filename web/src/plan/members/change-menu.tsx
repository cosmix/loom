import { ChevronDownIcon } from "lucide-react";
import { DropdownMenu } from "radix-ui";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Untrusted, visibleControls } from "@/plan/chat/visible-controls";
import { ActionError } from "@/plan/ui/action-error";

type ChangeMenuProps<Choice extends string> = {
  label: string;
  name: string;
  choices: readonly Choice[];
  labels: Record<Choice, string>;
  save: (choice: Choice) => Promise<string | null>;
};

export function ChangeMenu<Choice extends string>(props: ChangeMenuProps<Choice>) {
  const { label, name, choices, labels, save } = props;
  const [open, setOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function change(choice: Choice) {
    if (saving) return;
    // Close explicitly because Radix sees the menu as closed while saving.
    setOpen(false);
    setSaving(true);
    setError(null);
    setError(await save(choice));
    setSaving(false);
  }

  return (
    <>
      {choices.length > 0 && (
        <DropdownMenu.Root open={open && !saving} onOpenChange={(next) => setOpen(next && !saving)}>
          <DropdownMenu.Trigger asChild>
            <Button
              type="button"
              variant="ghost"
              data-look="quiet"
              className="plan-button roles-row__menu"
              aria-label={`${label} for ${visibleControls(name)}`}
              aria-disabled={saving}
            >
              {saving ? "Saving…" : label}
              <ChevronDownIcon aria-hidden="true" />
            </Button>
          </DropdownMenu.Trigger>
          <DropdownMenu.Portal>
            <DropdownMenu.Content className="roles-menu" data-loom-plan align="end" sideOffset={4}>
              {choices.map((choice) => (
                <DropdownMenu.Item key={choice} onSelect={() => void change(choice)}>
                  {labels[choice]}
                </DropdownMenu.Item>
              ))}
            </DropdownMenu.Content>
          </DropdownMenu.Portal>
        </DropdownMenu.Root>
      )}
      {error && <ActionError message={error} />}
    </>
  );
}

export function ChangeLog<Entry extends { at: string }>({
  title,
  entries,
  describe,
}: {
  title: string;
  entries: readonly Entry[];
  describe: (entry: Entry) => string;
}) {
  if (entries.length === 0) return null;
  const newestFirst = [...entries].sort(
    (left, right) => Date.parse(right.at) - Date.parse(left.at),
  );
  return (
    <section className="roles-log">
      <h3>{title}</h3>
      <ol>
        {newestFirst.map((entry, index) => (
          <li key={index}>
            <Untrusted text={describe(entry)} />
            <time className="roles-note" dateTime={entry.at}>
              {new Date(entry.at).toLocaleString([], { dateStyle: "medium", timeStyle: "short" })}
            </time>
          </li>
        ))}
      </ol>
    </section>
  );
}

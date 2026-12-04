import { useEffect, useId, useState, type FormEvent } from "react";

import { Button } from "@/components/ui/button";
import { apiGet } from "@/plan/api/client";
import { peopleViewSchema, type PersonView } from "@/plan/api/schema";
import { visibleControls } from "@/plan/chat/visible-controls";
import type { FeatureRole } from "@/plan/members/role-atoms";
import { GROUP_ROLES, PERSON_ROLES, ROLE_LABEL, type SaveRole } from "@/plan/members/role-row";
import { ActionError } from "@/plan/ui/action-error";

function usePeople(query: string) {
  const [results, setResults] = useState<{ query: string; people: PersonView[] }>();
  useEffect(() => {
    if (!query) return;
    const controller = new AbortController();
    const timer = window.setTimeout(async () => {
      const result = await apiGet(
        `/api/people?${new URLSearchParams({ q: query })}`,
        peopleViewSchema,
        controller.signal,
      );
      if (!controller.signal.aborted) {
        setResults({ query, people: result.ok ? result.value.people : [] });
      }
    }, 150);
    return () => {
      window.clearTimeout(timer);
      controller.abort();
    };
  }, [query]);
  return results?.query === query ? results.people : [];
}

function PersonSuggestions({ id, query }: { id: string; query: string }) {
  const people = usePeople(query);
  return (
    <datalist id={id}>
      {people.map(({ id: personId, display_name, email }) => (
        <option
          key={personId}
          value={personId}
          label={visibleControls(email ? `${display_name} (${email})` : display_name)}
        />
      ))}
    </datalist>
  );
}

function useGrantForm(group: boolean, save: SaveRole) {
  const [text, setText] = useState("");
  const [role, setRole] = useState<FeatureRole>("commenter");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const subject = text.trim();
  const choices = group ? GROUP_ROLES : PERSON_ROLES;

  function changeRole(value: string) {
    const next = choices.find((choice) => choice === value);
    if (next) setRole(next);
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!subject || saving) return;
    setSaving(true);
    setError(null);
    const error = await save(group ? { group: subject } : { who: subject }, role);
    setError(error);
    if (error === null) setText("");
    setSaving(false);
  }

  return { text, setText, role, changeRole, saving, error, subject, choices, submit };
}

type GrantFieldProps = {
  group?: boolean;
  emailIdentifies?: boolean;
  save: SaveRole;
};

export function GrantField({ group = false, emailIdentifies = true, save }: GrantFieldProps) {
  const id = useId();
  const form = useGrantForm(group, save);
  const label = group ? "Group name" : emailIdentifies ? "Email or identifier" : "Entra object ID";

  return (
    <form className="roles-grant" onSubmit={form.submit}>
      <label className="roles-grant__subject">
        {label}
        <input
          className="roles-input"
          placeholder={label}
          role={group ? undefined : "combobox"}
          list={group ? undefined : id}
          autoComplete="off"
          value={form.text}
          readOnly={form.saving}
          onChange={(event) => form.setText(event.currentTarget.value)}
        />
        {!group && <PersonSuggestions id={id} query={form.subject} />}
      </label>
      <label>
        {group ? "Group role" : "Role"}
        <select
          className="roles-input"
          value={form.role}
          disabled={form.saving}
          onChange={(event) => form.changeRole(event.currentTarget.value)}
        >
          {form.choices.map((role) => (
            <option key={role} value={role}>
              {ROLE_LABEL[role]}
            </option>
          ))}
        </select>
      </label>
      <Button
        type="submit"
        className="plan-button"
        data-look={group ? "secondary" : "primary"}
        disabled={form.saving || !form.subject}
      >
        {form.saving ? "Granting…" : group ? "Grant group" : "Grant"}
      </Button>
      {form.error && <ActionError message={form.error} />}
    </form>
  );
}

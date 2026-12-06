import { useAtom } from "jotai/react";
import { useId } from "react";

import { shareMyPointerAtom, showOthersPointersAtom } from "@/plan/live/presence-atoms";
import { ToggleRow } from "@/plan/settings/settings-sections";

// The switch rows are Settings' own; their sheet loads with the settings dialog, and this menu
// must not depend on that dialog having been imported first.
import "@/plan/settings/settings.css";

/**
 * The two pointer switches of the account menu. Sharing goes to the server (the presence sender
 * watches the atom); showing others' pointers stays in this browser. Each switch shows its state
 * at rest, so nobody has to open a settings icon to learn whether they are being watched.
 */
export function PointerSwitches() {
  const [share, setShare] = useAtom(shareMyPointerAtom);
  const [show, setShow] = useAtom(showOthersPointersAtom);
  const heading = useId();
  return (
    <section className="people-account-pointers ps-rows" aria-labelledby={heading}>
      <h3 id={heading} className="people-account-heading">
        Pointers
      </h3>
      <ToggleRow
        title="Share my pointer"
        subtitle="People here see where you point in a document."
        checked={share}
        onChange={() => setShare(!share)}
      />
      <ToggleRow
        title="Show others' pointers"
        subtitle="See where other people point."
        checked={show}
        onChange={() => setShow(!show)}
      />
    </section>
  );
}

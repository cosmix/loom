import { UserCog } from "lucide-react";
import type { Ref } from "react";

import { HeaderButton } from "@/plan/header/header-buttons";

export function RolesButton({
  onClick,
  ref,
  folded,
}: {
  onClick: () => void;
  ref?: Ref<HTMLButtonElement>;
  /** Glyph alone, with "Roles" as its tooltip (DESIGN.md, Header). */
  folded?: boolean;
}) {
  return (
    <HeaderButton
      ref={ref}
      icon={UserCog}
      label="Roles"
      aria-label="Roles"
      aria-haspopup="dialog"
      folded={folded}
      onClick={onClick}
    />
  );
}

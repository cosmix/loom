import { UsersIcon } from "lucide-react";
import type { Ref } from "react";

import { Button } from "@/components/ui/button";

export function RolesButton({
  onClick,
  ref,
}: {
  onClick: () => void;
  ref?: Ref<HTMLButtonElement>;
}) {
  return (
    <Button
      ref={ref}
      type="button"
      variant="ghost"
      data-look="quiet"
      className="plan-button"
      aria-haspopup="dialog"
      onClick={onClick}
    >
      <UsersIcon aria-hidden="true" />
      Roles
    </Button>
  );
}

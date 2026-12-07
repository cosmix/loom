import { Badge } from "@/components/ui/badge";

/**
 * A count that waits on the reader (unread, decisions, mentions): the accent pill of `.plan-count`
 * (`ui/design.css`; DESIGN.md, Header). The control it sits in spells the number into its name.
 * `prefix` leads the number inside the pill and tells two counts in one control apart ("@" for
 * mentions).
 */
export function Count({ children, prefix }: { children: number; prefix?: string }) {
  return (
    <Badge className="plan-count">
      {prefix}
      {children}
    </Badge>
  );
}

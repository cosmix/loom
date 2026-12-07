import { useAtom } from "jotai/react";
import { Moon, Sun, type LucideIcon } from "lucide-react";
import { createContext, use, type ComponentProps, type ReactNode } from "react";

import { cn } from "cn";
import { themeAtom } from "@/aurora-ui/shared/atoms/theme";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { OTHER_GLYPHS } from "@/plan/ui/glyphs";

type HeaderButtonProps = Omit<ComponentProps<typeof Button>, "variant" | "size" | "children"> & {
  /** The 14px glyph before the word. */
  icon?: LucideIcon;
  /** What leads in the glyph's place: an avatar, a status glyph. */
  lead?: ReactNode;
  /** The control's word. A folded control drops it from the bar and shows it as its tooltip. */
  label: ReactNode;
  /** Glyph alone. The caller passes `aria-label` unless `label` is plain text, which names it. */
  folded?: boolean;
  /** A folded control's tooltip, where it says more than the word. */
  tip?: ReactNode;
  /** What follows the word: a count. */
  children?: ReactNode;
};

const TipScope = createContext(false);
const TIP_DELAY = 250;

/**
 * One tooltip scope for the bar: the first tooltip waits, and a neighbour reached straight after
 * it shows at once. A control mounted outside the bar (a dialog, a Help scene) scopes itself.
 */
export function HeaderTips({ children }: { children: ReactNode }) {
  return (
    <TipScope value>
      <TooltipProvider delayDuration={TIP_DELAY}>{children}</TooltipProvider>
    </TipScope>
  );
}

/**
 * The header's one control (DESIGN.md, Header): a quiet `.plan-button` with a glyph and a word,
 * or the glyph alone with the word as its tooltip. The tooltip stays mounted either way, so
 * folding at a breakpoint never remounts the button under an open popover or the focus.
 */
export function HeaderButton({
  icon: Icon,
  lead,
  label,
  folded = false,
  tip,
  className,
  children,
  ...props
}: HeaderButtonProps) {
  const scoped = use(TipScope);
  const named = props["aria-label"] ?? (folded && typeof label === "string" ? label : undefined);
  const control = (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          data-look="quiet"
          data-folded={folded ? "" : undefined}
          {...props}
          aria-label={named}
          className={cn("plan-button plan-header-button", className)}
        >
          {lead ?? (Icon && <Icon aria-hidden="true" />)}
          {!folded && <span>{label}</span>}
          {children}
        </Button>
      </TooltipTrigger>
      {folded && (
        <TooltipContent side="bottom" sideOffset={6} className="motion-reduce:animate-none">
          {tip ?? label}
        </TooltipContent>
      )}
    </Tooltip>
  );
  return scoped ? control : <TooltipProvider delayDuration={TIP_DELAY}>{control}</TooltipProvider>;
}

type Foldable = { onClick: () => void; folded?: boolean };

export function SettingsButton({ onClick, folded }: Foldable) {
  return (
    <HeaderButton
      icon={OTHER_GLYPHS.settings}
      label="Settings"
      aria-label="Settings"
      folded={folded}
      onClick={onClick}
    />
  );
}

export function HelpButton({ onClick, folded }: Foldable) {
  return (
    <HeaderButton
      icon={OTHER_GLYPHS.help}
      label="Help"
      aria-label="Help"
      folded={folded}
      onClick={onClick}
    />
  );
}

/**
 * The scheme toggle, on the atom the dashboard's `ThemeToggle` writes. Its glyph is the scheme a
 * press switches to; in the bar it is the glyph alone, in the More menu it carries its words.
 */
export function ThemeButton({ worded = false }: { worded?: boolean }) {
  const [theme, setTheme] = useAtom(themeAtom);
  const next = theme === "dark" ? "light" : "dark";
  const label = `Switch to ${next} mode`;
  return (
    <HeaderButton
      icon={next === "light" ? Sun : Moon}
      label={label}
      aria-label={label}
      folded={!worded}
      onClick={() => setTheme(next)}
    />
  );
}

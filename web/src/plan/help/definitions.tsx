import { useId } from "react";

/** The grid of a definition list: as many 260px columns as the pane holds, 24px apart. */
export const TERMS_GRID =
  "grid grid-cols-[repeat(auto-fit,minmax(min(100%,260px),1fr))] gap-x-6 gap-y-4";

/** A name and what it means: one entry of a help body's definition list. */
export type Definition = readonly [name: string, meaning: string];

/**
 * A titled list of names and meanings, the body parts of the map and people topics: two columns
 * where the pane gives each 260px, one otherwise. The meaning is the text being read, so it is set
 * in the foreground ink at the body size, under its name at 600.
 */
export function Definitions({ title, items }: { title: string; items: readonly Definition[] }) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className="space-y-3">
      <h3 id={headingId} className="font-sans text-[15px] font-semibold text-foreground">
        {title}
      </h3>
      <dl className={TERMS_GRID}>
        {items.map(([name, meaning]) => (
          <div key={name}>
            <dt className="text-[14px] font-semibold leading-[1.5] text-foreground">{name}</dt>
            <dd className="text-[14px] leading-[1.5] text-foreground">{meaning}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

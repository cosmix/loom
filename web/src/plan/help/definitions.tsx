import { useId } from "react";

/** A name and what it means: one entry of a help body's definition list. */
export type Definition = readonly [name: string, meaning: string];

/** A titled two-column list of names and meanings, the body parts of the map and people topics. */
export function Definitions({ title, items }: { title: string; items: readonly Definition[] }) {
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className="space-y-3">
      <h3 id={headingId} className="font-sans text-[15px] font-semibold text-foreground">
        {title}
      </h3>
      <dl className="grid grid-cols-1 gap-x-6 gap-y-3 sm:grid-cols-2">
        {items.map(([name, meaning]) => (
          <div key={name}>
            <dt className="text-[13px] font-semibold leading-5 text-foreground">{name}</dt>
            <dd className="text-[13px] leading-5 text-muted-foreground">{meaning}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

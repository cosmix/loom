import { useAtom } from "jotai/react";
import { useState } from "react";

import { parseRate, rateCardAtom, type Rate, type RateCard } from "@/lib/statistics/rates";
import type { StatsView } from "@/lib/statistics/view";

import { formatValue } from "./format";
import "./statistics-lower.css";

const FIELDS = [
  { key: "input", label: "Input", name: "input" },
  { key: "cache_write", label: "Cache write", name: "cache write" },
  { key: "cache_read", label: "Cache read", name: "cache read" },
  { key: "output", label: "Output", name: "output" },
] as const;

/// The text of a row's four inputs, in the order of `FIELDS`.
type Texts = readonly string[];

function storedTexts(rate: Rate | undefined): Texts {
  return FIELDS.map(({ key }) => (rate ? String(rate[key]) : ""));
}

/// The rate four inputs spell, or null while any of them is empty or not a price.
function rateFrom(texts: Texts): Rate | null {
  const [input, cacheWrite, cacheRead, output] = texts.map(parseRate);
  if (input === null || cacheWrite === null || cacheRead === null || output === null) return null;
  return { input, cache_write: cacheWrite, cache_read: cacheRead, output };
}

function withRate(card: RateCard, model: string, rate: Rate | null): RateCard {
  const next = { ...card };
  if (rate) next[model] = rate;
  else delete next[model];
  return next;
}

/// The card holds complete rates only, so what is being typed lives beside it.
function useRateDrafts() {
  const [card, setCard] = useAtom(rateCardAtom);
  const [drafts, setDrafts] = useState<Readonly<Record<string, Texts>>>({});
  const textsOf = (model: string) => drafts[model] ?? storedTexts(card[model]);
  const type = (model: string, field: number, text: string) => {
    const texts = textsOf(model).map((old, index) => (index === field ? text : old));
    setDrafts((all) => ({ ...all, [model]: texts }));
    setCard(withRate(card, model, rateFrom(texts)));
  };
  const clear = () => {
    setDrafts({});
    setCard({});
  };
  return { card, drafts, textsOf, type, clear };
}

/// Dollars of `model` in the selection over its efforts; null without a rate or any use.
function selectionCost(view: StatsView, model: string): number | null {
  const costs = view.models.flatMap((row) =>
    row.model === model && row.cost !== null ? [row.cost] : [],
  );
  return costs.length === 0 ? null : costs.reduce((sum, cost) => sum + cost, 0);
}

function RateRow({
  model,
  view,
  texts,
  onType,
}: {
  model: string;
  view: StatsView;
  texts: Texts;
  onType: (field: number, text: string) => void;
}) {
  const color = view.models.find((row) => row.model === model)?.color;
  return (
    <tr>
      <td data-span="">
        <i
          className="st-swatch"
          style={{ background: color ?? "var(--muted-foreground)" }}
          aria-hidden="true"
        />{" "}
        {model}
      </td>
      {FIELDS.map(({ key, label, name }, field) => (
        <td key={key} className="st-num" data-label={label}>
          <input
            className="st-rate-input"
            type="text"
            inputMode="decimal"
            autoComplete="off"
            aria-label={`${model} ${name} rate`}
            aria-invalid={texts[field] !== "" && parseRate(texts[field]) === null}
            value={texts[field]}
            onChange={(event) => onType(field, event.target.value)}
          />
        </td>
      ))}
      <td className="st-num st-strong" data-label="Selection cost">
        {formatValue("cost", selectionCost(view, model))}
      </td>
    </tr>
  );
}

function RateTable({
  models,
  view,
  textsOf,
  onType,
}: {
  models: readonly string[];
  view: StatsView;
  textsOf: (model: string) => Texts;
  onType: (model: string, field: number, text: string) => void;
}) {
  return (
    <div className="ledger st-scroll">
      <table className="st-table" aria-labelledby="st-rates-title">
        <thead>
          <tr>
            <th scope="col">Model</th>
            {FIELDS.map(({ key, label }) => (
              <th key={key} scope="col" className="st-num">
                {label}
              </th>
            ))}
            <th scope="col" className="st-num">
              Selection cost
            </th>
          </tr>
        </thead>
        <tbody>
          {models.map((model) => (
            <RateRow
              key={model}
              model={model}
              view={view}
              texts={textsOf(model)}
              onType={(field, text) => onType(model, field, text)}
            />
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function RateCardPanel({ view, onClose }: { view: StatsView; onClose: () => void }) {
  const { card, drafts, textsOf, type, clear } = useRateDrafts();
  // By name: a figure changing while a price is typed must not move the row being typed in.
  const models = [
    ...new Set([
      ...view.models.map((row) => row.model),
      ...view.unpriced,
      ...Object.keys(card),
      ...Object.keys(drafts),
    ]),
  ].sort();
  return (
    <section className="st-card st-rates" aria-labelledby="st-rates-title">
      <div className="st-lower-head">
        <div>
          <h3 id="st-rates-title" className="st-title">
            Rate card
          </h3>
          <p className="st-sub">Your prices, in dollars per million tokens.</p>
          <p className="st-sub">Kept in this browser only. Loom ships no price table.</p>
        </div>
        <div className="st-actions">
          <button type="button" className="st-btn" onClick={clear}>
            Clear all rates
          </button>
          <button type="button" className="st-btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
      <RateTable models={models} view={view} textsOf={textsOf} onType={type} />
      {view.unpriced.length > 0 && (
        <p className="st-sub">
          Unpriced: {view.unpriced.join(", ")}. A model with no rate is left out of the total, never
          priced at zero.
        </p>
      )}
    </section>
  );
}

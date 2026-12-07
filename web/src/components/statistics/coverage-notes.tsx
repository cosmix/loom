import "./statistics-lower.css";

const STATEMENTS = [
  "Time is counted in the hour it was spent, in your local time zone. A plan that ran across midnight belongs to both days.",
  "Tokens are recorded per stage, not per hour. Each stage's tokens are spread over the hours its agents were executing, so hourly and daily token figures are estimates; totals over whole plans are exact.",
  "Only finished plans are archived. A plan still running is on the graph and ledger views.",
  "Token counts come from local transcripts and are a lower bound.",
  "Plans archived before projects were recorded appear under “Unlabelled”.",
];

export function CoverageNotes() {
  return (
    <section className="st-card" aria-labelledby="st-coverage-title">
      <h2 id="st-coverage-title" className="st-h2">
        What these numbers cover
      </h2>
      <p className="st-sub">
        Every figure is computed in the browser from one read of the archive, so a selection never
        waits on the server.
      </p>
      <ul className="st-notes">
        {STATEMENTS.map((statement) => (
          <li key={statement}>{statement}</li>
        ))}
      </ul>
    </section>
  );
}

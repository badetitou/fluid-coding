import type { LanguageQueryResult } from '@fluid-coding/contracts';

interface LanguageQuerySummaryProps {
  result: LanguageQueryResult | null;
}

export function LanguageQuerySummary({ result }: LanguageQuerySummaryProps) {
  if (!result) return <p className="panel-note">Waiting for the first local query…</p>;
  return (
    <div className="query-summary">
      <dl className="query-metrics">
        <div>
          <dt>provider</dt>
          <dd>{result.providerId}</dd>
        </div>
        <div>
          <dt>symbols</dt>
          <dd>{result.symbols.length}</dd>
        </div>
        <div>
          <dt>relations</dt>
          <dd>{result.relations.length}</dd>
        </div>
      </dl>
      <div className="query-symbols">
        {result.symbols.map((symbol) => (
          <span key={symbol.key} className="query-symbol">
            <b>{symbol.kind}</b> {symbol.name}
            <small>{symbol.range ? `:${symbol.range.startLine + 1}` : ''}</small>
          </span>
        ))}
      </div>
      {result.relations.length > 0 ? (
        <ul className="query-relations">
          {result.relations.map((relation) => (
            <li key={`${relation.from}-${relation.to}-${relation.kind}`}>
              <code>{relation.from}</code> → <code>{relation.to}</code> · {relation.kind}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

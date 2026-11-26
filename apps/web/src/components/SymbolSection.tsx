import { useState } from 'react';
import type { Glyph } from '../mock/data';
import { nonSourceCount, visibleSymbols } from '../lib/structure';

/** Symbol list of a cell. Tests and build scripts are hidden unless the toggle is on. */
export function SymbolSection({ symbols }: { symbols: Glyph[] }) {
  const [includeNonSource, setIncludeNonSource] = useState(false);
  const shown = visibleSymbols(symbols, includeNonSource);
  const hidden = nonSourceCount(symbols);

  return (
    <section className="inspector-section">
      <h3>Symbols</h3>
      {hidden > 0 ? (
        <label className="symbol-filter">
          <input
            type="checkbox"
            checked={includeNonSource}
            onChange={(event) => setIncludeNonSource(event.target.checked)}
          />
          Include tests / build scripts ({hidden})
        </label>
      ) : null}
      {shown.length > 0 ? (
        <ul className="symbol-list">
          {shown.map((symbol) => (
            <li key={symbol.key}>
              <span className="symbol-kind">{symbol.kind}</span>
              <span className="symbol-name">{symbol.name}</span>
              <code className="symbol-file">{symbol.file}</code>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">
          {symbols.length > 0 ? 'Only tests or build scripts in this cell.' : 'No symbols recorded in this cell.'}
        </p>
      )}
    </section>
  );
}

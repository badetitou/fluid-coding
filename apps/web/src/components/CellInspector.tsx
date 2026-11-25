import { Link } from 'react-router-dom';
import { useWorkspace } from '../app/WorkspaceDataProvider';
import type { Cell } from '../mock/data';
import {
  cellLinks,
  cellState,
  cellSymbols,
  stateLabel,
  tagsForCell,
} from '../lib/structure';
import type { PillTone } from './Pill';
import { Pill } from './Pill';

const stateTone: Record<ReturnType<typeof cellState>, PillTone> = {
  changed: 'danger',
  'impacted-1': 'warn',
  'impacted-2': 'accent',
  stable: 'muted',
};

export function CellInspector({ cell }: { cell: Cell }) {
  const ws = useWorkspace();
  const state = cellState(cell);
  const symbols = cellSymbols(ws, cell.id);
  const links = cellLinks(ws, cell.id);
  const cellTags = tagsForCell(ws, cell.id);

  return (
    <aside className="inspector panel" aria-label={`Cell detail: ${cell.id}`}>
      <header className="panel-head">
        <div className="panel-heading">
          <span className="inspector-eyebrow">
            {cell.layer} / {cell.domain}
          </span>
          <h2 className="panel-title">{cell.id}</h2>
        </div>
        <Pill tone={stateTone[state]} dot>
          {stateLabel(state)}
        </Pill>
      </header>
      <div className="inspector-body">
        <div className="inspector-stats">
          <div>
            <span>symbols</span>
            <strong>{cell.size}</strong>
          </div>
          <div>
            <span>edges</span>
            <strong>{links.incoming.length + links.outgoing.length}</strong>
          </div>
          <div>
            <span>tags</span>
            <strong>{cellTags.length}</strong>
          </div>
          <div>
            <span>weight</span>
            <strong>{links.weight}</strong>
          </div>
        </div>

        <section className="inspector-section">
          <h3>Symbols</h3>
          {symbols.length > 0 ? (
            <ul className="symbol-list">
              {symbols.map((symbol) => (
                <li key={symbol.key}>
                  <span className="symbol-kind">{symbol.kind}</span>
                  <span className="symbol-name">{symbol.name}</span>
                  <code className="symbol-file">{symbol.file}</code>
                </li>
              ))}
            </ul>
          ) : (
            <p className="muted">No symbols recorded in the demo fixture.</p>
          )}
        </section>

        <section className="inspector-section">
          <h3>Relations</h3>
          {links.outgoing.length + links.incoming.length > 0 ? (
            <ul className="relation-list">
              {links.outgoing.slice(0, 3).map((edge) => (
                <li key={`out:${edge.to}`}>
                  <span className="relation-dir">out</span>
                  <code>{edge.to}</code>
                  <span className="relation-weight">×{edge.weight}</span>
                </li>
              ))}
              {links.incoming.slice(0, 3).map((edge) => (
                <li key={`in:${edge.from}`}>
                  <span className="relation-dir">in</span>
                  <code>{edge.from}</code>
                  <span className="relation-weight">×{edge.weight}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="muted">No matrix edges touch this cell.</p>
          )}
        </section>

        <section className="inspector-section">
          <h3>Tags</h3>
          {cellTags.length > 0 ? (
            <div className="brief-chips">
              {cellTags.map((tag) => (
                <span key={tag.id} className="cell-chip">
                  {tag.target}
                  <em>{tag.status}</em>
                </span>
              ))}
            </div>
          ) : (
            <p className="muted">No tags on the symbols of this cell.</p>
          )}
        </section>

        <Link className="btn btn-primary inspector-open" to="/code">
          Open in Code
        </Link>
      </div>
    </aside>
  );
}

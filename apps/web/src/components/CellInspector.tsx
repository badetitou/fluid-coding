import type { StructureMatrix } from '@fluid-coding/contracts';
import { cellDegrees, cellLabel, cellRelations } from '../pages/structure/model';
import { Pill } from './Pill';
import { SymbolSection } from './SymbolSection';

/** The cell at `index`: its counts and the edges that touch it, read from the matrix. */
export function CellInspector({ matrix, index }: { matrix: StructureMatrix; index: number }) {
  const cell = matrix.cells[index];
  if (!cell) return null;
  const relations = cellRelations(matrix, index);
  const label = (other: number) => {
    const target = matrix.cells[other];
    return target ? cellLabel(target) : `cell ${other}`;
  };

  return (
    <aside className="inspector panel" aria-label={`Cell detail: ${cell.id}`}>
      <header className="panel-head">
        <div className="panel-heading">
          <span className="inspector-eyebrow">{cell.layer}</span>
          <h2 className="panel-title">{cell.domain}</h2>
        </div>
        <Pill tone="muted" dot>
          {cell.id}
        </Pill>
      </header>
      <div className="inspector-body">
        <div className="inspector-stats">
          <div>
            <span>symbols</span>
            <strong>{cell.symbols}</strong>
          </div>
          <div>
            <span>files</span>
            <strong>{cell.files ?? '—'}</strong>
          </div>
          <div>
            <span>edges</span>
            <strong>{cellDegrees(matrix)[index] ?? 0}</strong>
          </div>
          <div>
            <span>weight</span>
            <strong>{relations.weight}</strong>
          </div>
        </div>

        <SymbolSection cell={cell} />

        <section className="inspector-section">
          <h3>Relations</h3>
          {relations.outgoing.length + relations.incoming.length > 0 ? (
            <ul className="relation-list">
              {relations.outgoing.slice(0, 3).map((relation) => (
                <li key={`out:${relation.cell}`}>
                  <span className="relation-dir">out</span>
                  <code>{label(relation.cell)}</code>
                  <span className="relation-weight">×{relation.weight}</span>
                </li>
              ))}
              {relations.incoming.slice(0, 3).map((relation) => (
                <li key={`in:${relation.cell}`}>
                  <span className="relation-dir">in</span>
                  <code>{label(relation.cell)}</code>
                  <span className="relation-weight">×{relation.weight}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="muted">No matrix edges touch this cell.</p>
          )}
        </section>
      </div>
    </aside>
  );
}

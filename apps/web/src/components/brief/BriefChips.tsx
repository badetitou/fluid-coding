import type { BriefFacts } from '../../lib/brief';

interface BriefChipsProps {
  title: string;
  total: number;
  kind: 'changed' | 'impacted';
  cells: BriefFacts['impactedCells'];
  hidden: number;
}

export function BriefChips({ title, total, kind, cells, hidden }: BriefChipsProps) {
  return (
    <section className="brief-section">
      <h3>
        {title} <span>{total}</span>
      </h3>
      <div className="brief-chips">
        {cells.map((cell) => (
          <span key={cell.id} className={`cell-chip is-${kind}`}>
            {cell.id}
            {kind === 'impacted' ? <em>d{cell.distance}</em> : null}
          </span>
        ))}
        {hidden > 0 ? <span className="cell-chip is-more">+{hidden}</span> : null}
      </div>
    </section>
  );
}

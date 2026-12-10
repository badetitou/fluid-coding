import { X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useMemo } from 'react';
import { Pill } from '../../components/Pill';
import { cellLinks, impactLabel, memberLabel, memberLanguage, type CellLink, type ImpactMark, type Matrix } from './model';
import { VirtualList } from './VirtualList';

interface InspectorProps {
  matrix: Matrix;
  cellId: string;
  mark: ImpactMark | null;
  onClose: () => void;
  onSelect: (cellId: string) => void;
}

const LINK_LIMIT = 60;

function Links({ title, links, onSelect }: { title: string; links: CellLink[]; onSelect: (cellId: string) => void }) {
  return (
    <section className="inspector-section">
      <h3>{title} <span className="inspector-count">{links.length}</span></h3>
      {links.length === 0 ? <p className="structure-note">None.</p> : null}
      <ul className="inspector-links">
        {links.slice(0, LINK_LIMIT).map((link) => (
          <li key={`${link.cellId}:${link.kind}`}>
            <button type="button" className="inspector-link" onClick={() => onSelect(link.cellId)} title={link.cellId}>
              <span className="inspector-link-name">{link.cellId}</span>
              <Pill tone="muted">{link.kind} ×{link.weight}</Pill>
            </button>
          </li>
        ))}
      </ul>
      {links.length > LINK_LIMIT ? <p className="structure-note">+{links.length - LINK_LIMIT} more, lightest hidden.</p> : null}
    </section>
  );
}

/** The selected cell: its impact, its typed edges to and from other cells, and its members (virtualized). */
export function CellInspector({ matrix, cellId, mark, onClose, onSelect }: InspectorProps) {
  const cell = matrix.cells.find((candidate) => candidate.id === cellId);
  const links = useMemo(() => cellLinks(matrix, cellId), [matrix, cellId]);
  if (!cell) return null;
  return (
    <aside className="inspector" aria-label={`Cell ${cell.id}`}>
      <header className="inspector-head">
        <div>
          <h2 className="inspector-title" title={cell.domain}>{cell.domain}</h2>
          <p className="structure-note">{cell.layer} layer, {cell.size} entities</p>
        </div>
        <Button type="button" variant="ghost" size="icon-xs" aria-label="Close inspector" onClick={onClose}><X /></Button>
      </header>
      {mark ? <Pill tone={mark.status === 'changed' ? 'warn' : 'violet'}>{impactLabel(mark)}</Pill> : null}
      <Links title="Outgoing" links={links.outgoing} onSelect={onSelect} />
      <Links title="Incoming" links={links.incoming} onSelect={onSelect} />
      <section className="inspector-section inspector-members">
        <h3>Members <span className="inspector-count">{cell.members.length}</span></h3>
        <VirtualList
          items={cell.members}
          rowHeight={30}
          label={`Members of ${cell.domain}`}
          renderRow={(key) => (
            <>
              <span className="inspector-member" title={key}>{memberLabel(key)}</span>
              <span className="inspector-lang">{memberLanguage(key)}</span>
            </>
          )}
        />
      </section>
    </aside>
  );
}

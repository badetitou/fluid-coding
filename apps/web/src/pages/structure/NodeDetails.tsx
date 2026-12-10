import { ArrowLeft, ArrowRight } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { inspect } from '../../inspector';
import { Pill } from '../../components/Pill';
import { cellTitle, neighbours, type GraphModel } from './graphModel';
import { impactLabel, type ImpactMark } from './model';

interface DetailsProps {
  model: GraphModel;
  node: number;
  mark: ImpactMark | null;
  onPick: (node: number) => void;
}

const LIMIT = 40;

/** One entity: where it lives, its impact, and the entities it uses or is used by. */
export function NodeDetails({ model, node, mark, onPick }: DetailsProps) {
  const entity = model.nodes[node];
  if (!entity) return null;
  const links = neighbours(model.edges, node);
  return (
    <section className="inspector-section" aria-label={`Entity ${entity.name}`}>
      <h3 className="inspector-title" title={entity.key}>{entity.name}</h3>
      <p className="structure-note">{entity.kind} in {cellTitle(entity.cell)}<br />{entity.file}:{entity.line}</p>
      <Button type="button" variant="outline" size="xs" className="self-start" onClick={(event) => { const box = event.currentTarget.getBoundingClientRect(); inspect(entity.key, { x: box.left, y: box.bottom }); }}>Inspect</Button>
      {mark ? <Pill tone={mark.status === 'changed' ? 'warn' : 'violet'}>{impactLabel(mark)}</Pill> : null}
      <h3>Edges <span className="inspector-count">{links.length}</span></h3>
      {links.length === 0 ? <p className="structure-note">No edge reaches this entity.</p> : null}
      <ul className="inspector-links">
        {links.slice(0, LIMIT).map((link, index) => (
          <li key={`${link.node}:${link.kind}:${link.direction}:${index}`}>
            <button type="button" className="inspector-link" onClick={() => onPick(link.node)}>
              <span className="inspector-link-name">{link.direction === 'out' ? <ArrowRight className="inline size-3.5" aria-label="uses" /> : <ArrowLeft className="inline size-3.5" aria-label="used by" />} {model.nodes[link.node]?.name}</span>
              <Pill tone="muted">{link.kind}</Pill>
            </button>
          </li>
        ))}
      </ul>
      {links.length > LIMIT ? <p className="structure-note">+{links.length - LIMIT} more.</p> : null}
    </section>
  );
}

import type { CodeGraphNode } from '@fluid-coding/contracts';
import { Pill } from '../../components/Pill';
import { locationOf, overlayLabel, type NodeOverlay } from './model';

/** The selected node: its symbol, file, cell and impact, all read from the loaded graph. */
export function GraphInspector({ node, overlay }: { node: CodeGraphNode; overlay: NodeOverlay }) {
  const location = locationOf(node);
  return (
    <aside className="inspector panel" aria-label={`Node detail: ${node.name}`}>
      <header className="panel-head">
        <div className="panel-heading">
          <span className="inspector-eyebrow">{node.kind}</span>
          <h2 className="panel-title">{node.name}</h2>
        </div>
        <Pill tone={overlay.changed ? 'accent' : 'muted'} dot>
          {overlayLabel(overlay)}
        </Pill>
      </header>
      <div className="inspector-body">
        <dl className="graph-facts">
          <dt>Symbol</dt>
          <dd>
            <code>{node.key}</code>
          </dd>
          <dt>File</dt>
          <dd>{location ?? 'No location from the provider'}</dd>
          <dt>Cell</dt>
          <dd>{node.cell ?? 'Not assigned by the matrix spec'}</dd>
          <dt>Incoming</dt>
          <dd>{node.inDegree}</dd>
          <dt>Outgoing</dt>
          <dd>{node.outDegree}</dd>
          {node.external ? (
            <>
              <dt>Origin</dt>
              <dd>External to the workspace</dd>
            </>
          ) : null}
        </dl>
      </div>
    </aside>
  );
}

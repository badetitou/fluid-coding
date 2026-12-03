import { useMemo, useState } from 'react';
import type { CodeGraphView, Impact } from '@fluid-coding/contracts';
import { Panel } from '../../components/Panel';
import { GraphInspector } from './GraphInspector';
import { GraphNodeList } from './GraphNodeList';
import { overlayIndex, rowOrder } from './model';

/** The loaded graph: the node list with the impact overlay, and the inspector of the selected node. */
export function StructureGraphView({ view, impact }: { view: CodeGraphView; impact: Impact }) {
  const [impactedOnly, setImpactedOnly] = useState(false);
  const [picked, setPicked] = useState<number | null>(null);
  const overlayOf = useMemo(() => overlayIndex(impact), [impact]);
  const order = useMemo(() => rowOrder(view, overlayOf, impactedOnly), [view, overlayOf, impactedOnly]);
  const selected = picked !== null && view.nodes[picked] ? picked : (order[0] ?? null);
  const node = selected === null ? undefined : view.nodes[selected];

  return (
    <div className="structure-layout">
      <Panel
        className="matrix-panel"
        title="Code graph"
        subtitle={`${view.nodes.length} nodes · ${view.edges.length} edges`}
        flush
      >
        <div className="matrix-toolbar">
          <label className="graph-filter">
            <input type="checkbox" checked={impactedOnly} onChange={(event) => setImpactedOnly(event.target.checked)} />
            Only the change and its impact
          </label>
          <span className="legend-note">{order.length} shown</span>
        </div>
        {order.length === 0 ? (
          <p className="graph-none">Nothing is changed or impacted in this graph.</p>
        ) : (
          <GraphNodeList
            nodes={view.nodes}
            order={order}
            overlayOf={overlayOf}
            activeIndex={selected}
            onActivate={setPicked}
          />
        )}
        <div className="matrix-foot">
          <span>{view.unresolvedEdges > 0 ? `${view.unresolvedEdges} relations could not be drawn` : 'Select a node to inspect it'}</span>
        </div>
      </Panel>
      {node && selected !== null ? <GraphInspector node={node} overlay={overlayOf(node.cell)} /> : null}
    </div>
  );
}

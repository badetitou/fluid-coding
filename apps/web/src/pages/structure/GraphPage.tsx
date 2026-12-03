import '../../styles/structure.css';
import { structureApi } from '../../api/structure';
import { GraphView } from './GraphView';
import { StructureStatus } from './StructureStatus';
import { useStructureResource } from './useStructureResource';

const loadGraph = () => structureApi.graph();
const loadMatrix = () => structureApi.matrix();
const loadImpact = () => structureApi.impact();

/** Lazy `structure-graph` review tab, in its own chunk. Matrix and impact only add layers and overlay. */
function GraphPage() {
  const [graph, reload] = useStructureResource(loadGraph);
  const [matrix, reloadMatrix] = useStructureResource(loadMatrix);
  const [impact] = useStructureResource(loadImpact);
  const ready = graph.phase === 'ready' ? graph.data : null;
  if (!ready?.graph) {
    return (
      <section className="page structure-page">
        <StructureStatus resource={graph} onRetry={reload} subject="graph" />
      </section>
    );
  }
  // Wait for the matrix answer so the layout is computed once, with the layers in their order.
  if (matrix.phase === 'loading' || matrix.phase === 'indexing') {
    return (
      <section className="page structure-page">
        <StructureStatus resource={matrix} onRetry={reloadMatrix} subject="graph layers" />
      </section>
    );
  }
  return (
    <section className="page structure-page">
      <GraphView
        graph={ready.graph}
        matrix={matrix.phase === 'ready' ? (matrix.data.matrix ?? null) : null}
        generation={ready.generation}
        rulesSource={ready.rulesSource}
        impact={impact.phase === 'ready' ? (impact.data.impact ?? null) : null}
      />
    </section>
  );
}

export default GraphPage;

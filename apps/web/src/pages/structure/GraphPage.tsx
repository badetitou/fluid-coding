import { useCallback } from 'react';
import '../../styles/structure.css';
import { ViewShell } from '../../components/view/ViewShell';
import { structureApi } from '../../api/structure';
import { useShowAllNodes } from '../../hooks/useShowAllNodes';
import { GraphView } from './GraphView';
import { StructureStatus } from './StructureStatus';
import { useStructureResource } from './useStructureResource';

const loadMatrix = () => structureApi.matrix();
const loadImpact = () => structureApi.impact();

/** Lazy `structure-graph` review tab, in its own chunk. Matrix and impact only add layers and overlay. */
function GraphPage() {
  const showAll = useShowAllNodes();
  // The graph answer depends on the saved choice: a new choice asks the server for the other mode.
  const loadGraph = useCallback(() => structureApi.graph(), [showAll.showAll]);
  const [graph, reload] = useStructureResource(loadGraph, showAll.loaded);
  const [matrix, reloadMatrix] = useStructureResource(loadMatrix);
  const [impact] = useStructureResource(loadImpact);
  const ready = graph.phase === 'ready' ? graph.data : null;
  if (!ready?.graph) {
    return (
      <ViewShell className="structure-page">
        <StructureStatus resource={graph} onRetry={reload} subject="graph" />
      </ViewShell>
    );
  }
  // Wait for the matrix answer so the layout is computed once, with the layers in their order.
  if (matrix.phase === 'loading' || matrix.phase === 'indexing') {
    return (
      <ViewShell className="structure-page">
        <StructureStatus resource={matrix} onRetry={reloadMatrix} subject="graph layers" />
      </ViewShell>
    );
  }
  return (
    <GraphView
      graph={ready.graph}
      matrix={matrix.phase === 'ready' ? (matrix.data.matrix ?? null) : null}
      impact={impact.phase === 'ready' ? (impact.data.impact ?? null) : null}
      showAll={showAll}
    />
  );
}

export default GraphPage;

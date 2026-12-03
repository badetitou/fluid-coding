import { PageHeader } from '../../components/PageHeader';
import { GraphEmpty, GraphFailureState, GraphLoading } from './StructureGraphStates';
import { StructureGraphView } from './StructureGraphView';
import { useCodeGraph } from './useCodeGraph';

/** The Structure graph tab: the server's code graph with the impact overlay, read once when the tab opens. */
export function StructureGraphPage() {
  const state = useCodeGraph();
  return (
    <div className="page">
      <PageHeader title="The graph of the change" />
      {state.status === 'loading' ? <GraphLoading /> : null}
      {state.status === 'error' ? <GraphFailureState failure={state.failure} /> : null}
      {state.status === 'ready' && state.view.nodes.length === 0 ? <GraphEmpty /> : null}
      {state.status === 'ready' && state.view.nodes.length > 0 ? (
        <StructureGraphView view={state.view} impact={state.impact} />
      ) : null}
    </div>
  );
}

import { lazy, Suspense } from 'react';
import { EmptyState } from '../components/EmptyState';
import { PageHeader } from '../components/PageHeader';
import { StructureFailureState, StructureLoading } from './structure/StructureStates';
import { StructureView } from './structure/StructureView';
import { useStructureMatrix } from './structure/useStructureMatrix';

// Lazy: the analysis panel and its schema stay out of the initial 150 KiB budget.
const AnalysisSection = lazy(() => import('../components/AnalysisSection'));

/** The Structure tab: the server's layer × domain matrix, one request per tab open. */
export function StructurePage() {
  const state = useStructureMatrix();

  return (
    <div className="page">
      <PageHeader title="The shape of the change" />
      {state.status === 'loading' ? <StructureLoading /> : null}
      {state.status === 'error' ? <StructureFailureState failure={state.failure} /> : null}
      {state.status === 'ready' && state.matrix.cells.length === 0 ? (
        <EmptyState title="No cells" detail="Structure found no top-level symbols in this checkout." />
      ) : null}
      {state.status === 'ready' && state.matrix.cells.length > 0 ? <StructureView matrix={state.matrix} /> : null}

      <Suspense fallback={null}>
        <AnalysisSection />
      </Suspense>
    </div>
  );
}

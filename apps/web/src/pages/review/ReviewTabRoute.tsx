import { lazy, Suspense, type ComponentType, type LazyExoticComponent } from 'react';
import type { ReviewTabCatalog, ReviewTabKind } from '@fluid-coding/contracts';
import { Navigate, useLocation, useOutletContext, useParams } from 'react-router-dom';
import { EmptyState } from '../../components/EmptyState';
import { resolveReviewTab } from './tabsModel';

// One renderer per kind; a plugin picks its renderer through its manifest `kind`. Each loads on
// demand so the initial bundle stays within budget (docs/quality/performance.md).
const renderers: Record<ReviewTabKind, LazyExoticComponent<ComponentType>> = {
  changes: lazy(() => import('../ChangesPage').then((module) => ({ default: module.ChangesPage }))),
  structure: lazy(() => import('../StructurePage').then((module) => ({ default: module.StructurePage }))),
  'structure-graph': lazy(() =>
    import('../structure-graph/StructureGraphPage').then((module) => ({ default: module.StructureGraphPage })),
  ),
  'session-analysis': lazy(() => import('../SessionAnalysisPage')),
};

/** `/review/:tab`: renders the tab from the plugin catalog the review page loaded. */
export function ReviewTabRoute() {
  const catalog = useOutletContext<ReviewTabCatalog | null>();
  const { tab: id } = useParams();
  const { search } = useLocation();
  if (!catalog) return null;
  const resolution = resolveReviewTab(catalog.tabs, id);
  if (resolution.kind === 'redirect') return <Navigate to={`/review/${resolution.to}${search}`} replace />;
  if (resolution.kind === 'empty') {
    return <EmptyState title="No review tab" detail="No review-tab plugin is registered." />;
  }
  const Renderer = renderers[resolution.tab.kind];
  return (
    <Suspense fallback={null}>
      <Renderer />
    </Suspense>
  );
}

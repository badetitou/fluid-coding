import { Button } from '@/components/ui/button';
import { lazy, Suspense, type ComponentType, type LazyExoticComponent } from 'react';
import type { ReviewTabCatalog, ReviewTabEntry, ReviewTabKind } from '@fluid-coding/contracts';
import { Link, Navigate, useLocation, useOutletContext, useParams } from 'react-router-dom';
import { EmptyState } from '../../components/EmptyState';
import { resolveReviewTab } from './tabsModel';

// One renderer per kind; a View plugin picks its renderer and binding in its manifest and ships no
// code. Each loads on demand so the initial bundle stays within budget (docs/quality/performance.md).
// Only `plugin-result` reads its tab: the same renderer draws every plugin result, so it needs the binding.
interface RendererProps {
  tab: ReviewTabEntry;
}

const renderers: Record<ReviewTabKind, LazyExoticComponent<ComponentType<RendererProps>>> = {
  changes: lazy(() => import('../ChangesPage').then((module) => ({ default: module.ChangesPage }))),
  // Session analysis is an AI view now (/ai-review); a project plugin of this kind still renders here.
  'session-analysis': lazy(() => import('../SessionAnalysisPage')),
  'structure-matrix': lazy(() => import('../structure/MatrixPage')),
  'structure-graph': lazy(() => import('../structure/GraphPage')),
  'architectural-map': lazy(() => import('../map/MapTab')),
  'plugin-result': lazy(() => import('../pluginResult/PluginResultPage')),
};

/** `/review/:tab`: renders the View from the registry's review-tab catalog the review page loaded. */
export function ReviewTabRoute() {
  const catalog = useOutletContext<ReviewTabCatalog | null>();
  const { tab: id } = useParams();
  const { search } = useLocation();
  if (!catalog) return null;
  const resolution = resolveReviewTab(catalog.tabs, id);
  if (resolution.kind === 'redirect') return <Navigate to={`/review/${resolution.to}${search}`} replace />;
  if (resolution.kind === 'moved') return <Navigate to={`${resolution.href}${search}`} replace />;
  if (resolution.kind === 'off') {
    return (
      <EmptyState
        role="status"
        title="This tab is switched off for this project"
        detail="A built-in analysis that this tab reads is switched off in the project's plugin settings."
        action={<Button asChild size="sm" variant="outline"><Link to={`/review/${resolution.first}${search}`}>Open {resolution.first}</Link></Button>}
      />
    );
  }
  if (resolution.kind === 'empty') {
    return <EmptyState title="No review tab" detail="No view plugin is registered for the review bar." />;
  }
  if (resolution.kind === 'unbound') {
    return <EmptyState title={`${resolution.tab.title} is not available`} detail={resolution.reason} />;
  }
  const Renderer = renderers[resolution.renderer];
  return (
    <Suspense fallback={null}>
      <Renderer key={resolution.tab.id} tab={resolution.tab} />
    </Suspense>
  );
}

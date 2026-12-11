import { Suspense } from 'react';
import { Navigate, Outlet, useLocation, useParams } from 'react-router-dom';
import { EmptyState } from '../../components/EmptyState';
import { ViewTabsBar } from '../../components/view/ViewTabsBar';
import { AI_VIEWS, resolveAiView } from './aiViews';

/** The AI review page: its views are tabs in the same bar the review page uses. */
export function AiReviewPage() {
  return (
    <div className="review-page">
      <ViewTabsBar label="AI views" items={AI_VIEWS.map(({ id, title }) => ({ id, title }))} />
      <Outlet />
    </div>
  );
}

/** `/ai-review/:view`: draws the view the URL names, or the first one when it names none. */
export function AiViewRoute() {
  const { view: id } = useParams();
  const { search } = useLocation();
  const resolution = resolveAiView(AI_VIEWS, id);
  if (resolution.kind === 'redirect') return <Navigate to={`/ai-review/${resolution.to}${search}`} replace />;
  if (resolution.kind === 'empty') return <EmptyState title="No AI view" detail="No AI view is registered yet." />;
  const { Component } = resolution.view;
  return (
    <Suspense fallback={null}>
      <Component />
    </Suspense>
  );
}

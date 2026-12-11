import { lazy, type ComponentType, type LazyExoticComponent } from 'react';

/** An AI view: one tab of the AI review page, drawn by its own lazy page. */
export interface AiView {
  id: string;
  title: string;
  Component: LazyExoticComponent<ComponentType>;
}

/**
 * The AI views, in page order. Session analysis comes first; a new AI view is one more entry here.
 * Each loads on demand so the initial bundle stays within budget (docs/quality/performance.md).
 */
export const AI_VIEWS: AiView[] = [
  {
    id: 'session-analysis',
    title: 'Session analysis',
    Component: lazy(() => import('../SessionAnalysisPage')),
  },
  {
    id: 'activity',
    title: 'Activity',
    Component: lazy(() => import('./activity/ActivityPage')),
  },
  {
    id: 'run-timeline',
    title: 'Run timeline',
    Component: lazy(() => import('./runTimeline/RunTimelinePage')),
  },
];

export type AiViewResolution<T extends { id: string }> =
  | { kind: 'show'; view: T }
  | { kind: 'redirect'; to: string }
  | { kind: 'empty' };

/** No segment or an unknown one lands on the first AI view; an empty list has nothing to show. */
export function resolveAiView<T extends { id: string }>(views: T[], id: string | undefined): AiViewResolution<T> {
  const view = id ? views.find((candidate) => candidate.id === id) : undefined;
  if (view) return { kind: 'show', view };
  const first = views[0];
  return first ? { kind: 'redirect', to: first.id } : { kind: 'empty' };
}

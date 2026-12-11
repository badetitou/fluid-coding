import { describe, expect, it } from 'vitest';
import { AI_VIEWS, resolveAiView } from './aiViews';

describe('AI views', () => {
  it('lists session analysis first, so it is the view a bare AI review URL opens', () => {
    expect(AI_VIEWS.map((view) => view.id)).toEqual(['session-analysis', 'activity', 'run-timeline']);
    expect(resolveAiView(AI_VIEWS, undefined)).toEqual({ kind: 'redirect', to: 'session-analysis' });
  });

  it('shows the view the URL names', () => {
    const resolution = resolveAiView(AI_VIEWS, 'session-analysis');
    expect(resolution.kind === 'show' && resolution.view.title).toBe('Session analysis');
  });

  it('sends an unknown view to the first one, and an empty list has nothing to show', () => {
    expect(resolveAiView(AI_VIEWS, 'removed')).toEqual({ kind: 'redirect', to: 'session-analysis' });
    expect(resolveAiView([], 'anything')).toEqual({ kind: 'empty' });
  });
});

import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { pluginErrorLines, resolveReviewTab, tabRenderer } from './tabsModel';

const tabs = mockReviewTabs.tabs;
const unbound: ReviewTabEntry = {
  id: 'nope-view',
  title: 'Nope',
  version: '1.0.0',
  source: 'installed',
  bound: false,
  unboundReason: 'analysis `nope` is not registered',
};

describe('resolveReviewTab', () => {
  it('shows the tab whose id is the URL segment, with its renderer', () => {
    const resolution = resolveReviewTab(tabs, 'changes');
    expect(resolution.kind === 'show' && resolution.renderer).toBe('changes');
  });
  it('sends the session analysis URL to its AI review page', () => {
    expect(resolveReviewTab(tabs, 'analysis')).toEqual({ kind: 'moved', href: '/ai-review/session-analysis' });
  });
  it('sends no segment or an unknown one to the first tab', () => {
    expect(resolveReviewTab(tabs, undefined)).toEqual({ kind: 'redirect', to: 'changes' });
    expect(resolveReviewTab(tabs, 'removed-plugin')).toEqual({ kind: 'redirect', to: 'changes' });
  });
  it('keeps the old built-in URLs working', () => {
    expect(resolveReviewTab(tabs, 'structure')).toEqual({ kind: 'redirect', to: 'structure-matrix' });
    expect(resolveReviewTab(tabs, 'graph')).toEqual({ kind: 'redirect', to: 'structure-graph' });
  });
  it('lets an installed view named like an old URL win, and ignores an alias whose target is gone', () => {
    const graph: ReviewTabEntry = { ...tabs[2]!, id: 'graph', source: 'installed' };
    expect(resolveReviewTab([...tabs, graph], 'graph')).toMatchObject({ kind: 'show', tab: graph });
    expect(resolveReviewTab([tabs[0]!], 'structure')).toEqual({ kind: 'redirect', to: 'changes' });
  });
  it('says a built-in tab that left the catalog is switched off, instead of redirecting', () => {
    const without = tabs.filter((tab) => tab.id !== 'structure-graph');
    expect(resolveReviewTab(without, 'structure-graph')).toEqual({ kind: 'off', id: 'structure-graph', first: 'changes' });
    expect(resolveReviewTab(tabs, 'structure-graph')).toMatchObject({ kind: 'show' });
    expect(resolveReviewTab(without, 'never-existed')).toEqual({ kind: 'redirect', to: 'changes' });
  });
  it('never redirects to a tab that cannot render', () => {
    expect(resolveReviewTab([unbound, ...tabs], undefined)).toEqual({ kind: 'redirect', to: 'changes' });
    expect(resolveReviewTab([unbound], undefined)).toEqual({ kind: 'empty' });
  });
  it('explains an unbound tab named in the URL', () => {
    expect(resolveReviewTab([unbound, ...tabs], 'nope-view')).toEqual({
      kind: 'unbound',
      tab: unbound,
      reason: 'analysis `nope` is not registered',
    });
  });
  it('shows nothing when no tab is registered', () => {
    expect(resolveReviewTab([], 'changes')).toEqual({ kind: 'empty' });
  });
});

describe('tabRenderer', () => {
  it('is the renderer of a bound tab and null for an unbound one', () => {
    expect(tabRenderer(tabs[2]!)).toBe('structure-graph');
    expect(tabRenderer(unbound)).toBeNull();
  });
});

describe('pluginErrorLines', () => {
  it('names the manifest file of each refused plugin', () => {
    expect(pluginErrorLines([{ path: '.fluid/plugins/x/plugin.json', message: 'id must not be blank' }])).toEqual([
      '.fluid/plugins/x/plugin.json: id must not be blank',
    ]);
  });
});

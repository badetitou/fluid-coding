import { describe, expect, it } from 'vitest';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { pluginErrorLines, resolveReviewTab } from './tabsModel';

const tabs = mockReviewTabs.tabs;

describe('resolveReviewTab', () => {
  it('shows the tab whose id is the URL segment', () => {
    const resolution = resolveReviewTab(tabs, 'structure');
    expect(resolution.kind === 'show' && resolution.tab.kind).toBe('structure');
  });
  it('shows the structure graph tab and keeps the matrix at /review/structure', () => {
    const graph = resolveReviewTab(tabs, 'structure-graph');
    expect(graph.kind === 'show' && graph.tab.kind).toBe('structure-graph');
    const matrix = resolveReviewTab(tabs, 'structure');
    expect(matrix.kind === 'show' && matrix.tab.kind).toBe('structure');
  });
  it('sends no segment or an unknown one to the first tab', () => {
    expect(resolveReviewTab(tabs, undefined)).toEqual({ kind: 'redirect', to: 'changes' });
    expect(resolveReviewTab(tabs, 'removed-plugin')).toEqual({ kind: 'redirect', to: 'changes' });
  });
  it('shows nothing when no tab is registered', () => {
    expect(resolveReviewTab([], 'changes')).toEqual({ kind: 'empty' });
  });
});

describe('pluginErrorLines', () => {
  it('names the manifest file of each refused plugin', () => {
    expect(pluginErrorLines([{ path: '.fluid/plugins/x/plugin.json', message: 'id must not be blank' }])).toEqual([
      '.fluid/plugins/x/plugin.json: id must not be blank',
    ]);
  });
});

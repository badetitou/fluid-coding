import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { reviewTabCatalogSchema } from './index';

// Shared with the Rust test in `fluid-core` (`plugins/view_tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'review-tabs.json'), 'utf8')) as unknown;
}

describe('review tabs contract', () => {
  it('parses the shared fixture: built-in views first, then installed ones and refusals', () => {
    const parsed = reviewTabCatalogSchema.parse(loadFixture());
    expect(parsed.tabs.map((tab) => tab.id)).toEqual([
      'changes',
      'analysis',
      'structure-matrix',
      'structure-graph',
      'architectural-map',
      'ai-review-findings',
      'my-graph',
      'refstats-report',
      'nope-view',
    ]);
    expect(parsed.tabs[1]).toMatchObject({ renderer: 'session-analysis', source: 'builtin', bound: true });
    expect(parsed.tabs[4]).toMatchObject({ renderer: 'architectural-map', binding: { analysis: 'tags', result: 'map' } });
    expect(parsed.tabs[6]).toMatchObject({
      renderer: 'structure-graph',
      binding: { analysis: 'structure', result: 'graph' },
      source: 'installed',
    });
    expect(parsed.tabs[7]).toMatchObject({
      renderer: 'plugin-result',
      binding: { analysis: 'refstats', result: 'report' },
      source: 'installed',
    });
    expect(parsed.tabs[8]).toMatchObject({ bound: false });
    expect(parsed.tabs[8]?.renderer).toBeUndefined();
    expect(parsed.tabs[8]?.unboundReason).toContain('nope');
    expect(parsed.tabs[5]).toMatchObject({ onDemand: true, binding: { analysis: 'ai-review', result: 'findings' } });
    expect(parsed.errors[0]?.code).toBe('invalidJson');
  });

  it('rejects an unknown renderer and an id that is not a URL segment', () => {
    const tab = { id: 'x', version: '1.0.0', title: 'X', renderer: 'session-analysis', source: 'installed', bound: true };
    expect(reviewTabCatalogSchema.safeParse({ tabs: [tab] }).success).toBe(true);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, renderer: 'structure' }] }).success).toBe(false);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, renderer: 'graph' }] }).success).toBe(false);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, id: '../x' }] }).success).toBe(false);
  });
});

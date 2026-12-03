import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { reviewTabCatalogSchema } from './index';

// Shared with the Rust tests in `fluid-core` (`plugins/review_tab/tests.rs`).
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

function loadFixture(): unknown {
  return JSON.parse(readFileSync(resolve(fixtureDir, 'review-tabs.json'), 'utf8')) as unknown;
}

describe('review tabs contract', () => {
  it('parses the shared fixture: built-ins first, then project plugins and errors', () => {
    const parsed = reviewTabCatalogSchema.parse(loadFixture());
    expect(parsed.tabs.map((tab) => tab.id)).toEqual([
      'changes',
      'structure',
      'structure-graph',
      'analysis',
      'core-structure',
    ]);
    expect(parsed.tabs[1]).toMatchObject({ kind: 'structure', source: 'builtin' });
    expect(parsed.tabs[1]?.capabilities).toContain('model:analysis');
    expect(parsed.tabs[2]).toMatchObject({ kind: 'structure-graph', source: 'builtin' });
    expect(parsed.errors[0]?.code).toBe('missingCapability');
  });

  it('rejects an unknown kind and an id that is not a URL segment', () => {
    const tab = { id: 'x', version: '1.0.0', title: 'X', kind: 'structure', capabilities: [], source: 'project' };
    expect(reviewTabCatalogSchema.safeParse({ tabs: [tab] }).success).toBe(true);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, kind: 'structure-graph' }] }).success).toBe(true);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, kind: 'graph' }] }).success).toBe(false);
    expect(reviewTabCatalogSchema.safeParse({ tabs: [{ ...tab, id: '../x' }] }).success).toBe(false);
  });
});

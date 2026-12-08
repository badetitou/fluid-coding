import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockAnalysisResult } from '../../mock/analysisResults';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { annotationTargets } from './model';

const tab = (id: string, analysis: string, result: string, over: Partial<ReviewTabEntry> = {}): ReviewTabEntry => ({
  id,
  title: id,
  version: '1.0.0',
  source: 'builtin',
  bound: true,
  renderer: 'plugin-result',
  binding: { analysis, result },
  ...over,
});

describe('annotationTargets', () => {
  it('asks the bound plugin-result tabs only', () => {
    const targets = annotationTargets([
      tab('mine', 'refstats', 'notes'),
      tab('m', 'structure', 'matrix', { renderer: 'structure-matrix' }),
      tab('off', 'x', 'y', { bound: false }),
    ]);
    expect(targets).toEqual([{ analysis: 'refstats', result: 'notes' }]);
  });
});

describe('the mock review tabs', () => {
  it('answer the shapes of the analyses they bind', () => {
    const ids = mockReviewTabs.tabs.map((entry) => entry.id);
    expect(ids).toEqual(expect.arrayContaining(['changes', 'structure-matrix', 'ai-review-findings']));
    expect(mockAnalysisResult('/analysis/nope/x')).toBeNull();
  });
});

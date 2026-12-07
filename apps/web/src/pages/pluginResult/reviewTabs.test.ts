import {
  pluginAnnotationsSchema,
  pluginGroupsSchema,
  pluginTableSchema,
  type ReviewTabEntry,
} from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { mockAnalysisResult } from '../../mock/analysisResults';
import { mockReviewTabs } from '../../mock/reviewTabs';
import { annotationTargets, describeData, linkedSummary } from './model';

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
  it('asks the annotation tabs only, not the groups or table built-ins', () => {
    const targets = annotationTargets([
      tab('g', 'change-shape', 'groups'),
      tab('t', 'linked-tests', 'report'),
      tab('b', 'blast-radius', 'annotations'),
      tab('mine', 'refstats', 'notes'),
      tab('m', 'structure', 'matrix', { renderer: 'structure-matrix' }),
      tab('off', 'x', 'y', { bound: false }),
    ]);
    expect(targets).toEqual([
      { analysis: 'blast-radius', result: 'annotations' },
      { analysis: 'refstats', result: 'notes' },
    ]);
  });
});

describe('linkedSummary', () => {
  it('says N of M with the binding wording', () => {
    expect(linkedSummary({ linkedFound: 9, total: 14 })).toBe(
      'Linked tests found for 9 of 14 changed entities; the others are none linked: unknown, not untested.',
    );
    expect(linkedSummary({ linkedFound: 1, total: 1 })).toContain('1 of 1 changed entity;');
  });

  it('is silent for data that is not a linked-tests report', () => {
    expect(linkedSummary(null)).toBeNull();
    expect(linkedSummary({ linkedFound: 5, total: 2 })).toBeNull();
    expect(linkedSummary({ linkedFound: 'x', total: 2 })).toBeNull();
  });
});

describe('the mock review tabs', () => {
  it('bind the three built-in analyses and answer valid shapes', () => {
    const ids = mockReviewTabs.tabs.map((entry) => entry.id);
    expect(ids).toEqual(expect.arrayContaining(['change-shape-groups', 'linked-tests-report', 'blast-radius-annotations']));
    const groups = mockAnalysisResult('/analysis/change-shape/groups');
    expect(pluginGroupsSchema.safeParse(groups?.data).success).toBe(true);
    const table = mockAnalysisResult('/analysis/linked-tests/report');
    expect(pluginTableSchema.safeParse(table?.data).success).toBe(true);
    expect(describeData(table?.data)).toMatchObject({ kind: 'table', totalRows: 14 });
    const notes = mockAnalysisResult('/analysis/blast-radius/annotations');
    expect(pluginAnnotationsSchema.safeParse(notes?.data).success).toBe(true);
    expect(mockAnalysisResult('/analysis/nope/x')).toBeNull();
  });
});

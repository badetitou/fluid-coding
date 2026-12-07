import { describe, expect, it } from 'vitest';
import { notesFor } from '../../components/diff/model';
import { describeData } from './model';
import { describeGroups } from './shapes';
import { mockAnalysisResult } from '../../mock/analysisResults';
import { pluginGroupsSchema } from '@fluid-coding/contracts';

describe('an empty table', () => {
  it('says none found with the scope the plugin gave', () => {
    const display = describeData({ view: 'table', columns: ['a'], rows: [], scope: 'no changed entities' });
    expect(display).toEqual({ kind: 'empty', reason: 'No rows: none found (no changed entities).' });
  });
});

describe('the groups progress line', () => {
  it('writes "1 file" and "1 entity" for a single one', () => {
    const parsed = pluginGroupsSchema.parse(mockAnalysisResult('/analysis/change-shape/groups')?.data);
    const infra = describeGroups(parsed).layers[1];
    expect(infra?.progress?.text).toBe('1 file: 1 changed since viewed; 4 entities: 4 changed since viewed');
  });
});

describe('annotation paths', () => {
  it('match the diff by the one path form of the Model, nested directories included', () => {
    const path = 'apps/web/src/pages/x.ts';
    const answer = {
      view: 'annotations' as const,
      scope: 's',
      shown: 1,
      total: 1,
      annotations: [{ id: 'a', path, side: 'new' as const, line: 3, kind: 'chip' as const, label: 'l', confidence: 'exact' as const, approximate: false, source: 't' }],
    };
    expect(notesFor(path, [answer]).chips).toHaveLength(1);
    expect(notesFor(`app/${path}`, [answer]).any).toBe(false);
  });
});

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { modelAnalysisResponseSchema } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  analysisSummary,
  baselineLabel,
  cycleViews,
  deltaViews,
  entityLabel,
  selfCallViews,
  keyFile,
  summaryLine,
  topDegrees,
  unusedByFile,
} from './modelAnalysis';

const fixture = modelAnalysisResponseSchema.parse(
  JSON.parse(
    readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../fixtures/contracts/model-analysis.json'), 'utf8'),
  ),
);

describe('modelAnalysis helpers', () => {
  it('labels entities and files from keys', () => {
    expect(entityLabel('app::src/Loop.java#Loop#ping')).toBe('ping');
    expect(entityLabel('plain')).toBe('plain');
    expect(keyFile('app::src/Loop.java#Loop#ping')).toBe('src/Loop.java');
    expect(keyFile('src/a.ts#A')).toBe('src/a.ts');
  });

  it('turns the shared fixture cycles into views without reordering', () => {
    const [cycle] = cycleViews(fixture);
    expect(cycle?.size).toBe(2);
    expect(cycle?.members.map((member) => member.label)).toEqual(['ping', 'pong']);
  });

  it('summarizes server counts as given', () => {
    const summary = analysisSummary(fixture);
    expect(summary).toMatchObject({ cycles: 1, cyclicEntities: 2, selfCalls: 1, unused: 1, unusedShown: 1 });
    expect(summaryLine(summary)).toBe('1 cycle · 1 isolated · 5 entities · 3 relations');
  });

  it('lists self-calls apart from cycles', () => {
    expect(selfCallViews(fixture)).toEqual([
      { key: 'app::src/Loop.java#Loop#spin', label: 'spin', file: 'src/Loop.java' },
    ]);
  });

  it('formats signed counters without recomputing the delta', () => {
    const views = deltaViews(fixture.delta);
    expect(views.map((row) => `${row.label}:${row.value}`)).toEqual([
      'cycles:+1',
      'cyclic entities:+2',
      'self calls:+1',
      'isolated:+1',
      'entities:+1',
      'relations:+1',
    ]);
    expect(views[0]?.tone).toBe('danger');
    expect(deltaViews(null)).toEqual([]);
    const mixed = deltaViews({ ...fixture.delta!, cycles: -2, isolated: 0 });
    expect(mixed.filter((row) => ['cycles', 'isolated'].includes(row.label))).toMatchObject([
      { label: 'cycles', value: '-2', tone: 'good' },
      { label: 'isolated', value: '0', tone: 'muted' },
    ]);
  });

  it('names the comparison baseline honestly', () => {
    expect(baselineLabel(fixture.baseline)).toBe('vs HEAD');
    expect(baselineLabel({ source: 'review', ref: 'develop', note: null })).toBe('vs develop (PR)');
    expect(baselineLabel({ source: 'none', ref: null, note: 'no git' })).toBe('no baseline');
  });

  it('keeps the server ranking when cutting degrees and groups unused by file', () => {
    expect(topDegrees(fixture.degrees, 1).map((row) => row.name)).toEqual(['ping']);
    expect(topDegrees(fixture.degrees, -3)).toEqual([]);
    expect(unusedByFile(fixture.unused)).toEqual([
      { file: 'app/src/Loop.java', rows: fixture.unused },
    ]);
  });
});

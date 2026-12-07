import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { ReviewTabEntry } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import {
  buildTree,
  capNote,
  cellText,
  cellTitle,
  clip,
  formatNumber,
  hiddenIsApprox,
  describeData,
  hiddenCount,
  plural,
  problemLine,
  problemOf,
  resultPath,
  targetOf,
} from './model';

// The shared fixture of the display shapes (the Rust test checks the kernel passes each case through).
const fixture = JSON.parse(
  readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), '../../../../../fixtures/contracts/plugin-result-views.json'), 'utf8'),
) as { limits: Record<string, number>; cases: { name: string; shape: string; data: unknown }[] };

describe('describeData on the shared fixture', () => {
  it('draws each case as the shape the fixture names, empty ones aside', () => {
    for (const { name, shape, data } of fixture.cases) {
      const display = describeData(data);
      const empty = ['empty metrics', 'empty table', 'scalar', 'no data'].includes(name);
      // The review shapes (groups, annotations, findings) are read by shapes.ts; describeData sees a tree.
      if (name === 'scalar' || ['groups', 'annotations', 'findings'].includes(shape)) expect(display.kind, name).toBe('tree');
      else if (empty) expect(display.kind, name).toBe('empty');
      else expect(display.kind, name).toBe(shape);
    }
  });

  it('keeps metric values, units and number formatting', () => {
    const display = describeData(fixture.cases[0]?.data);
    expect(display).toMatchObject({ kind: 'metrics', total: 4 });
    if (display.kind !== 'metrics') return;
    expect(display.items[0]).toEqual({ label: 'Entities', value: '1,240', unit: undefined });
    expect(display.items[2]).toEqual({ label: 'Build time', value: '4.2', unit: 's' });
    expect(display.items[3]?.value).toBe('main');
  });
});

describe('describeData bounds', () => {
  it('caps metric items and says how many there were', () => {
    const items = Array.from({ length: 250 }, (_, index) => ({ label: `m${index}`, value: index }));
    const display = describeData({ view: 'metrics', items });
    expect(display).toMatchObject({ kind: 'metrics', total: 250 });
    expect(display.kind === 'metrics' && display.items.length).toBe(fixture.limits['metricItems']);
  });

  it('caps table rows and columns', () => {
    const columns = Array.from({ length: 45 }, (_, index) => `c${index}`);
    const rows = Array.from({ length: 6000 }, (_, row) => columns.map((_, column) => row + column));
    const display = describeData({ view: 'table', columns, rows });
    if (display.kind !== 'table') throw new Error('a table');
    expect(display.rows).toHaveLength(fixture.limits['tableRows'] ?? 0);
    expect(display.columns).toHaveLength(fixture.limits['tableColumns'] ?? 0);
    expect(display.rows[0]).toHaveLength(fixture.limits['tableColumns'] ?? 0);
    expect(display.totalRows).toBe(6000);
    expect(display.totalColumns).toBe(45);
  });

  it('reads N of M from a table that carries its own total', () => {
    const base = { view: 'table', columns: ['a'], rows: [['x'], ['y']] };
    const cut = describeData({ ...base, shown: 2, total: 9 });
    if (cut.kind !== 'table') throw new Error('a table');
    expect(cut.totalRows).toBe(9);
    for (const total of [1, 2.5, 'many', -3]) {
      const odd = describeData({ ...base, total });
      if (odd.kind !== 'table') throw new Error('a table');
      expect(odd.totalRows).toBe(2);
    }
  });

  it('cuts long labels, values and cells', () => {
    const long = 'x'.repeat(5000);
    const metrics = describeData({ view: 'metrics', items: [{ label: long, value: long, unit: long }] });
    if (metrics.kind !== 'metrics') throw new Error('metrics');
    expect(metrics.items[0]?.label.length).toBeLessThanOrEqual(121);
    expect(metrics.items[0]?.value.length).toBeLessThanOrEqual(121);
    expect(metrics.items[0]?.unit?.length).toBeLessThanOrEqual(21);
    expect(cellText(long).length).toBeLessThanOrEqual(201);
  });

  it('never splits a surrogate pair when it cuts', () => {
    const cut = clip('a😀b', 2);
    expect(cut).toEqual({ text: 'a…', clipped: true });
    expect(clip('short', 10)).toEqual({ text: 'short', clipped: false });
  });
});

describe('buildTree', () => {
  it('describes containers and scalars', () => {
    const tree = buildTree({ name: 'x', list: [1, true, null], nested: { a: 1 } });
    expect(tree).toMatchObject({ kind: 'object', text: '3 keys', hidden: 0 });
    expect(tree.children.map((child) => [child.key, child.kind, child.text])).toEqual([
      ['name', 'string', '"x"'],
      ['list', 'array', '3 items'],
      ['nested', 'object', '1 key'],
    ]);
    expect(tree.children[1]?.children.map((child) => child.kind)).toEqual(['number', 'boolean', 'null']);
  });

  it('stops at the depth and counts what is below', () => {
    const deep = { a: { b: { c: { d: 1 } } } };
    const tree = buildTree(deep, { depth: 2, entries: 100 });
    const b = tree.children[0]?.children[0];
    expect(b).toMatchObject({ key: 'b', kind: 'object', children: [], hidden: 1 });
    expect(hiddenCount(tree)).toBe(1);
  });

  it('stops at the entry budget and counts the rest', () => {
    const wide = Array.from({ length: 1000 }, (_, index) => index);
    const tree = buildTree(wide, { depth: 6, entries: 50 });
    expect(tree.children).toHaveLength(49);
    expect(tree.hidden).toBe(951);
    expect(hiddenCount(tree)).toBe(951);
  });

  it('holds a hostile answer to the documented bounds', () => {
    const wide = Object.fromEntries(Array.from({ length: 5000 }, (_, index) => [`k${index}`, { v: ['x'.repeat(1000)] }]));
    const count = (tree: ReturnType<typeof buildTree>): number => 1 + tree.children.reduce((sum, child) => sum + count(child), 0);
    const tree = buildTree(wide);
    expect(count(tree)).toBeLessThanOrEqual(fixture.limits['treeEntries'] ?? 0);
  });

  it('cuts a long string and flags it', () => {
    const tree = buildTree({ s: 'y'.repeat(2000) });
    expect(tree.children[0]?.clipped).toBe(true);
    expect(tree.children[0]?.text.length).toBeLessThan(310);
  });

  it('builds a lone scalar', () => {
    expect(buildTree(42)).toMatchObject({ kind: 'number', text: '42', children: [] });
  });
});

describe('hostile sizes', () => {
  it('clips tree keys and keeps a bounded title only when it cut', () => {
    const tree = buildTree({ ['k'.repeat(1_000_000)]: 1, short: 2 });
    const [long, short] = tree.children;
    expect(long?.key.length).toBeLessThanOrEqual(201);
    expect(long?.title?.length).toBeLessThanOrEqual(1001);
    expect(short).toMatchObject({ key: 'short', title: undefined });
  });

  it('clips the tooltip of a table cell', () => {
    expect(cellTitle('x'.repeat(5_000_000))?.length).toBeLessThanOrEqual(1001);
    expect(cellTitle('ok')).toBe('ok');
    expect(cellTitle(3)).toBeUndefined();
  });

  it('builds a tree of a huge object without walking all of it into entries', () => {
    const wide: Record<string, { v: number }> = {};
    for (let index = 0; index < 1_000_000; index += 1) wide[`k${index}`] = { v: index };
    const { proxy, reads } = countingReads(wide);
    const start = performance.now();
    const tree = buildTree(proxy);
    const elapsed = performance.now() - start;
    expect(tree.children.length).toBeGreaterThan(0);
    expect(tree.approx).toBe(true);
    expect(tree.text).toBe('1,199+ keys');
    // The bound that matters: only the drawn entries are read, not the million values.
    expect(reads()).toBeLessThan(2_000);
    // A loose wall-clock ceiling catches a cliff without failing on a slow CI runner.
    expect(elapsed).toBeLessThan(5_000);
  });

  it('describes a huge free-data object without running a schema over it', () => {
    const wide: Record<string, number> = {};
    for (let index = 0; index < 1_000_000; index += 1) wide[`k${index}`] = index;
    const { proxy, reads } = countingReads(wide);
    const start = performance.now();
    const display = describeData(proxy);
    expect(display.kind).toBe('tree');
    expect(reads()).toBeLessThan(2_000);
    expect(performance.now() - start).toBeLessThan(5_000);
  });

  it('draws a huge array from its first entries only', () => {
    const tree = buildTree(Array.from({ length: 1_000_000 }, (_, index) => index));
    expect(tree.children).toHaveLength(199);
    expect(tree.hidden).toBe(1_000_000 - 199);
    expect(tree.approx).toBe(false);
    expect(hiddenIsApprox(tree)).toBe(false);
  });

  it('reads an empty container from the tree and not from its keys', () => {
    expect(describeData({}).kind).toBe('empty');
    expect(describeData([]).kind).toBe('empty');
    expect(describeData({ a: 1 }).kind).toBe('tree');
    expect(describeData(0).kind).toBe('tree');
  });
});

describe('formatNumber', () => {
  it('shows -0 as 0 and groups ordinary numbers', () => {
    expect(formatNumber(-0)).toBe('0');
    expect(formatNumber(0)).toBe('0');
    expect(formatNumber(1234567.891)).toBe('1,234,567.891');
    expect(formatNumber(-42)).toBe('-42');
  });

  it('uses exponent notation from 1e15 instead of hundreds of digits', () => {
    expect(formatNumber(1e308)).toBe('1e+308');
    expect(formatNumber(-1.5e20)).toBe('-1.5e+20');
    expect(formatNumber(123456789012345)).toBe('123,456,789,012,345');
    expect(formatNumber(1e15)).toBe('1e+15');
    expect(formatNumber(Number.POSITIVE_INFINITY)).toBe('Infinity');
    expect(formatNumber(1e308).length).toBeLessThan(12);
  });
});

describe('problems and notes', () => {
  it('reads the code and message of a failed answer', () => {
    expect(problemOf({ code: 'no_project', message: 'no project is open' })).toEqual({ code: 'no_project', message: 'no project is open' });
    expect(problemOf({ message: 'only text' })).toEqual({ code: '', message: 'only text' });
    expect(problemOf({ code: 'x' })).toBeUndefined();
    expect(problemOf(null)).toBeUndefined();
    expect(problemOf(['message'])).toBeUndefined();
    expect(problemOf({ message: '  ' })).toBeUndefined();
  });

  it('formats a problem line with a fallback', () => {
    expect(problemLine({ code: 'c', message: 'm' }, 'none')).toBe('c: m');
    expect(problemLine({ code: '', message: 'm' }, 'none')).toBe('m');
    expect(problemLine(undefined, 'none')).toBe('none');
  });

  it('notes only what was left out', () => {
    expect(capNote(5000, 12000, 'row')).toBe('Showing the first 5,000 of 12,000 rows.');
    expect(capNote(3, 3, 'row')).toBeNull();
    expect(plural(1, 'row')).toBe('1 row');
  });
});

describe('binding', () => {
  const tab = (binding: ReviewTabEntry['binding']): ReviewTabEntry => ({
    id: 't',
    title: 'T',
    version: '1.0.0',
    source: 'installed',
    bound: true,
    renderer: 'plugin-result',
    ...(binding ? { binding } : {}),
  });

  it('reads the analysis result a tab is bound to', () => {
    expect(targetOf(tab({ analysis: 'refstats', result: 'report' }))).toEqual({ analysis: 'refstats', result: 'report' });
    expect(targetOf(tab({ source: 'diff' }))).toBeNull();
    expect(targetOf(tab(undefined))).toBeNull();
  });

  it('escapes each segment of the request path', () => {
    expect(resultPath({ analysis: 'a b', result: 'r/1' })).toBe('/analysis/a%20b/r%2F1');
  });
});

/** Wraps an object so a test can count how many of its values were read. */
function countingReads<T extends object>(target: T): { proxy: T; reads: () => number } {
  let count = 0;
  const proxy = new Proxy(target, {
    get(object, key, receiver) {
      count += 1;
      return Reflect.get(object, key, receiver) as unknown;
    },
  });
  return { proxy, reads: () => count };
}

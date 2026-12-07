import type { PluginAnnotations } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import type { DiffLine } from '../../mock/data';
import { buildRows, focusFromSearch, noteRowIndices, notesFor, offsetsOf, rowOfLine, windowOf, type Anno } from './model';

const lines: DiffLine[] = Array.from({ length: 10 }, (_, i) => ({ kind: 'ctx', old: i + 1, new: i + 1, text: `l${i + 1}` }));
const base = { path: 'a.ts', side: 'new', approximate: false, source: 't' } as const;
const fold = (over: Partial<Anno> = {}): Anno => ({ ...base, id: 'f', kind: 'fold', line: 2, endLine: 8, label: 'Rename', foldReason: 'rename', confidence: 'exact', ...over });
const chip = (line: number, id = `c${line}`): Anno => ({ ...base, id, kind: 'chip', line, label: 'chip', confidence: 'exact' });
const answer = (annotations: Anno[], total = annotations.length): PluginAnnotations => ({ view: 'annotations', scope: 'scope', annotations, shown: annotations.length, total });
const open = new Set<string>();

describe('notesFor', () => {
  it('keeps the annotations of the file and splits chips from folds', () => {
    const notes = notesFor('a.ts', [answer([chip(3), fold(), { ...chip(1), path: 'b.ts', id: 'other' }])]);
    expect(notes.chips.map((c) => c.id)).toEqual(['c3']);
    expect(notes.folds).toHaveLength(1);
    expect(notes.any).toBe(true);
    expect(notes.note).toBeNull();
  });

  it('cuts at 200 per file and says N of M', () => {
    const many = Array.from({ length: 230 }, (_, i) => chip(i + 1));
    const notes = notesFor('a.ts', [answer(many)]);
    expect(notes.chips).toHaveLength(200);
    expect(notes.note).toBe('Showing 200 of 230 annotations for this file.');
  });

  it('reports a plugin that sent fewer than its total', () => {
    expect(notesFor('a.ts', [answer([chip(1)], 40)]).note).toBe('Showing 1 of 40 annotations; the plugin cut the rest, so this file may have more.');
  });

  it('reports no annotation for a file with none', () => {
    const notes = notesFor('z.ts', [answer([chip(1)])]);
    expect(notes.any).toBe(false);
    expect(notes.scope).toBe('scope');
  });
});

describe('buildRows', () => {
  const rowsOf = (anns: Anno[], opts: Parameters<typeof buildRows>[2] = { opened: open }) => buildRows(lines, notesFor('a.ts', [answer(anns)]), opts);

  it('collapses an exact fold into one row that counts the hidden lines', () => {
    const rows = rowsOf([fold()]);
    expect(rows.map((r) => r.kind)).toEqual(['line', 'fold', 'line', 'line']);
    expect(rows[1]).toMatchObject({ kind: 'fold', hidden: 7, open: false });
  });

  it('shows the lines of an opened fold under its header', () => {
    const rows = rowsOf([fold()], { opened: new Set(['fold:f:1']) });
    expect(rows).toHaveLength(1 + 1 + 7 + 2);
    expect(rows[1]).toMatchObject({ kind: 'fold', open: true });
  });

  it('never hides a line with a chip: the fold splits around it', () => {
    const rows = rowsOf([fold(), chip(5)]);
    const shown = rows.filter((r) => r.kind === 'line').map((r) => (r.kind === 'line' ? r.line.new : 0));
    expect(shown).toContain(5);
    expect(rows.filter((r) => r.kind === 'fold').map((r) => (r.kind === 'fold' ? r.hidden : 0))).toEqual([3, 3]);
  });

  it('never hides a line with a changed-since-viewed marker', () => {
    const rows = rowsOf([fold()], { opened: open, markedNew: new Set([4]) });
    expect(rows.some((r) => r.kind === 'line' && r.line.new === 4)).toBe(true);
  });

  it('hides nothing when the whole file changed since it was viewed', () => {
    expect(rowsOf([fold()], { opened: open, protectAll: true }).filter((r) => r.kind === 'fold')).toHaveLength(0);
  });

  it('draws a fold the plugin is not sure of open, once, without hiding', () => {
    const rows = rowsOf([fold({ confidence: 'likely', approximate: true })]);
    expect(rows.filter((r) => r.kind === 'fold')).toEqual([expect.objectContaining({ locked: true, open: true, hidden: 0 })]);
    expect(rows.filter((r) => r.kind === 'line')).toHaveLength(10);
  });

  it('adds the detail row of an opened chip right after its line', () => {
    const rows = rowsOf([chip(3)], { opened: new Set(['c3']) });
    const at = rows.findIndex((r) => r.kind === 'detail');
    expect(rows[at - 1]).toMatchObject({ kind: 'line', line: { new: 3 } });
  });

  it('matches old-side anchors on the old line number', () => {
    const del: DiffLine[] = [{ kind: 'del', old: 7, text: 'gone' }];
    const rows = buildRows(del, notesFor('a.ts', [answer([{ ...chip(7), side: 'old' }])]), { opened: open });
    expect(rows[0]).toMatchObject({ kind: 'line', chips: [expect.objectContaining({ id: 'c7' })] });
  });

  it('lists the rows to jump between', () => {
    expect(noteRowIndices(rowsOf([fold(), chip(5)]))).toEqual([1, 2, 3]);
  });
});

describe('window', () => {
  const keys = Array.from({ length: 5000 }, (_, i) => `r${i}`);

  it('sums measured heights and estimates the rest', () => {
    const offsets = offsetsOf(['a', 'b', 'c'], new Map([['b', 40]]), 20);
    expect(Array.from(offsets)).toEqual([0, 20, 60, 80]);
  });

  it('keeps about a screen of rows of 5,000 in the window', () => {
    const offsets = offsetsOf(keys, new Map(), 22);
    const [first, last] = windowOf(offsets, 22 * 2000, 640, 12);
    expect(first).toBe(2000 - 12);
    expect(last - first).toBeLessThan(80);
    expect(windowOf(offsets, 0, 640, 12)[0]).toBe(0);
    expect(windowOf(offsets, 22 * 5000, 640, 12)[1]).toBe(5000);
  });

  it('gives an empty window for no rows', () => {
    expect(windowOf(offsetsOf([], new Map(), 22), 0, 640, 12)).toEqual([0, 0]);
  });
});

describe('a link into the diff', () => {
  it('finds the row of a line on either side, and none outside the diff', () => {
    const rows = buildRows(lines, notesFor('a.ts', []), { opened: open });
    expect(rowOfLine(rows, 'new', 4)).toBe(3);
    expect(rowOfLine(rows, 'old', 10)).toBe(9);
    expect(rowOfLine(rows, 'new', 99)).toBe(-1);
  });

  it('keeps the asked line out of a fold', () => {
    const notes = notesFor('a.ts', [answer([fold()])]);
    const hidden = buildRows(lines, notes, { opened: open });
    expect(rowOfLine(hidden, 'new', 5)).toBe(-1);
    const shown = buildRows(lines, notes, { opened: open, markedNew: new Set([5]) });
    expect(rowOfLine(shown, 'new', 5)).toBeGreaterThanOrEqual(0);
  });

  it('reads file, line and side from the URL, and refuses anything else', () => {
    expect(focusFromSearch(new URLSearchParams('file=src/a.ts&line=31&side=old'), 'k')).toEqual({ path: 'src/a.ts', line: 31, side: 'old', nonce: 'k' });
    expect(focusFromSearch(new URLSearchParams('file=a&line=3'), 'k')?.side).toBe('new');
    expect(focusFromSearch(new URLSearchParams('file=a&line=0'), 'k')).toBeNull();
    expect(focusFromSearch(new URLSearchParams('file=a&line=x'), 'k')).toBeNull();
    expect(focusFromSearch(new URLSearchParams('line=3'), 'k')).toBeNull();
  });
});

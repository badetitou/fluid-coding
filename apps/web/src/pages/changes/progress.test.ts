import { describe, expect, it } from 'vitest';
import type { FileTreeNode } from '../../mock/data';
import {
  expandedFor,
  folderProgress,
  isShortcutBlocked,
  nextUnviewedPath,
  progressCounts,
  toggleOp,
  type ProgressMap,
  type ProgressStatus,
} from './model';

const map = (entries: Record<string, ProgressStatus>): ProgressMap => new Map(Object.entries(entries));
const paths = ['a', 'b', 'c', 'd'];

describe('progressCounts', () => {
  it('counts missing marks as unviewed and sums done', () => {
    const counts = progressCounts(paths, map({ a: 'viewed', b: 'skimmed', c: 'changed' }));
    expect(counts).toEqual({ total: 4, unviewed: 1, viewed: 1, skimmed: 1, changed: 1, done: 2 });
  });

  it('handles an empty change set', () => {
    expect(progressCounts([], map({})).total).toBe(0);
  });
});

describe('nextUnviewedPath', () => {
  it('moves forward, treats changed as needing a look, and wraps', () => {
    const marks = map({ a: 'viewed', c: 'viewed' });
    expect(nextUnviewedPath(paths, marks, 'a')).toBe('b');
    expect(nextUnviewedPath(paths, marks, 'b')).toBe('d');
    expect(nextUnviewedPath(paths, marks, 'd')).toBe('b');
    expect(nextUnviewedPath(paths, map({ a: 'viewed', b: 'viewed', c: 'changed', d: 'viewed' }), 'a')).toBe('c');
  });

  it('returns null when everything is viewed or skimmed, or there are no files', () => {
    expect(nextUnviewedPath(paths, map({ a: 'viewed', b: 'viewed', c: 'skimmed', d: 'viewed' }), 'a')).toBeNull();
    expect(nextUnviewedPath([], map({}), '')).toBeNull();
  });

  it('starts from the first file when the current path is unknown', () => {
    expect(nextUnviewedPath(paths, map({}), 'missing')).toBe('a');
  });
});

describe('toggleOp', () => {
  it('clears a done file and marks anything else viewed', () => {
    expect(toggleOp('a', 'viewed')).toEqual({ op: 'clear', path: 'a' });
    expect(toggleOp('a', 'skimmed')).toEqual({ op: 'clear', path: 'a' });
    expect(toggleOp('a', 'unviewed')).toEqual({ op: 'mark', path: 'a', kind: 'viewed' });
    expect(toggleOp('a', 'changed')).toEqual({ op: 'mark', path: 'a', kind: 'viewed' });
  });
});

describe('folderProgress', () => {
  const leaf = (path: string): FileTreeNode => ({ path, label: path, kind: 'file', additions: 0, deletions: 0, files: 1, children: [] });
  it('rolls leaves up through nested folders', () => {
    const tree: FileTreeNode = {
      path: 'src', label: 'src/', kind: 'folder', additions: 0, deletions: 0, files: 3,
      children: [leaf('src/a'), { path: 'src/x', label: 'x/', kind: 'folder', additions: 0, deletions: 0, files: 2, children: [leaf('src/x/b'), leaf('src/x/c')] }],
    };
    expect(folderProgress(tree, map({ 'src/a': 'viewed', 'src/x/b': 'skimmed', 'src/x/c': 'changed' }))).toEqual({ done: 2, total: 3 });
  });
});

describe('expandedFor', () => {
  it('opens only the collapsed folders above the path', () => {
    const collapsed = new Set(['src', 'src/deep', 'other']);
    expect([...expandedFor(collapsed, 'src/deep/file.ts')]).toEqual(['other']);
  });

  it('keeps the same set when nothing hides the path, and does not match a sibling prefix', () => {
    const collapsed = new Set(['src']);
    expect(expandedFor(collapsed, 'srcs/file.ts')).toBe(collapsed);
  });
});

describe('isShortcutBlocked', () => {
  const key = (target: unknown, extra: Partial<{ metaKey: boolean; ctrlKey: boolean; altKey: boolean }> = {}) =>
    isShortcutBlocked({ target, metaKey: false, ctrlKey: false, altKey: false, ...extra });
  it('lets plain keys through and blocks fields and chords', () => {
    expect(key({ tagName: 'BUTTON' })).toBe(false);
    expect(key({ tagName: 'INPUT', type: 'checkbox' })).toBe(false);
    expect(key({ tagName: 'INPUT', type: 'text' })).toBe(true);
    expect(key({ tagName: 'TEXTAREA' })).toBe(true);
    expect(key({ tagName: 'DIV', isContentEditable: true })).toBe(true);
    expect(key({ tagName: 'BODY' }, { metaKey: true })).toBe(true);
    expect(key(null)).toBe(false);
  });
});

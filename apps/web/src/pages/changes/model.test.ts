import { describe, expect, it } from 'vitest';
import type { FileTreeNode } from '../../mock/data';
import {
  changesHref,
  reviewBranchFromSearch,
  toggledFolder,
  treeFocusAfterKey,
  visibleTreeRows,
} from './model';

const file = (path: string, label = path): FileTreeNode => ({
  path,
  label,
  kind: 'file',
  status: 'modified',
  additions: 1,
  deletions: 0,
  files: 1,
  children: [],
});

const folder = (path: string, label: string, children: FileTreeNode[]): FileTreeNode => ({
  path,
  label,
  kind: 'folder',
  additions: children.length,
  deletions: 0,
  files: children.length,
  children,
});

describe('changes view model', () => {
  it('flattens a collapsed folder chain to the rows that matter', () => {
    const tree = [
      folder('src/a/b', 'src/a/b/', [file('src/a/b/one.ts', 'one.ts'), file('src/a/b/two.ts', 'two.ts')]),
    ];
    const rows = visibleTreeRows(tree, new Set());
    expect(rows.map((row) => [row.node.label, row.depth])).toEqual([
      ['src/a/b/', 0],
      ['one.ts', 1],
      ['two.ts', 1],
    ]);
    expect(rows[0]?.hasChildren).toBe(true);
    expect(rows[1]?.hasChildren).toBe(false);
  });

  it('skips the children of collapsed folders and restores them on toggle', () => {
    const tree = [folder('src', 'src/', [file('src/a.ts', 'a.ts')])];
    const collapsed = toggledFolder(new Set(), 'src');
    expect(collapsed.has('src')).toBe(true);
    expect(visibleTreeRows(tree, collapsed).map((row) => row.node.label)).toEqual(['src/']);
    expect(visibleTreeRows(tree, toggledFolder(collapsed, 'src')).map((row) => row.node.label)).toEqual([
      'src/',
      'a.ts',
    ]);
  });

  it('navigates rows with arrows and expands or collapses a folder in place', () => {
    const tree = [folder('src', 'src/', [file('src/a.ts', 'a.ts'), file('src/b.ts', 'b.ts')])];
    const collapsed = new Set<string>();
    const rows = visibleTreeRows(tree, collapsed);
    expect(treeFocusAfterKey(rows, 'src', 'ArrowDown', collapsed)).toEqual({ path: 'src/a.ts' });
    expect(treeFocusAfterKey(rows, 'src/a.ts', 'ArrowDown', collapsed)).toEqual({ path: 'src/b.ts' });
    expect(treeFocusAfterKey(rows, 'src/a.ts', 'ArrowLeft', collapsed)).toEqual({ path: 'src' });
    expect(treeFocusAfterKey(rows, 'src', 'ArrowRight', collapsed)).toEqual({ path: 'src/a.ts' });
    expect(treeFocusAfterKey(rows, 'src', 'ArrowLeft', collapsed)).toEqual({
      path: 'src',
      toggle: 'src',
    });
    expect(treeFocusAfterKey(rows, 'src', 'ArrowRight', new Set(['src']))).toEqual({
      path: 'src',
      toggle: 'src',
    });
    expect(treeFocusAfterKey(rows, 'src', 'ArrowUp', collapsed)).toBeNull();
  });

  it('keeps an empty tree and a long path honest', () => {
    expect(visibleTreeRows([], new Set())).toEqual([]);
    const deep = 'repo/apps/web/src/features/deep/nested/very/long/file.ts';
    const rows = visibleTreeRows([folder('repo/apps/web/src/features/deep/nested/very/long', 'repo/apps/web/src/features/deep/nested/very/long/', [file(deep, 'file.ts')])], new Set());
    expect(rows[0]?.node.path.length).toBeGreaterThan(40);
    expect(rows[1]?.node.path).toBe(deep);
  });
});

describe('review target in the changes URL', () => {
  it('reads the branch from the review param, decoded', () => {
    expect(reviewBranchFromSearch('?review=feat%2Fa%20b')).toBe('feat/a b');
  });

  it('returns null without a usable review param', () => {
    expect(reviewBranchFromSearch('')).toBeNull();
    expect(reviewBranchFromSearch('?review=')).toBeNull();
    expect(reviewBranchFromSearch('?review=%20%20')).toBeNull();
    expect(reviewBranchFromSearch('?patch=p-1')).toBeNull();
  });

  it('builds an encoded link that round-trips through the parser', () => {
    const href = changesHref('feat/a b');
    expect(href).toBe('/changes?review=feat%2Fa%20b');
    expect(reviewBranchFromSearch(href.slice('/changes'.length))).toBe('feat/a b');
  });

  it('links to the bare changes page without a branch', () => {
    expect(changesHref(null)).toBe('/changes');
  });
});

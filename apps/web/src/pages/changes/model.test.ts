import { describe, expect, it } from 'vitest';
import type { FileTreeNode } from '../../mock/data';
import { toggledFolder, visibleTreeRows } from './model';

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

  it('keeps an empty tree and a long path honest', () => {
    expect(visibleTreeRows([], new Set())).toEqual([]);
    const deep = 'repo/apps/web/src/features/deep/nested/very/long/file.ts';
    const rows = visibleTreeRows([folder('repo/apps/web/src/features/deep/nested/very/long', 'repo/apps/web/src/features/deep/nested/very/long/', [file(deep, 'file.ts')])], new Set());
    expect(rows[0]?.node.path.length).toBeGreaterThan(40);
    expect(rows[1]?.node.path).toBe(deep);
  });
});

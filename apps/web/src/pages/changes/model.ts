import type { ChangesViewMode } from '@fluid-coding/contracts';
import type { FileChange, FileTreeNode } from '../../mock/data';

export type { ChangesViewMode };

export const statusLetter: Record<FileChange['status'], string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
};

export interface TreeRow {
  node: FileTreeNode;
  depth: number;
  hasChildren: boolean;
  collapsed: boolean;
}

export type TreeArrowKey = 'ArrowDown' | 'ArrowUp' | 'ArrowRight' | 'ArrowLeft';

export interface TreeFocusMove {
  path: string;
  toggle?: string;
}

/** Keyboard navigation over the visible rows. Pure: no DOM, no React, no state mutation. */
export function treeFocusAfterKey(
  rows: readonly TreeRow[],
  currentPath: string,
  key: TreeArrowKey,
  collapsed: ReadonlySet<string>,
): TreeFocusMove | null {
  const index = rows.findIndex((row) => row.node.path === currentPath);
  if (index < 0) return null;
  const row = rows[index];
  if (!row) return null;
  if (key === 'ArrowDown' || key === 'ArrowUp') {
    const next = rows[index + (key === 'ArrowDown' ? 1 : -1)];
    return next ? { path: next.node.path } : null;
  }
  if (key === 'ArrowRight' && row.hasChildren && collapsed.has(row.node.path)) {
    return { path: row.node.path, toggle: row.node.path };
  }
  if (key === 'ArrowLeft' && row.hasChildren && !collapsed.has(row.node.path)) {
    return { path: row.node.path, toggle: row.node.path };
  }
  if (key === 'ArrowRight') {
    const child = rows[index + 1];
    return child && child.depth > row.depth ? { path: child.node.path } : null;
  }
  for (let cursor = index - 1; cursor >= 0; cursor -= 1) {
    const parent = rows[cursor];
    if (parent && parent.depth < row.depth) return { path: parent.node.path };
  }
  return null;
}

/** Collapsed folder paths are a view detail; the shaped tree itself stays untouched. */
export function toggledFolder(collapsed: ReadonlySet<string>, path: string): Set<string> {
  const next = new Set(collapsed);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}

/**
 * Flattens the Rust-shaped tree to the rows the panel renders. Children of a collapsed folder are
 * skipped, so long collapsed chains cost no rows and React never reshapes the tree.
 */
export function visibleTreeRows(
  nodes: readonly FileTreeNode[],
  collapsed: ReadonlySet<string>,
): TreeRow[] {
  const rows: TreeRow[] = [];
  const visit = (items: readonly FileTreeNode[], depth: number): void => {
    for (const node of items) {
      const hasChildren = node.children.length > 0;
      const isCollapsed = collapsed.has(node.path);
      rows.push({ node, depth, hasChildren, collapsed: isCollapsed });
      if (hasChildren && !isCollapsed) visit(node.children, depth + 1);
    }
  };
  visit(nodes, 0);
  return rows;
}

/** The review target named in the URL (`?review=<branch>`), or null when the page shows the current target. */
export function reviewBranchFromSearch(search: string): string | null {
  const branch = new URLSearchParams(search).get('review')?.trim();
  return branch ? branch : null;
}

/** Link to the changes page for a branch; without a branch it opens the current review target. */
export function changesHref(branch: string | null): string {
  return branch ? `/changes?review=${encodeURIComponent(branch)}` : '/changes';
}

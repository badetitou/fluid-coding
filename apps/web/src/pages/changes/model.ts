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

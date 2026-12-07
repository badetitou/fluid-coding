import type { FileChange, FileTreeNode } from '../../mock/data';

export const statusLetter: Record<FileChange['status'], string> = {
  added: 'A',
  modified: 'M',
  deleted: 'D',
};

interface TreeRow {
  node: FileTreeNode;
  depth: number;
  hasChildren: boolean;
  collapsed: boolean;
}

type TreeArrowKey = 'ArrowDown' | 'ArrowUp' | 'ArrowRight' | 'ArrowLeft';

interface TreeFocusMove {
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

/** Collapsed folders on the way to `path`, opened so the row can be seen. Returns the same set when nothing hides it. */
export function expandedFor(collapsed: ReadonlySet<string>, path: string): ReadonlySet<string> {
  const hiding = [...collapsed].filter((folder) => path.startsWith(`${folder}/`));
  if (hiding.length === 0) return collapsed;
  const next = new Set(collapsed);
  for (const folder of hiding) next.delete(folder);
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

export type ProgressStatus = 'unviewed' | 'viewed' | 'skimmed' | 'changed';
export type ProgressMap = ReadonlyMap<string, ProgressStatus>;

export interface ProgressCounts {
  total: number;
  unviewed: number;
  viewed: number;
  skimmed: number;
  changed: number;
  /** Files the reviewer has looked at and that still match what they saw. */
  done: number;
}

/** A path with no mark is unviewed, as in ADR-0065. */
export const statusOf = (map: ProgressMap, path: string): ProgressStatus => map.get(path) ?? 'unviewed';

export const isDone = (status: ProgressStatus): boolean => status === 'viewed' || status === 'skimmed';

export function progressCounts(paths: readonly string[], map: ProgressMap): ProgressCounts {
  const counts: ProgressCounts = { total: paths.length, unviewed: 0, viewed: 0, skimmed: 0, changed: 0, done: 0 };
  for (const path of paths) counts[statusOf(map, path)] += 1;
  counts.done = counts.viewed + counts.skimmed;
  return counts;
}

/** The file after `current` in review order that still needs a look (unviewed or changed since viewed), wrapping. */
export function nextUnviewedPath(paths: readonly string[], map: ProgressMap, current: string): string | null {
  const start = paths.indexOf(current);
  for (let step = 1; step <= paths.length; step += 1) {
    const path = paths[(start + step + paths.length) % paths.length];
    if (path === undefined) continue;
    const status = statusOf(map, path);
    if (status === 'unviewed' || status === 'changed') return path;
  }
  return null;
}

export type ProgressOp = { op: 'mark'; path: string; kind: 'viewed' } | { op: 'clear'; path: string };

/** Clicking the checkbox: a file that counts as done is cleared, anything else becomes viewed. */
export function toggleOp(path: string, status: ProgressStatus): ProgressOp {
  return isDone(status) ? { op: 'clear', path } : { op: 'mark', path, kind: 'viewed' };
}

/** Viewed files under a folder row, for its roll-up. Leaves count themselves. */
export function folderProgress(node: FileTreeNode, map: ProgressMap): { done: number; total: number } {
  if (node.children.length === 0) return { done: isDone(statusOf(map, node.path)) ? 1 : 0, total: 1 };
  return node.children.reduce(
    (sum, child) => {
      const part = folderProgress(child, map);
      return { done: sum.done + part.done, total: sum.total + part.total };
    },
    { done: 0, total: 0 },
  );
}

/** Keys that keep their normal meaning: typing in a field, or a chord with a modifier. */
export function isShortcutBlocked(event: {
  target: unknown;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  repeat?: boolean;
  /** A dialog or menu is open: the key belongs to it. */
  overlayOpen?: boolean;
}): boolean {
  if (event.repeat || event.overlayOpen) return true;
  if (event.metaKey || event.ctrlKey || event.altKey) return true;
  const target = event.target as { tagName?: string; type?: string; isContentEditable?: boolean } | null;
  const tag = target?.tagName?.toLowerCase();
  if (tag === 'input' && target?.type === 'checkbox') return false;
  return tag === 'input' || tag === 'textarea' || tag === 'select' || target?.isContentEditable === true;
}

export const statusLabel: Record<ProgressStatus, string> = {
  unviewed: 'unviewed',
  viewed: 'viewed',
  skimmed: 'skimmed',
  changed: 'changed since viewed',
};

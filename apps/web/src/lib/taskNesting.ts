import type { ChildCounts, Task, TaskChild } from '@fluid-coding/contracts';
import { parentLabel, statusLabel } from './tasks';

/** Pure view logic for sub-task nesting (#150). Counts and children come from Rust; nothing is recomputed. */

/** Child rows shown on a card before "Show all N". */
export const cardChildLimit = 6;
/** Child rows shown in the task panel before "Show all N". */
export const panelChildLimit = 10;

/** `2/5 done`, or null for a task with no sub-tasks: a parent without children shows no bar at all. */
export function progressLabel(counts: ChildCounts | undefined): string | null {
  return counts && counts.total > 0 ? `${counts.done}/${counts.total} done` : null;
}

export function progressAriaText(counts: ChildCounts): string {
  return `${counts.done} of ${counts.total} sub-tasks done`;
}

export interface ProgressSegments {
  done: number;
  inProgress: number;
  open: number;
}

/** Widths in percent of the three segments (done, in progress, open). Sums to 100 for a parent. */
export function progressSegments(counts: ChildCounts): ProgressSegments {
  if (counts.total <= 0) return { done: 0, inProgress: 0, open: 0 };
  const done = (counts.done / counts.total) * 100;
  const inProgress = (counts.inProgress / counts.total) * 100;
  return { done, inProgress, open: Math.max(0, 100 - done - inProgress) };
}

export function toggleLabel(total: number, expanded: boolean): string {
  const noun = total === 1 ? 'sub-task' : 'sub-tasks';
  return `${expanded ? 'Hide' : 'Show'} ${total} ${noun}`;
}

/** `↳ #12 Export orders`; the title is left out when the parent is not known (off-board). */
export function parentChipLabel(task: Pick<Task, 'parent' | 'parentTitle'>): string | null {
  if (!task.parent) return null;
  const short = parentLabel(task.parent);
  return task.parentTitle ? `↳ ${short} ${task.parentTitle}` : `↳ ${short}`;
}

/** The chip opens the parent only when the server knows it and it is not archived (hidden from the board). */
export function parentIsOnBoard(task: Pick<Task, 'parent' | 'parentTitle' | 'parentStatus'>): boolean {
  return Boolean(task.parent && task.parentTitle && task.parentStatus !== 'archived');
}

export function childRowLabel(child: TaskChild): string {
  return `${child.number ? `#${child.number}` : child.key} ${child.title}, ${statusLabel(child.status)}`;
}

export interface ChildWindow {
  rows: TaskChild[];
  /** Rows loaded but folded behind "Show all". */
  hidden: number;
  /** Children beyond what the server listed (its cap): only the total knows them. */
  unlisted: number;
}

export function childWindow(items: TaskChild[], total: number, limit: number, showAll: boolean): ChildWindow {
  const rows = showAll ? items : items.slice(0, limit);
  return { rows, hidden: items.length - rows.length, unlisted: Math.max(0, total - items.length) };
}

export type SubtasksState = 'ready' | 'loading' | 'error' | 'hidden';

/**
 * What the panel's Sub-tasks section shows. A parent always shows the children it has. A sub-task
 * whose parent is not loaded yet waits (skeleton) or reports the failed reload with Retry.
 */
export function subtasksState(
  task: Pick<Task, 'parent' | 'childCounts'>,
  parentLoaded: boolean,
  refresh: { loading: boolean; error: string | null },
): SubtasksState {
  if (task.childCounts && task.childCounts.total > 0) return 'ready';
  if (!task.parent) return 'hidden';
  if (parentLoaded) return 'ready';
  if (refresh.error) return 'error';
  return refresh.loading ? 'loading' : 'hidden';
}

/** Which row gets focus after Up or Down in a child list; the ends do not wrap. */
export function nextRow(current: number, key: 'ArrowUp' | 'ArrowDown', count: number): number {
  if (count <= 0) return -1;
  const next = key === 'ArrowDown' ? current + 1 : current - 1;
  return Math.min(count - 1, Math.max(0, next));
}

/** Right expands and Left collapses a focused parent card; null means the key does nothing. */
export function expansionForKey(key: string, expanded: boolean): boolean | null {
  if (key === 'ArrowRight' && !expanded) return true;
  if (key === 'ArrowLeft' && expanded) return false;
  return null;
}

export function openChildrenNotice(open: number | undefined): string | null {
  if (!open) return null;
  return `${open} ${open === 1 ? 'sub-task' : 'sub-tasks'} still open`;
}

const expandedStorageKey = 'fluid-coding.board.expanded';

type ReadableStorage = Pick<Storage, 'getItem'>;
type WritableStorage = Pick<Storage, 'setItem'>;

/** Parents whose child list is open, kept in session storage. A bad or missing entry means none. */
export function readExpanded(storage: ReadableStorage | null): Set<string> {
  try {
    const parsed: unknown = JSON.parse(storage?.getItem(expandedStorageKey) ?? '[]');
    return new Set(Array.isArray(parsed) ? parsed.filter((item): item is string => typeof item === 'string') : []);
  } catch {
    return new Set();
  }
}

export function writeExpanded(storage: WritableStorage | null, keys: Set<string>): void {
  try {
    storage?.setItem(expandedStorageKey, JSON.stringify([...keys]));
  } catch {
    // Storage can be full or blocked; the expansion then only lasts for this render.
  }
}

/** Panel history: the tasks visited before the one in view, so Back (Alt+Left) can return. */
export type Trail = string[];

export function trailAfterOpen(trail: Trail, current: string | null): Trail {
  return current ? [...trail, current] : trail;
}

export function trailAfterBack(trail: Trail): { trail: Trail; key: string | null } {
  return { trail: trail.slice(0, -1), key: trail[trail.length - 1] ?? null };
}

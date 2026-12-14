import type { Task, TaskChild } from '@fluid-coding/contracts';

export type ChainState = 'done' | 'running' | 'waiting' | 'idle';

export interface ChainProgress {
  state: ChainState;
  /** The visible line, plain text: `2 of 5 done · 1 in review`. */
  label: string;
  /** The child in progress, when the list shows one. */
  current?: TaskChild;
  /** The full sentence for assistive technology. */
  ariaLabel: string;
}

/**
 * Reads the chain off the fields the server already sends (`childCounts`, `childItems`). It decides nothing:
 * which child starts next is the Rust decision (ADR-0083). `childItems` is capped, so the in-review count and
 * the current child only cover the children the list carries.
 * Returns null for a task without sub-tasks.
 */
export function chainProgress(task: Pick<Task, 'childCounts' | 'childItems'>): ChainProgress | null {
  const counts = task.childCounts;
  if (!counts || counts.total <= 0) return null;
  const items = task.childItems ?? [];
  const inReview = items.filter((child) => child.status === 'in_review').length;
  const current = items.find((child) => child.status === 'in_progress');
  const running = counts.inProgress > 0;

  let state: ChainState = 'idle';
  if (counts.done >= counts.total) state = 'done';
  else if (running) state = 'running';
  else if (inReview > 0) state = 'waiting';

  const parts = [`${counts.done} of ${counts.total} done`];
  if (inReview > 0) parts.push(`${inReview} in review`);
  if (running) parts.push(`${counts.inProgress} in progress`);
  if (state === 'idle' && counts.done < counts.total) parts.push('idle');
  if (state === 'waiting' && !running) parts.push('waiting on review');
  const label = parts.join(' · ');
  const subject = current ? `, current sub-task ${current.number ? `#${current.number} ` : ''}${current.title}` : '';
  return { state, label, current, ariaLabel: `Sub-task chain: ${label.replaceAll(' · ', ', ')}${subject}` };
}

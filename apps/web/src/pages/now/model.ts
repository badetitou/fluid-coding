import type { Now } from '@fluid-coding/contracts';

// Pure presentation logic for the Home ("Now") page. No React, no I/O.

/** Automatic refetches are throttled to one per 10 s. */
export const NOW_MIN_REFETCH_MS = 10_000;

/** Automatic refetches wait for the throttle; a user-initiated retry (`force`) runs at once. */
export function shouldRefetch(lastFetchMs: number | null, nowMs: number, force: boolean): boolean {
  if (force) return true;
  if (lastFetchMs === null) return true;
  return nowMs - lastFetchMs >= NOW_MIN_REFETCH_MS;
}

export function headerTitle(now: Now): string {
  return now.currentTask ? now.currentTask.title : 'Pick the next task';
}

/** Relative age of an ISO timestamp, e.g. "40 s ago". Empty string when the date is invalid. */
export function elapsedLabel(fromIso: string, nowMs: number): string {
  const fromMs = Date.parse(fromIso);
  if (Number.isNaN(fromMs)) return '';
  const seconds = Math.max(0, Math.floor((nowMs - fromMs) / 1000));
  if (seconds < 10) return 'just now';
  if (seconds < 60) return `${seconds} s ago`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return `${Math.floor(hours / 24)} d ago`;
}

export interface AgentPill {
  tone: 'warn' | 'good';
  label: string;
}

export function agentPill(status: 'waiting' | 'done'): AgentPill {
  return status === 'waiting'
    ? { tone: 'warn', label: 'waiting on you' }
    : { tone: 'good', label: 'done' };
}

export function fieldError(now: Now, field: 'currentAgent'): string | null {
  return now.errors.find((error) => error.field === field)?.message ?? null;
}

export function modelHealthSummary(warningCount: number): string {
  const noun = warningCount === 1 ? 'warning' : 'warnings';
  return `cycle analysis not available yet · ${warningCount} ${noun}`;
}

export function modelHealthTone(warningCount: number): 'warn' | 'neutral' {
  return warningCount > 0 ? 'warn' : 'neutral';
}

/** The review section collapses to "Queue empty" when nothing waits for the user. */
export function queueEmpty(now: Now): boolean {
  return now.reviewQueue.proposedTags.count === 0 && now.reviewQueue.inReviewTasks.count === 0;
}

/** Last three path segments, prefixed with "…/" when the path has more than three. */
export function shortWorktree(path: string): string {
  const segments = path.split(/[\\/]/).filter((segment) => segment.length > 0);
  if (segments.length <= 3) return path;
  return `…/${segments.slice(-3).join('/')}`;
}

export function diffHref(worktree: string | null): string {
  return worktree ? `/changes?worktree=${encodeURIComponent(worktree)}` : '/changes';
}

/** Tag confidence (0..1) as a whole percentage, or null when the server has none. */
export function confidencePercent(confidence: number | null): number | null {
  if (confidence === null) return null;
  return Math.min(100, Math.max(0, Math.round(confidence * 100)));
}

type NextTaskSource = NonNullable<Now['nextTask']>['source'];

/** Why Start work is unavailable for a task, or null when it can start. Only local tasks can be started here. */
export function startDisabledReason(source: NextTaskSource): string | null {
  return source === 'local' ? null : 'Remote tasks are read-only; open it on the forge';
}

/** Header eyebrow: "<project> · <branch>", the project alone without a branch, or the fallback without a project. */
export function eyebrowLabel(projectName: string | null, branch: string | null): string {
  if (!projectName) return 'Workbench / Home';
  return branch ? `${projectName} · ${branch}` : projectName;
}

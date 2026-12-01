import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';

/** What a link asks the Review page to scope to. One kind per link; the first one present wins. */
export type ReviewIntent =
  | { kind: 'task'; value: string }
  | { kind: 'branch'; value: string }
  | { kind: 'worktree'; value: string };

const intentParams = ['task', 'branch', 'worktree'] as const;

/** The Review link for a task, branch or worktree. The page resolves it against the review options. */
export function reviewHref(intent: ReviewIntent, tab = 'changes'): string {
  return `/review/${tab}?${intent.kind}=${encodeURIComponent(intent.value)}`;
}

/** Reads `?task=`, `?branch=` or `?worktree=`; an empty value is no request. `?patch=` is not a scope. */
export function parseReviewIntent(search: string): ReviewIntent | null {
  const params = new URLSearchParams(search);
  for (const kind of intentParams) {
    const value = params.get(kind)?.trim();
    if (value) return { kind, value };
  }
  // `?review=<branch>` is the old spelling of `?branch=`; it still opens the same scope.
  const review = params.get('review')?.trim();
  return review ? { kind: 'branch', value: review } : null;
}

/** The query string without the scope request, so a refresh does not re-apply it. */
export function withoutReviewIntent(search: string): string {
  const params = new URLSearchParams(search);
  for (const kind of intentParams) params.delete(kind);
  params.delete('review');
  const rest = params.toString();
  return rest ? `?${rest}` : '';
}

/** The pathname to keep when the scope request is stripped: a bare `/review` lands on its Changes tab. */
export function reviewTabPath(pathname: string): string {
  const trimmed = pathname.replace(/\/+$/, '');
  return trimmed === '/review' || trimmed === '' ? '/review/changes' : trimmed;
}

/** The option a request names, or null when the task, branch or worktree is not reviewable. */
export function resolveIntent(intent: ReviewIntent, options: ReviewOption[]): ReviewOption | null {
  const named = options.filter((option) => option.kind !== 'main');
  switch (intent.kind) {
    case 'task':
      return named.find((option) => option.taskKey === intent.value) ?? null;
    case 'branch':
      return named.find((option) => option.branch === intent.value) ?? null;
    case 'worktree':
      return named.find((option) => option.path === intent.value) ?? null;
  }
}

/** `#14` for `local:14` and `owner/repo#14`; the key itself when it has no number. */
export function taskNumber(key: string): string {
  const match = /(?:#|:)(\d+)$/.exec(key);
  return match ? `#${match[1]}` : key;
}

export interface ScopeBarModel {
  reviewing: boolean;
  /** "Reviewing #14 Fix login", "Reviewing branch spike" or "Reviewing the main checkout". */
  label: string;
  /** The task's branch, shown after the label; null when the label already names the branch. */
  detail: string | null;
}

/** What the Review bar says about the active scope; `taskTitle` is null while unknown. */
export function scopeBar(state: ReviewState, taskTitle: string | null): ScopeBarModel {
  const active = state.active;
  if (!active) return { reviewing: false, label: 'Reviewing the main checkout', detail: null };
  if (active.taskKey) {
    const title = taskTitle ? ` ${taskTitle}` : '';
    return { reviewing: true, label: `Reviewing ${taskNumber(active.taskKey)}${title}`, detail: active.branch };
  }
  return { reviewing: true, label: `Reviewing branch ${active.branch}`, detail: null };
}

/** The topbar menu trigger: it names the scope only when one is set. */
export function menuTrigger(state: ReviewState): { label: string; reviewing: boolean } {
  return state.active
    ? { label: `Reviewing ${state.active.branch}`, reviewing: true }
    : { label: 'Review a branch', reviewing: false };
}

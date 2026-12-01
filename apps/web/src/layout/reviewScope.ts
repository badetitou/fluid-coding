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
    const value = params.get(kind);
    if (value) return { kind, value };
  }
  return null;
}

/** The query string without the scope request, so a refresh does not re-apply it. */
export function withoutReviewIntent(search: string): string {
  const params = new URLSearchParams(search);
  for (const kind of intentParams) params.delete(kind);
  const rest = params.toString();
  return rest ? `?${rest}` : '';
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

/** A request that matched nothing, with the scope that was active when it failed. */
export interface MissingRequest {
  intent: ReviewIntent;
  scope: string | null;
}

/** Identifies the active scope; a "nothing to review" message is shown only under the scope it came from. */
export function scopeKey(state: ReviewState): string | null {
  return state.active?.branch ?? null;
}

/** The message to show now: only while the scope is still the one the request failed under. */
export function visibleMissing(missing: MissingRequest | null, state: ReviewState | null): ReviewIntent | null {
  return state && missing && missing.scope === scopeKey(state) ? missing.intent : null;
}

const echoLimit = 60;

/** The requested value as shown in a message: long values are cut so the bar stays short. */
export function echoValue(value: string): string {
  return value.length > echoLimit ? `${value.slice(0, echoLimit)}…` : value;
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

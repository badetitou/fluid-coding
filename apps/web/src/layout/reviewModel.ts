import type { ReviewOption, ReviewState } from '@fluid-coding/contracts';

export interface ReviewGroups {
  main: ReviewOption | null;
  tasks: ReviewOption[];
  worktrees: ReviewOption[];
  branches: ReviewOption[];
}

/** Splits the server's options (already ordered) into the menu's sections. */
export function groupReviewOptions(options: ReviewOption[]): ReviewGroups {
  return {
    main: options.find((option) => option.kind === 'main') ?? null,
    tasks: options.filter((option) => option.kind === 'task'),
    worktrees: options.filter((option) => option.kind === 'worktree'),
    branches: options.filter((option) => option.kind === 'branch'),
  };
}

/** What the topbar trigger shows: the reviewed branch, or the main checkout's branch when none. */
export function reviewTrigger(
  state: ReviewState,
  mainBranch: string | null,
): { label: string | null; reviewing: boolean } {
  if (state.active) return { label: state.active.branch, reviewing: true };
  const main = state.options.find((option) => option.kind === 'main');
  return { label: main?.branch ?? mainBranch, reviewing: false };
}

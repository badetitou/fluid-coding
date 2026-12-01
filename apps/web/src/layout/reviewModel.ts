import type { ReviewOption } from '@fluid-coding/contracts';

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

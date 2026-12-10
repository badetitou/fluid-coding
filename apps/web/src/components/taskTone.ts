import type { Tone } from '../lib/taskPullRequests';

/** Text colour of a status tone, from the theme's semantic colours. */
export const toneText: Record<Tone, string> = {
  good: 'text-success',
  bad: 'text-destructive',
  pending: 'text-warning',
  muted: 'text-muted-foreground',
};

import type { ChecksState, TaskChecksByKey } from '@fluid-coding/contracts';

/** What a card shows for one task. Only three states have a glyph; none is never a pass. */
export type TaskCheckPresentation = {
  glyph: 'check' | 'cross' | 'spinner';
  tone: 'good' | 'bad' | 'pending';
  label: string;
} | null;

/** Pure state → glyph and accessible label. Missing keys and no-check requests render nothing. */
export function taskCheckPresentation(state: ChecksState | undefined): TaskCheckPresentation {
  switch (state) {
    case 'success':
      return { glyph: 'check', tone: 'good', label: 'CI checks passed' };
    case 'failure':
      return { glyph: 'cross', tone: 'bad', label: 'CI checks failed' };
    case 'pending':
      return { glyph: 'spinner', tone: 'pending', label: 'CI checks running' };
    case 'none':
    default:
      return null;
  }
}

/** State of the board's one grouped read. A failed read is an error, never an empty success. */
export type TaskChecksState =
  | { status: 'loading' }
  | { status: 'ready'; checks: TaskChecksByKey }
  | { status: 'error'; message: string };

export type TaskChecksEvent =
  | { type: 'started' }
  | { type: 'succeeded'; checks: TaskChecksByKey }
  | { type: 'failed'; message: string };

export const initialTaskChecksState: TaskChecksState = { status: 'loading' };

export function reduceTaskChecks(_state: TaskChecksState, event: TaskChecksEvent): TaskChecksState {
  switch (event.type) {
    case 'started':
      return { status: 'loading' };
    case 'succeeded':
      return { status: 'ready', checks: event.checks };
    case 'failed':
      return {
        status: 'error',
        message: event.message.trim() || 'the forge could not be read',
      };
  }
}

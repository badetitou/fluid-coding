import type { ChecksState, ForgeCheckStatus, LinkedPullRequest } from '@fluid-coding/contracts';

// Labels and tones for the task panel's pull request section. The aggregation itself is in Rust.

export type Tone = 'good' | 'bad' | 'pending' | 'muted';

const checksLabels: Record<ChecksState, string> = {
  success: 'Checks passed',
  failure: 'Checks failed',
  pending: 'Checks running',
  none: 'No checks',
};

const checksTones: Record<ChecksState, Tone> = {
  success: 'good',
  failure: 'bad',
  pending: 'pending',
  none: 'muted',
};

const checkLabels: Record<ForgeCheckStatus, string> = {
  passed: 'passed',
  failed: 'failed',
  pending: 'running',
  unknown: 'unknown',
};

const checkTones: Record<ForgeCheckStatus, Tone> = {
  passed: 'good',
  failed: 'bad',
  pending: 'pending',
  unknown: 'muted',
};

export function checksLabel(state: ChecksState): string {
  return checksLabels[state];
}

export function checksTone(state: ChecksState): Tone {
  return checksTones[state];
}

export function checkStatusLabel(status: ForgeCheckStatus): string {
  return checkLabels[status];
}

export function checkStatusTone(status: ForgeCheckStatus): Tone {
  return checkTones[status];
}

/** A draft is still open; the forge's own state wins for merged and closed requests. */
export function requestStateLabel(pr: Pick<LinkedPullRequest, 'state' | 'draft'>): string {
  if (pr.state === 'merged') return 'Merged';
  if (pr.state === 'closed') return 'Closed';
  return pr.draft ? 'Draft' : 'Open';
}

export function requestStateTone(pr: Pick<LinkedPullRequest, 'state' | 'draft'>): Tone {
  if (pr.state === 'merged') return 'good';
  if (pr.state === 'closed') return 'muted';
  return pr.draft ? 'pending' : 'good';
}

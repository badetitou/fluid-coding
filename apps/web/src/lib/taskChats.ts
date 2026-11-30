import type { TaskChatStatus } from '@fluid-coding/contracts';
import type { Tone } from './taskPullRequests';

// Labels and tones for the task panel's chat list. The status itself is computed in Rust.

const labels: Record<TaskChatStatus, string> = {
  running: 'Running',
  finished: 'Finished',
  failed: 'Failed',
};

const tones: Record<TaskChatStatus, Tone> = {
  running: 'pending',
  finished: 'good',
  failed: 'bad',
};

export const chatStatusLabel = (status: TaskChatStatus): string => labels[status];
export const chatStatusTone = (status: TaskChatStatus): Tone => tones[status];

/** Re-read quickly while a chat runs so its end shows; slowly otherwise, to catch a new chat. */
export const RUNNING_POLL_MS = 2_000;
export const IDLE_POLL_MS = 10_000;

export const chatsPollMs = (statuses: readonly TaskChatStatus[]): number =>
  statuses.includes('running') ? RUNNING_POLL_MS : IDLE_POLL_MS;

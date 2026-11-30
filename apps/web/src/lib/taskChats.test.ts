import { describe, expect, it } from 'vitest';
import { chatsPollMs, chatStatusLabel, chatStatusTone, IDLE_POLL_MS, RUNNING_POLL_MS } from './taskChats';

describe('task chat labels', () => {
  it('names and tones each status', () => {
    expect(chatStatusLabel('failed')).toBe('Failed');
    expect(chatStatusTone('running')).toBe('pending');
    expect(chatStatusTone('finished')).toBe('good');
  });

  it('polls fast only while a chat runs', () => {
    expect(chatsPollMs(['finished', 'running'])).toBe(RUNNING_POLL_MS);
    expect(chatsPollMs(['finished', 'failed'])).toBe(IDLE_POLL_MS);
    expect(chatsPollMs([])).toBe(IDLE_POLL_MS);
  });
});

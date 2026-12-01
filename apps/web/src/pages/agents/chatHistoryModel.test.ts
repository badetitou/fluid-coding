import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { activeRunningConversationId, hasRunningConversation } from './chatHistoryModel';

const summary = (id: string, running: boolean, updatedAt = '2026-12-01T10:00:00Z'): ChatSessionSummary => ({
  id,
  title: id,
  updatedAt,
  taskKey: 'local:155',
  agent: 'fluid',
  turnCount: 2,
  running,
  runState: running ? 'running' : 'idle',
});

describe('conversation beam rule', () => {
  it('frames only the running conversation, never a finished one', () => {
    const sessions = [summary('done', false), summary('writing', true)];
    expect(activeRunningConversationId(sessions)).toBe('writing');
    expect(hasRunningConversation(sessions)).toBe(true);
  });

  it('never frames two conversations and takes the newest running summary', () => {
    const sessions = [
      summary('older', true, '2026-12-01T09:00:00Z'),
      summary('newer', true, '2026-12-01T11:00:00Z'),
    ];
    expect(activeRunningConversationId(sessions)).toBe('newer');
  });

  it('frames nothing and stops polling when no conversation is running', () => {
    const sessions = [summary('a', false), summary('b', false)];
    expect(activeRunningConversationId(sessions)).toBeNull();
    expect(hasRunningConversation(sessions)).toBe(false);
    expect(hasRunningConversation([])).toBe(false);
  });
});

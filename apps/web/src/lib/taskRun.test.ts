import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { describe, expect, it } from 'vitest';
import { hasLiveRun, taskRuns } from './taskRun';

const summary = (
  id: string,
  taskKey: string,
  updatedAt: string,
  runState: ChatSessionSummary['runState'],
): ChatSessionSummary => ({
  id,
  title: id,
  updatedAt,
  taskKey,
  agent: 'fluid',
  turnCount: 1,
  running: runState === 'running' || runState === 'waiting',
  runState,
  lastMessageTail: '',
});

describe('taskRuns', () => {
  it('shows the newest conversation of each task and hides idle ones', () => {
    const runs = taskRuns([
      summary('old-failed', 'local:1', '2026-12-01T09:00:00Z', 'failed'),
      summary('new-waiting', 'local:1', '2026-12-01T10:00:00Z', 'waiting'),
      summary('new-idle', 'local:2', '2026-12-01T10:00:00Z', 'idle'),
      summary('old-running', 'local:2', '2026-12-01T09:00:00Z', 'running'),
      summary('failed', 'local:3', '2026-12-01T08:00:00Z', 'failed'),
    ]);
    expect(runs).toEqual({
      'local:1': { state: 'waiting', conversationId: 'new-waiting' },
      'local:3': { state: 'failed', conversationId: 'failed' },
    });
  });

  it('reads again only while a run is moving', () => {
    expect(hasLiveRun({ a: { state: 'failed', conversationId: 'x' } })).toBe(false);
    expect(hasLiveRun({ a: { state: 'waiting', conversationId: 'x' } })).toBe(true);
    expect(hasLiveRun({})).toBe(false);
  });
});

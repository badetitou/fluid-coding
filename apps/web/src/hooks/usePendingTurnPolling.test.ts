import { describe, expect, it } from 'vitest';
import type { ChatSession } from '@fluid-coding/contracts';
import { PENDING_POLL_MS, pendingTurn } from './usePendingTurnPolling';

const session = (pending: boolean) => ({
  id: 'chat-intake-1',
  turns: [{ prompt: 'Add export', pending, messages: [], tools: [] }],
}) as unknown as ChatSession;

describe('usePendingTurnPolling', () => {
  it('one shared cadence drives the dock and the intake', () => {
    expect(PENDING_POLL_MS).toBe(600);
  });

  it('finds the last turn only while it is still pending', () => {
    expect(pendingTurn(session(true))).toMatchObject({ pending: true });
    expect(pendingTurn(session(false))).toBeNull();
  });

  it('a conversation without turns has nothing pending', () => {
    expect(pendingTurn({ turns: [] } as unknown as ChatSession)).toBeNull();
  });
});

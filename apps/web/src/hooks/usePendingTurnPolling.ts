import { useEffect, useRef } from 'react';
import type { ChatSession } from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { errorMessage } from '../lib/agentWorkbench';

/** One cadence for every durable run: the dock and the task intake share this hook. */
export const PENDING_POLL_MS = 600;

export type LoadSession = (id: string) => Promise<ChatSession>;

export interface PendingTurnPollingOptions {
  conversationId: string | null;
  pending: boolean;
  /** A still-writing turn, stored by the caller so the UI shows tools and text as they arrive. */
  onProgress(session: ChatSession): void;
  /** The turn just settled, reported once per watched conversation. */
  onSettled(session: ChatSession): void;
  onError?(message: string): void;
  /** Injectable for tests; production uses the same chat-session client as the dock. */
  load?: LoadSession;
  pollMs?: number;
}

/** The last turn while its background run is still writing to it. */
export function pendingTurn(session: ChatSession) {
  const turn = session.turns.at(-1);
  return turn?.pending ? turn : null;
}

/**
 * Polls one durable conversation until its pending turn settles. There is no local state here: the
 * caller owns the session, this hook owns the single timer and the once-only settle announcement.
 */
export function usePendingTurnPolling({
  conversationId,
  pending,
  onProgress,
  onSettled,
  onError,
  load = codingApi.chatSession,
  pollMs = PENDING_POLL_MS,
}: PendingTurnPollingOptions): void {
  const announced = useRef<string | null>(null);

  useEffect(() => {
    if (!conversationId || !pending) {
      announced.current = null;
      return undefined;
    }
    if (announced.current && announced.current !== conversationId) announced.current = null;
    let active = true;
    const poll = async (): Promise<void> => {
      try {
        const session = await load(conversationId);
        if (!active) return;
        if (pendingTurn(session)) {
          onProgress(session);
          return;
        }
        if (announced.current !== conversationId) {
          announced.current = conversationId;
          onSettled(session);
        }
      } catch (error) {
        if (active) onError?.(errorMessage(error));
      }
    };
    const timer = window.setInterval(() => { void poll(); }, pollMs);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [conversationId, pending, load, onProgress, onSettled, onError, pollMs]);
}

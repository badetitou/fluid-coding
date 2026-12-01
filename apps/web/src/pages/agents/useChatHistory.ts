import { useCallback, useEffect, useRef, useState } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';
import { PENDING_POLL_MS } from '../../hooks/usePendingTurnPolling';
import { agentTurnFinishedEvent } from '../../lib/agentEvents';
import { hasRunningConversation } from './chatHistoryModel';

/**
 * Chat conversations stored under `.fluid-coding/sessions`, listed here so they can be forgotten.
 * One list request happens on mount and on a settled turn; while a summary is running, the same
 * request repeats at the shared pending-turn cadence. No per-conversation load is performed.
 */
export function useChatHistory() {
  const [conversations, setConversations] = useState<ChatSessionSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const mounted = useRef(false);
  const request = useRef(0);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  const reload = useCallback(async (): Promise<void> => {
    const current = ++request.current;
    try {
      const list = await codingApi.chatSessions();
      if (!mounted.current || current !== request.current) return;
      setConversations(list);
      setError(null);
    } catch (caught) {
      if (!mounted.current || current !== request.current) return;
      setError(caught instanceof Error ? caught.message : 'unknown error');
    }
  }, []);

  useEffect(() => {
    void reload();
    const onTurnFinished = (): void => {
      void reload();
    };
    window.addEventListener(agentTurnFinishedEvent, onTurnFinished);
    return () => window.removeEventListener(agentTurnFinishedEvent, onTurnFinished);
  }, [reload]);

  const running = hasRunningConversation(conversations ?? []);
  useEffect(() => {
    if (!running) return undefined;
    const timer = window.setInterval(() => {
      void reload();
    }, PENDING_POLL_MS);
    return () => window.clearInterval(timer);
  }, [running, reload]);

  const report = (caught: unknown) => setError(caught instanceof Error ? caught.message : 'unknown error');

  const remove = async (id: string): Promise<void> => {
    setError(null);
    try {
      const deleted = await codingApi.deleteChatSession(id);
      setConversations((current) => (current ?? []).filter((item) => item.id !== deleted));
    } catch (caught) {
      report(caught);
    }
  };

  const clear = async (): Promise<void> => {
    setError(null);
    try {
      await codingApi.clearChatSessions();
      setConversations([]);
    } catch (caught) {
      report(caught);
    }
  };

  return { conversations: conversations ?? [], loading: conversations === null && !error, error, remove, clear };
}

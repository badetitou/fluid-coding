import { useEffect, useState } from 'react';
import type { ChatSessionSummary } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';

/**
 * Chat conversations stored under `.fluid-coding/sessions`, listed here so they can be forgotten.
 * `conversations` is null until the first load answers.
 */
export function useChatHistory() {
  const [conversations, setConversations] = useState<ChatSessionSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    codingApi.chatSessions().then(
      (list) => {
        if (active) setConversations(list);
      },
      (caught: unknown) => {
        if (active) setError(caught instanceof Error ? caught.message : 'unknown error');
      },
    );
    return () => {
      active = false;
    };
  }, []);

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

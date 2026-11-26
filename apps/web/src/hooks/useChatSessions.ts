import { useCallback, type Dispatch } from 'react';
import { codingApi } from '../api/coding';
import { errorMessage, type AgentWorkbenchAction } from '../lib/agentWorkbench';

/** Chat-session list and CRUD for the workbench; all state stays in the reducer. */
export function useChatSessions(
  dispatch: Dispatch<AgentWorkbenchAction>,
  activeConversationId: string | null,
) {
  const reloadSessions = useCallback(async () => {
    try {
      dispatch({ type: 'sessions', value: await codingApi.chatSessions() });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, [dispatch]);

  const openSession = useCallback(
    async (id: string) => {
      dispatch({ type: 'busy', value: true });
      try {
        dispatch({ type: 'loadSession', value: await codingApi.chatSession(id) });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      } finally {
        dispatch({ type: 'busy', value: false });
      }
    },
    [dispatch],
  );

  const renameSession = useCallback(
    async (id: string, title: string) => {
      try {
        await codingApi.renameChatSession(id, title);
        await reloadSessions();
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [dispatch, reloadSessions],
  );

  const deleteSession = useCallback(
    async (id: string) => {
      try {
        await codingApi.deleteChatSession(id);
        if (activeConversationId === id) dispatch({ type: 'reset' });
        await reloadSessions();
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      }
    },
    [dispatch, activeConversationId, reloadSessions],
  );

  return { reloadSessions, openSession, renameSession, deleteSession };
}

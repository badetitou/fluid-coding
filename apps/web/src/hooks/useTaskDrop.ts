import { useCallback, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { api } from '../api/tasks';
import { useReloadWorkspace } from '../app/WorkspaceDataProvider';
import { announceTaskWorkStarted } from '../lib/agentEvents';
import type { BoardStatus } from '../lib/tasks';
import { reviewHref } from '../layout/reviewScope';
import { useTeamChoice } from './useTeamChoice';
import { boardTaskContext, dropColumnFor, dropNotice } from '../lib/taskDrop';

interface TaskDropOptions {
  refresh: () => Promise<void>;
  onNotice: (message: string | null) => void;
}

/**
 * Runs the action of the column a card is dropped on. The server decides and performs it; this hook
 * only reports the outcome and refreshes the board, whether the action succeeded or not.
 */
export function useTaskDrop({ refresh, onNotice }: TaskDropOptions) {
  const navigate = useNavigate();
  const reloadWorkspace = useReloadWorkspace();
  const [error, setError] = useState<string | null>(null);
  const { choice: team } = useTeamChoice();

  const drop = useCallback(
    async (key: string, status: BoardStatus) => {
      const column = dropColumnFor(status);
      if (!column) return;
      setError(null);
      onNotice(null);
      try {
        const result = await api.dropTask(key, column, boardTaskContext, team);
        if (result.action !== 'none') await reloadWorkspace();
        if (result.started) {
          announceTaskWorkStarted({
            taskKey: key,
            conversationId: result.started.conversationId,
            branch: result.started.branch,
            worktree: result.started.worktree,
            agent: result.started.agent,
          });
        }
        if (result.action === 'review') navigate(reviewHref({ kind: 'task', value: key }));
        onNotice(dropNotice(result));
      } catch (cause) {
        setError(cause instanceof Error ? cause.message : 'The board action failed.');
      } finally {
        await refresh();
      }
    },
    [navigate, onNotice, refresh, reloadWorkspace, team],
  );

  return { drop, error, dismiss: () => setError(null) };
}

import { useCallback, useState } from 'react';
import type { AgentTrustMode, Now } from '@fluid-coding/contracts';
import { codingApi } from '../../api/coding';
import { api } from '../../api/tasks';
import { useWorkspace } from '../../app/WorkspaceDataProvider';
import { savedTeamChoice } from '../../lib/teamChoiceStore';
import { announceConversationHandoff, announceOpenDock, announceTaskWorkStarted } from '../../lib/agentEvents';

/** Home applies a patch the user clicked Apply on, so it runs at edit trust (propose never applies). */
const APPLY_TRUST: AgentTrustMode = 'edit';

export interface NowActions {
  startingKey: string | null;
  applyingId: string | null;
  actionError: string | null;
  startWork(key: string): void;
  applyPatch(patchId: string): void;
  openConversation(sessionId: string): void;
  openDock(): void;
}

function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Home's write actions. Start work and Apply refetch the aggregate once they settle. */
export function useNowActions(now: Now | null, refetch: (force?: boolean) => void): NowActions {
  const [startingKey, setStartingKey] = useState<string | null>(null);
  const [applyingId, setApplyingId] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const { projectId } = useWorkspace();

  const startWork = useCallback(
    (key: string) => {
      setActionError(null);
      setStartingKey(key);
      api
        .startTask(key, undefined, savedTeamChoice(projectId))
        .then((started) => {
          announceTaskWorkStarted({
            taskKey: key,
            conversationId: started.conversationId,
            branch: started.branch,
            worktree: started.worktree,
            agent: started.agent,
          });
        })
        .catch((failure: unknown) => setActionError(messageOf(failure)))
        .finally(() => {
          setStartingKey(null);
          refetch(true);
        });
    },
    [refetch, projectId],
  );

  const applyPatch = useCallback(
    (patchId: string) => {
      setActionError(null);
      setApplyingId(patchId);
      codingApi
        .applyEdit(patchId, APPLY_TRUST)
        .catch((failure: unknown) => setActionError(messageOf(failure)))
        .finally(() => {
          setApplyingId(null);
          refetch(true);
        });
    },
    [refetch],
  );

  // Opening a past conversation is a handoff, not the start of a run: the dock loads the session and
  // keeps its own tab, mode and worktree context (ADR-0038/ADR-0045).
  const openConversation = useCallback((sessionId: string) => {
    announceConversationHandoff({ conversationId: sessionId });
  }, []);

  return {
    startingKey,
    applyingId,
    actionError,
    startWork,
    applyPatch,
    openConversation,
    openDock: announceOpenDock,
  };
}

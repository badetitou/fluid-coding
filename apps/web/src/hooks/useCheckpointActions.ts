import { useCallback, type Dispatch } from 'react';
import type { AgentTrustMode, CheckpointList, CheckpointSummary } from '@fluid-coding/contracts';
import { apiMode } from '../api/client';
import { codingApi } from '../api/coding';
import { errorMessage, type AgentWorkbenchAction } from '../lib/agentWorkbench';
import { withAppliedCheckpoint } from '../lib/agentRun';
import type { ApplicablePatch } from '../lib/patches';
import type { useWorkspaceFiles } from './useWorkspaceFiles';

type WorkspaceFiles = ReturnType<typeof useWorkspaceFiles>;

/** Apply a patch behind a checkpoint, and restore a checkpoint. */
export function useCheckpointActions(
  dispatch: Dispatch<AgentWorkbenchAction>,
  trust: AgentTrustMode,
  checkpoints: CheckpointList,
  workspace: WorkspaceFiles,
  reloadCheckpoints: () => Promise<void>,
) {
  const apply = useCallback(
    async (patch: ApplicablePatch) => {
      if (trust === 'propose') {
        dispatch({ type: 'error', value: 'Switch trust to edit or auto before applying a patch.' });
        return;
      }
      dispatch({ type: 'busy', value: true });
      try {
        const result = await codingApi.applyEdit(patch.id, trust);
        workspace.applyPatch(patch, result.checkpointId);
        if (apiMode === 'mock') {
          dispatch({
            type: 'checkpoints',
            value: withAppliedCheckpoint(
              checkpoints,
              patch.id,
              result.checkpointId,
              result.files,
              new Date().toISOString(),
            ),
          });
        } else {
          await reloadCheckpoints();
        }
        dispatch({ type: 'applied', value: patch.id });
        dispatch({ type: 'notice', value: `Applied ${patch.files.length} file(s); checkpoint ${result.checkpointId}.` });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      } finally {
        dispatch({ type: 'busy', value: false });
      }
    },
    [trust, checkpoints, workspace, reloadCheckpoints],
  );

  const restore = useCallback(
    async (checkpoint: CheckpointSummary) => {
      dispatch({ type: 'busy', value: true });
      try {
        const result = await codingApi.restoreCheckpoint(checkpoint.id);
        const local = workspace.restoreSnapshot(checkpoint.id);
        dispatch({
          type: 'notice',
          value: `Restored ${result.restored.length} file(s)${local ? ' in the editor mirror' : ''}.`,
        });
      } catch (error) {
        dispatch({ type: 'error', value: errorMessage(error) });
      } finally {
        dispatch({ type: 'busy', value: false });
      }
    },
    [workspace],
  );

  return { apply, restore };
}

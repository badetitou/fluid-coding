import { useCallback, useEffect, useReducer } from 'react';
import {
  agentRequestSchema,
  checkpointSummarySchema,
  narrativeRequestSchema,
  type AgentTrustMode,
  type CheckpointSummary,
} from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { apiMode } from '../api/client';
import {
  agentWorkbenchReducer,
  errorMessage,
  initialAgentWorkbenchState,
  patchesFromResponse,
} from '../lib/agentWorkbench';
import type { ApplicablePatch } from '../lib/patches';
import { useWorkspaceFiles } from './useWorkspaceFiles';

export interface AgentWorkbenchController {
  state: typeof initialAgentWorkbenchState;
  setPlugin(value: string): void;
  setTaskKey(value: string): void;
  setPrompt(value: string): void;
  setTrust(value: AgentTrustMode): void;
  setNarrativeId(value: string): void;
  run(): Promise<void>;
  apply(patch: ApplicablePatch): Promise<void>;
  restore(checkpoint: CheckpointSummary): Promise<void>;
  narrate(): Promise<void>;
}

export function useAgentWorkbench(): AgentWorkbenchController {
  const [state, dispatch] = useReducer(agentWorkbenchReducer, initialAgentWorkbenchState);
  const workspace = useWorkspaceFiles();

  const reloadCheckpoints = useCallback(async () => {
    try {
      dispatch({ type: 'checkpoints', value: await codingApi.checkpoints() });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, []);

  useEffect(() => {
    codingApi
      .agentPlugins()
      .then((plugins) => dispatch({ type: 'plugins', value: plugins }))
      .catch((error: unknown) => dispatch({ type: 'error', value: errorMessage(error) }));
    void reloadCheckpoints();
  }, [reloadCheckpoints]);

  const run = useCallback(async () => {
    dispatch({ type: 'busy', value: true });
    dispatch({ type: 'error', value: null });
    try {
      const request = agentRequestSchema.parse({
        taskKey: state.taskKey,
        prompt: state.prompt,
        trust: state.trust,
        files: workspace.files.map((file) => file.path),
      });
      const response = await codingApi.runAgent(state.pluginId, request);
      dispatch({ type: 'run', value: response });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.taskKey, state.prompt, state.trust, state.pluginId, workspace.files]);

  const apply = useCallback(
    async (patch: ApplicablePatch) => {
      if (state.trust === 'propose') {
        dispatch({ type: 'error', value: 'Switch trust to edit or auto before applying a patch.' });
        return;
      }
      dispatch({ type: 'busy', value: true });
      try {
        const result = await codingApi.applyEdit(patch.id, state.trust);
        workspace.applyPatch(patch, result.checkpointId);
        if (apiMode === 'mock') {
          const summary = checkpointSummarySchema.parse({
            id: result.checkpointId,
            label: `before ${patch.id}`,
            createdAt: new Date().toISOString(),
            files: result.files,
          });
          if (!state.checkpoints.some((checkpoint) => checkpoint.id === summary.id)) {
            dispatch({ type: 'checkpoints', value: [summary, ...state.checkpoints] });
          }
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
    [state.trust, state.checkpoints, workspace, reloadCheckpoints],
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

  const narrate = useCallback(async () => {
    dispatch({ type: 'busy', value: true });
    try {
      const request = narrativeRequestSchema.parse({
        facts: {
          task: state.taskKey,
          agent: state.response?.agent ?? 'none',
          patches: patchesFromResponse(state.response).length,
          trust: state.trust,
        },
        tone: 'concise',
        maxWords: 60,
      });
      dispatch({ type: 'narrative', value: await codingApi.narrative(state.narrativeId, request) });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.taskKey, state.response, state.trust, state.narrativeId]);

  return {
    state,
    setPlugin: (value) => dispatch({ type: 'plugin', value }),
    setTaskKey: (value) => dispatch({ type: 'taskKey', value }),
    setPrompt: (value) => dispatch({ type: 'prompt', value }),
    setTrust: (value) => dispatch({ type: 'trust', value }),
    setNarrativeId: (value) => dispatch({ type: 'narrativeId', value }),
    run,
    apply,
    restore,
    narrate,
  };
}

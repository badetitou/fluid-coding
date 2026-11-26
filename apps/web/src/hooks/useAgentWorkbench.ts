import { useCallback, useEffect, useReducer } from 'react';
import {
  agentRequestSchema,
  checkpointSummarySchema,
  narrativeRequestSchema,
  type AgentTrustMode,
  type CheckpointSummary,
  type GeneralSettingsView,
} from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { settingsApi } from '../api/settings';
import { apiMode } from '../api/client';
import { generalSettingsChangedEvent } from '../settings/events';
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
  setTaskKey(value: string): void;
  setPrompt(value: string): void;
  setTrust(value: AgentTrustMode): void;
  setNarrativeId(value: string): void;
  reset(): void;
  openSession(id: string): Promise<void>;
  renameSession(id: string, title: string): Promise<void>;
  deleteSession(id: string): Promise<void>;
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

  const reloadSessions = useCallback(async () => {
    try {
      dispatch({ type: 'sessions', value: await codingApi.chatSessions() });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, []);

  useEffect(() => {
    let active = true;
    settingsApi
      .general()
      .then((view) => {
        if (active) dispatch({ type: 'settings', value: view });
      })
      .catch((error: unknown) => dispatch({ type: 'error', value: errorMessage(error) }));
    const onSettingsChanged = (event: Event) => {
      const view = (event as CustomEvent<GeneralSettingsView>).detail;
      if (view) dispatch({ type: 'settings', value: view });
    };
    window.addEventListener(generalSettingsChangedEvent, onSettingsChanged);
    void reloadCheckpoints();
    void reloadSessions();
    return () => {
      active = false;
      window.removeEventListener(generalSettingsChangedEvent, onSettingsChanged);
    };
  }, [reloadCheckpoints, reloadSessions]);

  const run = useCallback(async () => {
    const prompt = state.prompt.trim();
    if (!prompt) {
      dispatch({ type: 'error', value: 'Describe what you want the agent to do.' });
      return;
    }
    if (state.settings && !state.settings.selected) {
      dispatch({
        type: 'error',
        value: 'Choose an LLM provider in Settings → General before sending a message.',
      });
      return;
    }
    const conversationId = state.activeConversationId ??
      `chat-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
    dispatch({ type: 'submit', value: { prompt, conversationId } });
    dispatch({ type: 'busy', value: true });
    dispatch({ type: 'error', value: null });
    try {
      const request = agentRequestSchema.parse({
        conversationId,
        taskKey: state.taskKey,
        prompt,
        trust: state.trust,
        files: workspace.files.map((file) => file.path),
      });
      const response = await codingApi.runAgent(state.pluginId, request);
      dispatch({ type: 'loadSession', value: await codingApi.chatSession(conversationId) });
      dispatch({ type: 'notice', value: `${response.agent} returned ${response.patches.length} patch(es).` });
      await reloadSessions();
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.taskKey, state.prompt, state.trust, state.pluginId, state.settings, state.activeConversationId, workspace.files, reloadSessions]);

  const openSession = useCallback(async (id: string) => {
    dispatch({ type: 'busy', value: true });
    try {
      dispatch({ type: 'loadSession', value: await codingApi.chatSession(id) });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, []);

  const renameSession = useCallback(async (id: string, title: string) => {
    try {
      await codingApi.renameChatSession(id, title);
      await reloadSessions();
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, [reloadSessions]);

  const deleteSession = useCallback(async (id: string) => {
    try {
      await codingApi.deleteChatSession(id);
      if (state.activeConversationId === id) dispatch({ type: 'reset' });
      await reloadSessions();
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, [state.activeConversationId, reloadSessions]);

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
    setTaskKey: (value) => dispatch({ type: 'taskKey', value }),
    setPrompt: (value) => dispatch({ type: 'prompt', value }),
    setTrust: (value) => dispatch({ type: 'trust', value }),
    setNarrativeId: (value) => dispatch({ type: 'narrativeId', value }),
    reset: () => dispatch({ type: 'reset' }),
    openSession,
    renameSession,
    deleteSession,
    run,
    apply,
    restore,
    narrate,
  };
}

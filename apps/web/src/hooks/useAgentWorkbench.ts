import { useCallback, useEffect, useReducer } from 'react';
import {
  agentRequestSchema,
  narrativeRequestSchema,
  type AgentTrustMode,
  type CheckpointSummary,
  type GeneralSettingsPatch,
  type LlmProviderId,
} from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { announceAgentTurnFinished } from '../lib/agentEvents';
import { announceExternalGeneralSettings } from '../settings/events';
import { modelPatch } from '../settings/model';
import {
  agentWorkbenchReducer,
  errorMessage,
  initialAgentWorkbenchState,
  patchesFromResponse,
} from '../lib/agentWorkbench';
import type { ApplicablePatch } from '../lib/patches';
import { newConversationId, runPreflightError } from '../lib/agentRun';
import { useAgentBootstrap } from './useAgentBootstrap';
import { useCheckpointActions } from './useCheckpointActions';
import { useChatSessions } from './useChatSessions';
import { useWorkspaceFiles } from './useWorkspaceFiles';

/** How often an open conversation is reloaded while its background run is still pending. */
const pendingPollMs = 2000;

export interface AgentWorkbenchController {
  state: typeof initialAgentWorkbenchState;
  setTaskKey(value: string): void;
  setPrompt(value: string): void;
  setTrust(value: AgentTrustMode): void;
  setProvider(id: LlmProviderId): void;
  setModel(model: string): void;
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

  const { reloadSessions, openSession, renameSession, deleteSession } = useChatSessions(
    dispatch,
    state.activeConversationId,
  );

  const reloadCheckpoints = useAgentBootstrap(dispatch, reloadSessions);

  // Start work hands over a conversation whose run is still going: reload it until the run settles.
  const pendingConversation = state.turns.at(-1)?.pending ? state.activeConversationId : null;
  useEffect(() => {
    if (!pendingConversation) return undefined;
    const timer = window.setTimeout(() => { void openSession(pendingConversation); }, pendingPollMs);
    return () => window.clearTimeout(timer);
  }, [pendingConversation, state.turns, openSession]);

  // The dock edits the same machine-level settings as Settings → General, through the typed API.
  const changeSettings = useCallback(async (patch: GeneralSettingsPatch) => {
    try {
      // Settings are only opened on demand; keep their schemas out of the initial bundle.
      const { settingsApi } = await import('../api/settings');
      const view = await settingsApi.patchGeneral(patch);
      dispatch({ type: 'settings', value: view });
      announceExternalGeneralSettings(view);
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, []);

  const setProvider = useCallback(
    (id: LlmProviderId) => { void changeSettings({ selected: id }); },
    [changeSettings],
  );

  const setModel = useCallback((model: string) => {
    const settings = state.settings;
    const provider = settings?.providers.find((item) => item.id === settings.selected);
    if (!provider) return;
    const patch = modelPatch(provider, model);
    if (Object.keys(patch).length) void changeSettings(patch);
  }, [state.settings, changeSettings]);

  const run = useCallback(async () => {
    const prompt = state.prompt.trim();
    const preflight = runPreflightError(prompt, state.settings);
    if (preflight) {
      dispatch({ type: 'error', value: preflight });
      return;
    }
    const conversationId = state.activeConversationId ?? newConversationId();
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
      announceAgentTurnFinished();
    }
  }, [state.taskKey, state.prompt, state.trust, state.pluginId, state.settings, state.activeConversationId, workspace.files, reloadSessions]);

  const { apply, restore } = useCheckpointActions(
    dispatch,
    state.trust,
    state.checkpoints,
    workspace,
    reloadCheckpoints,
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
    setProvider,
    setModel,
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

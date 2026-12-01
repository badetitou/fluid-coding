import { useCallback, useReducer } from 'react';
import {
  agentRequestSchema,
  narrativeRequestSchema,
  type AgentTrustMode,
  type ChatSession,
  type ChatTurn,
  type CheckpointSummary,
  type GeneralSettingsPatch,
  type LlmProviderId,
} from '@fluid-coding/contracts';
import { codingApi } from '../api/coding';
import { settingsApi } from '../api/settings';
import { announceAgentTurnFinished } from '../lib/agentEvents';
import { defaultTrustStorage, readAgentTrust, writeAgentTrust } from '../lib/agentTrustPref';
import { announceExternalGeneralSettings } from '../settings/events';
import { modelPatch, selectedModel } from '../settings/model';
import {
  agentWorkbenchReducer,
  type AgentWorkbenchAction,
  errorMessage,
  initialAgentWorkbenchState,
  patchesFromResponse,
} from '../lib/agentWorkbench';
import type { ApplicablePatch } from '../lib/patches';
import { newConversationId, runPreflightError } from '../lib/agentRun';
import { useAgentBootstrap } from './useAgentBootstrap';
import { useAttachments, type AttachmentsController } from './useAttachments';
import { useCheckpointActions } from './useCheckpointActions';
import { useChatSessions } from './useChatSessions';
import { usePendingTurnPolling } from './usePendingTurnPolling';
import { useTeamChoice } from './useTeamChoice';
import { teamQuery } from '../lib/teamChoiceStore';
import { useWorkspaceFiles } from './useWorkspaceFiles';

export interface AgentWorkbenchController {
  state: typeof initialAgentWorkbenchState;
  attachments: Pick<AttachmentsController, 'attachments' | 'busy' | 'error'>;
  attach(path: string): Promise<boolean>;
  removeAttachment(id: string): void;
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
  stop(): Promise<void>;
  apply(patch: ApplicablePatch): Promise<void>;
  restore(checkpoint: CheckpointSummary): Promise<void>;
  narrate(): Promise<void>;
}

/** Tells the user a run ended: the notice names the patch count, and the page's live region hears it. */
function announceFinishedTurn(
  dispatch: (action: AgentWorkbenchAction) => void,
  turn: ChatTurn | undefined,
): void {
  if (!turn) return;
  dispatch({ type: 'notice', value: `${turn.patches.length} patch(es) proposed.` });
  announceAgentTurnFinished();
}

export function useAgentWorkbench(): AgentWorkbenchController {
  // The chat opens in the mode the viewer last chose here (Auto on first visit).
  const [state, dispatch] = useReducer(agentWorkbenchReducer, undefined, () => ({
    ...initialAgentWorkbenchState,
    trust: readAgentTrust(defaultTrustStorage()),
  }));
  const workspace = useWorkspaceFiles();
  const chips = useAttachments();
  const { choice: team } = useTeamChoice();

  const { reloadSessions, openSession, renameSession, deleteSession } = useChatSessions(
    dispatch,
    state.activeConversationId,
  );

  const reloadCheckpoints = useAgentBootstrap(dispatch, reloadSessions);

  // A background run (dock, Start work or task intake) fills its pending turn while it goes. The
  // shared polling hook owns the timer; this hook only stores what it reads and announces the end.
  const pendingConversation = state.turns.at(-1)?.pending ? state.activeConversationId : null;
  const showProgress = useCallback((session: ChatSession) => {
    dispatch({ type: 'loadSession', value: session });
  }, []);
  const finishRun = useCallback((session: ChatSession) => {
    dispatch({ type: 'loadSession', value: session });
    announceFinishedTurn(dispatch, session.turns.at(-1));
    void reloadSessions();
  }, [reloadSessions]);
  const reportPollError = useCallback((message: string) => {
    dispatch({ type: 'error', value: message });
  }, []);
  usePendingTurnPolling({
    conversationId: pendingConversation,
    pending: !!pendingConversation,
    onProgress: showProgress,
    onSettled: finishRun,
    onError: reportPollError,
  });

  // The dock edits the same machine-level settings as Settings → General, through the typed API.
  const changeSettings = useCallback(async (patch: GeneralSettingsPatch) => {
    try {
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
    // Enter while a send is in flight must not send the same message twice.
    if (state.busy) return;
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
        model: selectedModel(state.settings),
        attachments: chips.attachments,
        team: teamQuery(team),
      });
      const started = await codingApi.startAgent(state.pluginId, request);
      chips.clear();
      dispatch({ type: 'sent', value: prompt });
      const session = await codingApi.chatSession(started.conversationId);
      dispatch({ type: 'loadSession', value: session });
      // A pending turn is finished by the shared poll; a settled one (mock mode) is announced now.
      if (!session.turns.at(-1)?.pending) {
        announceFinishedTurn(dispatch, session.turns.at(-1));
        await reloadSessions();
      }
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    } finally {
      dispatch({ type: 'busy', value: false });
    }
  }, [state.busy, state.taskKey, state.prompt, state.trust, state.pluginId, state.settings, state.activeConversationId, workspace.files, reloadSessions, chips, team]);

  // The run keeps going on the server until its process ends; the pending turn then settles as failed
  // ("stopped by the user") and the poll above shows it, so this only reports whether a run was in flight.
  const stop = useCallback(async () => {
    const conversationId = state.activeConversationId;
    if (!conversationId) return;
    try {
      const { stopped } = await codingApi.stopAgentRun(conversationId);
      dispatch({ type: 'notice', value: stopped ? 'Stopping the run…' : 'No run is in progress.' });
    } catch (error) {
      dispatch({ type: 'error', value: errorMessage(error) });
    }
  }, [state.activeConversationId]);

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
    attachments: { attachments: chips.attachments, busy: chips.busy, error: chips.error },
    attach: chips.attach,
    removeAttachment: chips.remove,
    setTaskKey: (value) => dispatch({ type: 'taskKey', value }),
    setPrompt: (value) => dispatch({ type: 'prompt', value }),
    setTrust: (value) => {
      writeAgentTrust(defaultTrustStorage(), value);
      dispatch({ type: 'trust', value });
    },
    setProvider,
    setModel,
    setNarrativeId: (value) => dispatch({ type: 'narrativeId', value }),
    reset: () => dispatch({ type: 'reset' }),
    openSession,
    renameSession,
    deleteSession,
    run,
    stop,
    apply,
    restore,
    narrate,
  };
}

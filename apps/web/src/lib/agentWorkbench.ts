import type {
  AgentResponse,
  AgentTrustMode,
  ChatSession,
  ChatSessionSummary,
  ChatTurn,
  CheckpointList,
  GeneralSettingsView,
  NarrativeResponse,
  Now,
} from '@fluid-coding/contracts';
import type { ApplicablePatch } from './patches';
import { clearSentText } from './chatInput';

interface AgentWorkbenchState {
  /** Stable virtual agent id; the provider behind it comes from General settings. */
  pluginId: string;
  settings: GeneralSettingsView | null;
  prompt: string;
  submittedPrompt: string | null;
  activeConversationId: string | null;
  turns: ChatTurn[];
  sessions: ChatSessionSummary[];
  trust: AgentTrustMode;
  narrativeId: string;
  response: AgentResponse | null;
  checkpoints: CheckpointList;
  narrative: NarrativeResponse | null;
  applied: string[];
  busy: boolean;
  error: string | null;
  notice: string | null;
}

export const initialAgentWorkbenchState: AgentWorkbenchState = {
  pluginId: 'fluid',
  settings: null,
  prompt: '',
  submittedPrompt: null,
  activeConversationId: null,
  turns: [],
  sessions: [],
  // Create a task, the dock's opening mode; the dock sets it from its mode selector after that.
  trust: 'task',
  narrativeId: 'deterministic',
  response: null,
  checkpoints: [],
  narrative: null,
  applied: [],
  busy: false,
  error: null,
  notice: null,
};

/** The generic key of a chat that is not about a task. */
export const CHAT_TASK_KEY = 'chat';

/** The task a dock run belongs to: the task Home is on, else the generic chat key. */
export function runTaskKey(now: Pick<Now, 'currentTask'> | null): string {
  return now?.currentTask?.key ?? CHAT_TASK_KEY;
}

export type AgentWorkbenchAction =
  | { type: 'settings'; value: GeneralSettingsView }
  | { type: 'prompt'; value: string }
  | { type: 'submit'; value: { prompt: string; conversationId: string } }
  /** The server accepted the message: the field is cleared unless the user typed something else. */
  | { type: 'sent'; value: string }
  | { type: 'trust'; value: AgentTrustMode }
  | { type: 'narrativeId'; value: string }
  | { type: 'busy'; value: boolean }
  | { type: 'error'; value: string | null }
  | { type: 'notice'; value: string | null }
  | { type: 'run'; value: AgentResponse }
  | { type: 'loadSession'; value: ChatSession }
  | { type: 'sessions'; value: ChatSessionSummary[] }
  | { type: 'checkpoints'; value: CheckpointList }
  | { type: 'narrative'; value: NarrativeResponse }
  | { type: 'applied'; value: string }
  | { type: 'reset' };

export function agentWorkbenchReducer(
  state: AgentWorkbenchState,
  action: AgentWorkbenchAction,
): AgentWorkbenchState {
  switch (action.type) {
    case 'settings':
      return { ...state, settings: action.value };
    case 'prompt':
      return { ...state, prompt: action.value };
    case 'sent':
      return { ...state, prompt: clearSentText(state.prompt, action.value) };
    case 'submit':
      return {
        ...state,
        submittedPrompt: action.value.prompt,
        activeConversationId: action.value.conversationId,
        response: null,
        narrative: null,
        applied: [],
        notice: null,
      };
    case 'sessions':
      return { ...state, sessions: action.value };
    case 'loadSession': {
      const turn = action.value.turns.at(-1);
      const response = turn ? {
        agent: action.value.agent,
        session: turn.agentSession,
        patches: turn.patches,
        messages: turn.messages,
        narrative: turn.narrative,
      } : null;
      return {
        ...state,
        activeConversationId: action.value.id,
        // The mode and the draft in the input are the viewer's: reloading a chat (including the
        // poll while a background run is pending) must not overwrite what they are typing.
        submittedPrompt: turn?.prompt ?? null,
        turns: action.value.turns,
        response,
        applied: [],
        error: null,
        notice: null,
      };
    }
    case 'trust':
      return { ...state, trust: action.value };
    case 'narrativeId':
      return { ...state, narrativeId: action.value };
    case 'busy':
      return { ...state, busy: action.value };
    case 'error':
      return { ...state, error: action.value };
    case 'notice':
      return { ...state, notice: action.value };
    case 'run':
      return {
        ...state,
        response: action.value,
        narrative: null,
        applied: [],
        error: null,
        notice: `${action.value.agent} returned ${action.value.patches.length} patch(es).`,
      };
    case 'checkpoints':
      return { ...state, checkpoints: action.value };
    case 'narrative':
      return { ...state, narrative: action.value };
    case 'applied':
      return {
        ...state,
        applied: state.applied.includes(action.value)
          ? state.applied
          : [...state.applied, action.value],
      };
    case 'reset':
      return {
        ...initialAgentWorkbenchState,
        pluginId: state.pluginId,
        trust: state.trust,
        settings: state.settings,
        checkpoints: state.checkpoints,
        sessions: state.sessions,
      };
    default:
      return state;
  }
}

export function patchesFromResponse(response: AgentResponse | null): ApplicablePatch[] {
  return response?.patches ?? [];
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

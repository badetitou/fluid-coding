import type {
  AgentResponse,
  AgentTrustMode,
  ChatSession,
  ChatSessionSummary,
  ChatTurn,
  GeneralSettingsView,
  Now,
} from '@fluid-coding/contracts';
import { clearSentText } from './chatInput';

interface AgentWorkbenchState {
  /** The default agent (`settings.defaultAgent`) runs every message; the dock never names another. */
  settings: GeneralSettingsView | null;
  prompt: string;
  submittedPrompt: string | null;
  activeConversationId: string | null;
  turns: ChatTurn[];
  sessions: ChatSessionSummary[];
  trust: AgentTrustMode;
  response: AgentResponse | null;
  busy: boolean;
  error: string | null;
  notice: string | null;
}

export const initialAgentWorkbenchState: AgentWorkbenchState = {
  settings: null,
  prompt: '',
  submittedPrompt: null,
  activeConversationId: null,
  turns: [],
  sessions: [],
  // Create a task, the dock's opening mode; the dock sets it from its mode selector after that.
  trust: 'task',
  response: null,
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
  | { type: 'busy'; value: boolean }
  | { type: 'error'; value: string | null }
  | { type: 'notice'; value: string | null }
  | { type: 'run'; value: AgentResponse }
  | { type: 'loadSession'; value: ChatSession }
  | { type: 'sessions'; value: ChatSessionSummary[] }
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
        error: null,
        notice: null,
      };
    }
    case 'trust':
      return { ...state, trust: action.value };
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
        error: null,
        notice: `${action.value.agent} returned ${action.value.patches.length} patch(es).`,
      };
    case 'reset':
      return {
        ...initialAgentWorkbenchState,
        trust: state.trust,
        settings: state.settings,
        sessions: state.sessions,
      };
    default:
      return state;
  }
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** True while any listed conversation still has a turn being written: the History beam and its refresh. */
export const anySessionRunning = (sessions: readonly ChatSessionSummary[]): boolean =>
  sessions.some((session) => session.running);

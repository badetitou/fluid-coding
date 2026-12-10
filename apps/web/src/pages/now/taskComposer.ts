import type {
  AttachmentRef,
  ChatTurn, TaskIntakeDraft, TaskIntakeMessage, TaskIntakeQuestion, TaskIntakeReply, TaskIntakeSetItem,
} from '@fluid-coding/contracts';
import { appendTurn } from '../../lib/taskIntake';
import { clearSentText } from '../../lib/chatInput';

/** `idle` → `asking` (intake running) → `proposed` (draft shown) → `creating` → `idle`. */
export type ComposerPhase = 'idle' | 'asking' | 'proposed' | 'creating';

export interface ComposerState {
  input: string;
  /** The text of the message being asked, kept so a failed intake can give it back. */
  sent: string | null;
  messages: TaskIntakeMessage[];
  /** The durable conversation whose pending turn is being followed, if the run is in flight. */
  conversationId: string | null;
  /** The conversation this issue's intake started; follow-ups continue it. Cleared once the issue is created. */
  thread: string | null;
  /** The pending turn as the agent writes it: streamed text, tools and sub-agents included. */
  progress: ChatTurn[];
  /** Contract-based questions the last reply asked; the answer is sent as the next user turn (#111). */
  questions: TaskIntakeQuestion[];
  /** True while a question answer is the pending user turn, so a failure does not type it back. */
  answering: boolean;
  draft: TaskIntakeDraft | null;
  /** A proposed set of linked issues (#99); the agent replaces it whole on each round. Empty when none. */
  set: TaskIntakeSetItem[];
  attachments: AttachmentRef[];
  phase: ComposerPhase;
  error: string | null;
  notice: { text: string; key: string } | null;
  /** Bumped by every send and Discard: a reply carrying an older number is ignored. */
  request: number;
}

export type ComposerEvent =
  | { type: 'input'; value: string }
  | { type: 'attach'; ref: AttachmentRef }
  | { type: 'detach'; id: string }
  | { type: 'send'; offline: boolean }
  | { type: 'answer'; content: string; offline: boolean }
  | { type: 'intake-start'; request: number; conversationId: string }
  | { type: 'intake-progress'; request: number; turns: ChatTurn[] }
  | { type: 'intake-ok'; request: number; reply: TaskIntakeReply }
  | { type: 'intake-fail'; request: number; message: string }
  | { type: 'create' }
  | { type: 'create-ok'; text: string; key: string }
  /** `created`: some issues already exist, so the draft or set is dropped rather than retried. */
  | { type: 'create-fail'; message: string; created: boolean }
  | { type: 'discard' };

export const initialComposerState: ComposerState = {
  input: '',
  sent: null,
  messages: [],
  conversationId: null,
  thread: null,
  progress: [],
  questions: [],
  answering: false,
  draft: null,
  set: [],
  attachments: [],
  phase: 'idle',
  error: null,
  notice: null,
  request: 0,
};

/** The transcript shown above the bar: the last turns only, so the bar stays short. */
const VISIBLE_TURNS = 6;
/** Body lines and sub-tasks shown on the draft card before "+N more". */
const PREVIEW_BODY_LINES = 3;
const PREVIEW_SUBTASKS = 5;

export function visibleTurns(messages: TaskIntakeMessage[]): TaskIntakeMessage[] {
  return messages.slice(-VISIBLE_TURNS);
}

/** Sending is single-flight: a new message waits for the reply, and a draft can be refined. */
export function canSend(
  input: string,
  phase: ComposerPhase,
  offline: boolean,
  questions = 0,
): boolean {
  return !offline && questions === 0 && input.trim().length > 0 && (phase === 'idle' || phase === 'proposed');
}

/** An answer is the only send accepted while questions are open (#111). */
export function canAnswer(questions: TaskIntakeQuestion[], phase: ComposerPhase, offline: boolean): boolean {
  return !offline && questions.length > 0 && phase === 'idle';
}

/** True when there is something to create: one draft, or a set with at least one issue. */
export function hasProposal(draft: TaskIntakeDraft | null, set: TaskIntakeSetItem[]): boolean {
  return draft !== null || set.length > 0;
}

export function canCreate(phase: ComposerPhase, draft: TaskIntakeDraft | null, set: TaskIntakeSetItem[] = []): boolean {
  return phase === 'proposed' && hasProposal(draft, set);
}

/** Discard is refused while an issue is being created: its result must not be dropped silently. */
export function canDiscard(phase: ComposerPhase): boolean {
  return phase !== 'creating';
}

/**
 * The live view shows only the turn still being written. The session also holds every earlier turn of
 * the thread, which the log above already renders; keeping them here would show each message twice.
 */
export function liveTurns(turns: ChatTurn[]): ChatTurn[] {
  return turns.filter((turn) => turn.pending);
}

/** The pure transition table. Effects (API calls) live in the hook and report back as events. */
export function composerReducer(state: ComposerState, event: ComposerEvent): ComposerState {
  switch (event.type) {
    case 'input':
      return { ...state, input: event.value };
    case 'attach': {
      if (state.attachments.some((item) => item.id === event.ref.id)) return state;
      return { ...state, attachments: [...state.attachments, event.ref] };
    }
    case 'detach':
      return { ...state, attachments: state.attachments.filter((item) => item.id !== event.id) };
    case 'send': {
      if (!canSend(state.input, state.phase, event.offline, state.questions.length)) return state;
      const content = state.input.trim();
      // The text stays in the field until the server accepts the message (`intake-start`).
      return {
        ...state,
        sent: content,
        messages: appendTurn(state.messages, { role: 'user', content }),
        conversationId: null,
        progress: [],
        answering: false,
        phase: 'asking',
        error: null,
        notice: null,
        request: state.request + 1,
      };
    }
    case 'answer': {
      if (!canAnswer(state.questions, state.phase, event.offline) || !event.content.trim()) return state;
      const content = event.content.trim();
      return {
        ...state,
        sent: content,
        messages: appendTurn(state.messages, { role: 'user', content }),
        conversationId: null,
        progress: [],
        answering: true,
        phase: 'asking',
        error: null,
        notice: null,
        request: state.request + 1,
      };
    }
    case 'intake-start': {
      if (event.request !== state.request) return state;
      // Accepted: clear the field, unless it holds an answer card's text or something typed meanwhile.
      const input = !state.answering && state.sent !== null ? clearSentText(state.input, state.sent) : state.input;
      return { ...state, input, conversationId: event.conversationId, thread: event.conversationId };
    }
    case 'intake-progress': {
      if (event.request !== state.request) return state;
      return { ...state, progress: liveTurns(event.turns) };
    }
    case 'intake-ok': {
      if (event.request !== state.request) return state;
      const reply = event.reply;
      return {
        ...state,
        sent: null,
        messages: appendTurn(state.messages, { role: 'assistant', content: reply.reply }),
        conversationId: null,
        progress: [],
        questions: reply.questions ?? [],
        answering: false,
        draft: reply.draft,
        set: reply.set ?? [],
        phase: hasProposal(reply.draft, reply.set ?? []) ? 'proposed' : 'idle',
      };
    }
    case 'intake-fail': {
      if (event.request !== state.request) return state;
      // Give the message back and drop its turn: nothing typed is lost, the transcript stays truthful.
      // A draft from before the refinement stays, so Create still works; typed text is never overwritten.
      const restore = !state.answering && state.input.trim().length === 0 && state.sent !== null;
      return {
        ...state,
        input: restore ? (state.sent ?? '') : state.input,
        sent: null,
        messages: state.messages.slice(0, -1),
        conversationId: null,
        progress: [],
        answering: false,
        error: event.message,
        phase: hasProposal(state.draft, state.set) ? 'proposed' : 'idle',
      };
    }
    case 'create':
      if (!canCreate(state.phase, state.draft, state.set)) return state;
      return { ...state, phase: 'creating', error: null, notice: null };
    case 'create-ok':
      return { ...state, messages: [], draft: null, set: [], thread: null, phase: 'idle', notice: { text: event.text, key: event.key } };
    case 'create-fail':
      if (event.created) {
        // Part of it exists: keeping the proposal would let a retry create those issues twice.
        return { ...state, messages: [], draft: null, set: [], thread: null, phase: 'idle', error: event.message };
      }
      return { ...state, phase: 'proposed', error: event.message };
    case 'discard':
      if (!canDiscard(state.phase)) return state;
      return { ...initialComposerState, input: state.input, request: state.request + 1 };
  }
}

/** Tooltip of the send button: why it is disabled, or how to send from the keyboard. */
export function sendTitle(offline: boolean, questions: number): string {
  if (offline) return 'Needs the fluid-coding server';
  if (questions > 0) return 'Answer the questions above first';
  return 'Send with ⌘ or Ctrl Enter';
}

/** Label of the send button: it sends a message to the agent; creating is the draft card's button. */
export function sendLabel(phase: ComposerPhase): string {
  return phase === 'asking' ? 'Sending' : 'Send';
}

/** ⌘ Enter (macOS) or Ctrl Enter sends, as in the agent dock; a plain Enter inserts a newline. */
export function shortcutSends(event: {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  isComposing?: boolean;
}): boolean {
  // An IME is still composing: its Enter confirms a character, it must not send half-written text.
  return event.key === 'Enter' && !event.isComposing && (event.metaKey || event.ctrlKey);
}

interface DraftPreview {
  title: string;
  bodyLines: string[];
  subtasks: string[];
  /** Sub-tasks not shown in the card ("+N more"). */
  moreSubtasks: number;
}

export function draftPreview(draft: TaskIntakeDraft): DraftPreview {
  const lines = draft.body.split('\n').map((line) => line.trimEnd()).filter((line) => line.trim().length > 0);
  return {
    title: draft.title,
    bodyLines: lines.slice(0, PREVIEW_BODY_LINES),
    subtasks: draft.subtasks.slice(0, PREVIEW_SUBTASKS),
    moreSubtasks: Math.max(0, draft.subtasks.length - PREVIEW_SUBTASKS),
  };
}

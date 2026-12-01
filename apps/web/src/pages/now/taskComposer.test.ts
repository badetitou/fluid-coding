import { describe, expect, it } from 'vitest';
import type {
  ChatTurn, TaskIntakeDraft, TaskIntakeQuestion, TaskIntakeReply, TaskIntakeSetItem,
} from '@fluid-coding/contracts';
import {
  canAnswer,
  canCreate,
  canDiscard,
  hasProposal,
  canSend,
  composerReducer,
  draftPreview,
  initialComposerState,
  liveTurns,
  sendLabel,
  sendTitle,
  shortcutSends,
  visibleTurns,
  type ComposerState,
} from './taskComposer';

const draft: TaskIntakeDraft = {
  title: 'Export CSV',
  body: '## Context\n\nUsers need a file.\n\n\n- [ ] works\n- more\n- even more\n- last line',
  subtasks: ['Parse', 'Write', 'Test', 'Docs', 'Review', 'Ship', 'Announce'],
};

const question: TaskIntakeReply = { reply: 'Which format?', draft: null, set: null, questions: null };
const card: TaskIntakeQuestion[] = [{
  id: 'q1',
  items: [{
    key: 'screen', header: 'Screen', question: 'Where should it live?',
    multiple: false, custom: false,
    options: [
      { value: 'board', label: 'Task board', description: '' },
      { value: 'home', label: 'Now', description: '' },
    ],
  }],
}];
const questionCard: TaskIntakeReply = { reply: 'Which screen?', draft: null, set: null, questions: card };
const proposal: TaskIntakeReply = { reply: 'Here is a draft.', draft, set: null, questions: null };
const streaming = [{ prompt: 'Export', messages: ['Reading the brief'], tools: [], pending: true }] as unknown as ChatTurn[];

/** Sends `text` and returns the state with the request in flight. */
function sending(state: ComposerState, text: string): ComposerState {
  const typed = composerReducer(state, { type: 'input', value: text });
  return composerReducer(typed, { type: 'send', offline: false });
}

describe('canSend / canCreate / canDiscard', () => {
  it('sends only with text, when idle or proposed, and when the server is reachable', () => {
    expect(canSend('  fix it ', 'idle', false)).toBe(true);
    expect(canSend('refine', 'proposed', false)).toBe(true);
    expect(canSend('   ', 'idle', false)).toBe(false);
    expect(canSend('x', 'asking', false)).toBe(false);
    expect(canSend('x', 'creating', false)).toBe(false);
    expect(canSend('x', 'idle', true)).toBe(false);
    expect(canSend('x', 'idle', false, card.length)).toBe(false);
    expect(canAnswer(card, 'idle', false)).toBe(true);
    expect(canAnswer(card, 'asking', false)).toBe(false);
    expect(canAnswer([], 'idle', false)).toBe(false);
    expect(canAnswer(card, 'idle', true)).toBe(false);
  });

  it('creates only a proposed draft, and never discards while creating', () => {
    expect(canCreate('proposed', draft)).toBe(true);
    expect(canCreate('asking', draft)).toBe(false);
    expect(canCreate('proposed', null)).toBe(false);
    expect(canDiscard('creating')).toBe(false);
    expect(canDiscard('asking')).toBe(true);
  });
});

describe('composerReducer', () => {
  it('sends a message: transcript grows, the text stays until accepted, phase asking', () => {
    const next = sending(initialComposerState, 'Export CSV');
    expect(next.messages).toEqual([{ role: 'user', content: 'Export CSV' }]);
    expect(next.input).toBe('Export CSV');
    expect(next.phase).toBe('asking');
    expect(next.request).toBe(1);
  });

  it('clears the input once the server accepted the message', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const started = composerReducer(asking, { type: 'intake-start', request: asking.request, conversationId: 'c1' });
    expect(started.input).toBe('');
  });

  it('keeps text typed while sending when the server accepts the message', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const typing = composerReducer(asking, { type: 'input', value: 'also JSON' });
    const started = composerReducer(typing, { type: 'intake-start', request: asking.request, conversationId: 'c1' });
    expect(started.input).toBe('also JSON');
  });

  it('refuses a second send while asking (double send)', () => {
    const asking = sending(initialComposerState, 'first');
    const again = composerReducer(composerReducer(asking, { type: 'input', value: 'second' }), {
      type: 'send',
      offline: false,
    });
    expect(again.request).toBe(asking.request);
    expect(again.messages).toHaveLength(1);
    expect(again.input).toBe('second');
  });

  it('remembers the started conversation and stores the pending turn for the live view', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const started = composerReducer(asking, {
      type: 'intake-start', request: asking.request, conversationId: 'chat-intake-1',
    });
    expect(started.conversationId).toBe('chat-intake-1');
    const streamingState = composerReducer(started, {
      type: 'intake-progress', request: asking.request, turns: streaming,
    });
    expect(streamingState.progress).toEqual(streaming);
    expect(streamingState.draft).toBeNull();
    expect(streamingState.phase).toBe('asking');
  });

  it('keeps only the pending turn live when the session holds the whole thread', () => {
    const settled = { prompt: 'Export', messages: ['Which format?'], tools: [], pending: false } as unknown as ChatTurn;
    const thread = [settled, ...streaming] as ChatTurn[];
    const asking = sending(initialComposerState, 'CSV please');
    const live = composerReducer(asking, { type: 'intake-progress', request: asking.request, turns: thread });
    expect(live.progress).toEqual(streaming);
    expect(liveTurns(thread)).toEqual(streaming);
  });

  it('clears the live turn on settle, and ignores progress from an older request', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const stale = composerReducer(asking, { type: 'intake-progress', request: 0, turns: streaming });
    expect(stale.progress).toEqual([]);
    const started = composerReducer(asking, {
      type: 'intake-start', request: asking.request, conversationId: 'chat-intake-1',
    });
    const live = composerReducer(started, {
      type: 'intake-progress', request: asking.request, turns: streaming,
    });
    const done = composerReducer(live, { type: 'intake-ok', request: asking.request, reply: proposal });
    expect(done).toMatchObject({ conversationId: null, progress: [], draft: draft });
  });

  it('a question reply stays idle with no draft', () => {
    const asking = sending(initialComposerState, 'Export');
    const next = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: question });
    expect(next.phase).toBe('idle');
    expect(next.draft).toBeNull();
    expect(next.messages.at(-1)).toEqual({ role: 'assistant', content: 'Which format?' });
  });

  it('carries contract questions from the reply and refuses typed sends until they are answered', () => {
    const asking = sending(initialComposerState, 'Export');
    const asked = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: questionCard });
    expect(asked.questions).toEqual(card);
    expect(asked.phase).toBe('idle');
    expect(canSend('more detail', asked.phase, false, asked.questions.length)).toBe(false);
    const typed = composerReducer(asked, { type: 'input', value: 'more detail' });
    expect(composerReducer(typed, { type: 'send', offline: false })).toBe(typed);
  });

  it('appends a formatted answer as the next user turn in the same request', () => {
    const asking = sending(initialComposerState, 'Export');
    const asked = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: questionCard });
    const answered = composerReducer(asked, { type: 'answer', content: 'Answers:\nScreen: Task board', offline: false });
    expect(answered.messages.at(-1)).toEqual({ role: 'user', content: 'Answers:\nScreen: Task board' });
    expect(answered).toMatchObject({ phase: 'asking', sent: 'Answers:\nScreen: Task board', answering: true });
    expect(answered.request).toBe(asked.request + 1);
    expect(composerReducer(answered, { type: 'answer', content: 'again', offline: false })).toBe(answered);
  });

  it('keeps the cards when an answer fails, without typing the formatted answer back', () => {
    const asking = sending(initialComposerState, 'Export');
    const started = composerReducer(asking, { type: 'intake-start', request: asking.request, conversationId: 'c1' });
    const asked = composerReducer(started, { type: 'intake-ok', request: asking.request, reply: questionCard });
    const answered = composerReducer(asked, { type: 'answer', content: 'Answers:\nScreen: Task board', offline: false });
    const failed = composerReducer(answered, {
      type: 'intake-fail', request: answered.request, message: 'boom',
    });
    expect(failed).toMatchObject({ input: '', questions: card, phase: 'idle', answering: false });
    expect(failed.messages).toHaveLength(2);
    expect(canAnswer(failed.questions, failed.phase, false)).toBe(true);
  });

  it('shows a plain-text agent reply as the assistant turn', () => {
    const asking = sending(initialComposerState, 'Export');
    const plain: TaskIntakeReply = { reply: 'I need to know the format first.', draft: null, set: null, questions: null };
    const next = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: plain });
    expect(next.error).toBeNull();
    expect(next.messages.at(-1)).toEqual({ role: 'assistant', content: plain.reply });
  });

  it('a draft reply moves to proposed; a later reply without draft withdraws it', () => {
    const asking = sending(initialComposerState, 'Export');
    const proposed = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: proposal });
    expect(proposed.phase).toBe('proposed');
    expect(proposed.draft).toEqual(draft);

    const refining = sending(proposed, 'add tests');
    const withdrawn = composerReducer(refining, {
      type: 'intake-ok',
      request: refining.request,
      reply: question,
    });
    expect(withdrawn.draft).toBeNull();
  });

  it('a failed intake gives the message back and drops its turn', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const failed = composerReducer(asking, { type: 'intake-fail', request: asking.request, message: 'no provider' });
    expect(failed.input).toBe('Export CSV');
    expect(failed.messages).toEqual([]);
    expect(failed.error).toBe('no provider');
    expect(failed.phase).toBe('idle');
  });

  it('ignores a reply from an older request (stale response after Discard)', () => {
    const asking = sending(initialComposerState, 'Export');
    const discarded = composerReducer(asking, { type: 'discard' });
    const late = composerReducer(discarded, { type: 'intake-ok', request: asking.request, reply: proposal });
    expect(late.draft).toBeNull();
    expect(late.phase).toBe('idle');
  });

  it('ignores a late failure from an older request too', () => {
    const asking = sending(initialComposerState, 'Export');
    const discarded = composerReducer(asking, { type: 'discard' });
    const late = composerReducer(discarded, { type: 'intake-fail', request: asking.request, message: 'boom' });
    expect(late.error).toBeNull();
  });

  it('creates: phase creating, then success clears the transcript and draft and shows the notice', () => {
    const asking = sending(initialComposerState, 'Export');
    const proposed = composerReducer(asking, { type: 'intake-ok', request: asking.request, reply: proposal });
    const creating = composerReducer(proposed, { type: 'create' });
    expect(creating.phase).toBe('creating');
    const done = composerReducer(creating, {
      type: 'create-ok',
      text: 'Created local:14 in the local board.',
      key: 'local:14',
    });
    expect(done).toMatchObject({ phase: 'idle', draft: null, messages: [], notice: { key: 'local:14' } });
  });

  it('keeps the draft when the parent could not be created, so the user can retry', () => {
    const proposed = composerReducer(
      sending(initialComposerState, 'Export'),
      { type: 'intake-ok', request: 1, reply: proposal },
    );
    const failed = composerReducer(composerReducer(proposed, { type: 'create' }), {
      type: 'create-fail',
      message: 'forge refused',
      created: false,
    });
    expect(failed).toMatchObject({ phase: 'proposed', error: 'forge refused' });
    expect(failed.draft).toEqual(draft);
  });

  it('drops the draft when the parent exists but a sub-task failed, so a retry cannot duplicate it', () => {
    const proposed = composerReducer(
      sending(initialComposerState, 'Export'),
      { type: 'intake-ok', request: 1, reply: proposal },
    );
    const failed = composerReducer(composerReducer(proposed, { type: 'create' }), {
      type: 'create-fail',
      message: 'Created local:3, but a sub-task failed: disk full',
      created: true,
    });
    expect(failed).toMatchObject({ phase: 'idle', draft: null, messages: [] });
  });

  it('refuses Discard while creating', () => {
    const proposed = composerReducer(
      sending(initialComposerState, 'Export'),
      { type: 'intake-ok', request: 1, reply: proposal },
    );
    const creating = composerReducer(proposed, { type: 'create' });
    expect(composerReducer(creating, { type: 'discard' })).toBe(creating);
  });

  it('does not create without a proposed draft', () => {
    expect(composerReducer(initialComposerState, { type: 'create' })).toBe(initialComposerState);
  });

  it('keeps the typed follow-up on Discard', () => {
    const proposed = composerReducer(
      sending(initialComposerState, 'Export'),
      { type: 'intake-ok', request: 1, reply: proposal },
    );
    const typed = composerReducer(proposed, { type: 'input', value: 'actually CSV and JSON' });
    const discarded = composerReducer(typed, { type: 'discard' });
    expect(discarded).toMatchObject({ phase: 'idle', draft: null, messages: [], input: 'actually CSV and JSON' });
  });
});

describe('presentation helpers', () => {
  it('shows the last six turns only', () => {
    const turns = Array.from({ length: 8 }, (_, index) => ({ role: 'user' as const, content: `m${index}` }));
    expect(visibleTurns(turns).map((turn) => turn.content)).toEqual(['m2', 'm3', 'm4', 'm5', 'm6', 'm7']);
  });

  it('previews three body lines and five sub-tasks, then a "more" count', () => {
    const preview = draftPreview(draft);
    expect(preview.bodyLines).toEqual(['## Context', 'Users need a file.', '- [ ] works']);
    expect(preview.subtasks).toHaveLength(5);
    expect(preview.moreSubtasks).toBe(2);
  });

  it('explains the send button in its tooltip and labels send as an action on the agent', () => {
    expect(sendTitle(true, 0)).toBe('Needs the fluid-coding server');
    expect(sendTitle(false, 2)).toBe('Answer the questions above first');
    expect(sendTitle(false, 0)).toBe('Send with ⌘ or Ctrl Enter');
    expect(sendLabel('idle')).toBe('Send');
    expect(sendLabel('asking')).toBe('Sending');
  });

  it('sends on ⌘ or Ctrl Enter only', () => {
    expect(shortcutSends({ key: 'Enter', metaKey: true, ctrlKey: false })).toBe(true);
    expect(shortcutSends({ key: 'Enter', metaKey: false, ctrlKey: true })).toBe(true);
    expect(shortcutSends({ key: 'Enter', metaKey: false, ctrlKey: false })).toBe(false);
  });
});

describe('reducer edge cases from review', () => {
  it('a failed run drops the live turn: partial text is never shown as a draft', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const live = composerReducer(asking, {
      type: 'intake-progress', request: asking.request, turns: streaming,
    });
    const failed = composerReducer(live, {
      type: 'intake-fail', request: asking.request, message: 'stopped by the user',
    });
    expect(failed).toMatchObject({ progress: [], conversationId: null, draft: null, phase: 'idle' });
  });

  it('keeps text typed while asking when the intake fails, instead of overwriting it', () => {
    const asking = sending(initialComposerState, 'Export CSV');
    const typing = composerReducer(asking, { type: 'input', value: 'actually JSON' });
    const failed = composerReducer(typing, { type: 'intake-fail', request: asking.request, message: 'boom' });
    expect(failed.input).toBe('actually JSON');
  });

  it('keeps the previous draft when a refinement fails, so Create still matches canCreate', () => {
    const proposed = composerReducer(sending(initialComposerState, 'Export'), {
      type: 'intake-ok',
      request: 1,
      reply: proposal,
    });
    const refining = sending(proposed, 'add tests');
    const failed = composerReducer(refining, { type: 'intake-fail', request: refining.request, message: 'boom' });
    expect(failed.phase).toBe('proposed');
    expect(failed.draft).toEqual(draft);
    expect(canCreate(failed.phase, failed.draft)).toBe(true);
  });

  it('keeps the draft visible while a refinement is asking', () => {
    const proposed = composerReducer(sending(initialComposerState, 'Export'), {
      type: 'intake-ok',
      request: 1,
      reply: proposal,
    });
    const refining = sending(proposed, 'add tests');
    expect(refining.draft).toEqual(draft);
    expect(refining.phase).toBe('asking');
  });

  it('ignores Enter during IME composition', () => {
    expect(shortcutSends({ key: 'Enter', metaKey: true, ctrlKey: false, isComposing: true })).toBe(false);
  });
});

const setItems: TaskIntakeSetItem[] = [
  { ref: 'p', title: 'Export', body: '', parent: null, related: [] },
  { ref: 'c', title: 'CSV button', body: '', parent: 'p', related: [] },
];
const setProposal: TaskIntakeReply = { reply: 'Two issues.', draft: null, set: setItems, questions: null };

describe('a proposed set (#99)', () => {
  it('counts as a proposal, so it can be created only from proposed', () => {
    expect(hasProposal(null, setItems)).toBe(true);
    expect(hasProposal(null, [])).toBe(false);
    expect(canCreate('proposed', null, setItems)).toBe(true);
    expect(canCreate('asking', null, setItems)).toBe(false);
  });

  it('a set reply moves to proposed and carries the set', () => {
    const next = composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal });
    expect(next).toMatchObject({ phase: 'proposed', draft: null, set: setItems });
  });

  it('a later reply without a set withdraws it, as it does for a draft', () => {
    const proposed = composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal });
    const again = composerReducer(sending(proposed, 'Only the export'), {
      type: 'intake-ok', request: 2, reply: { reply: 'Which format?', draft: null, set: null, questions: null },
    });
    expect(again).toMatchObject({ phase: 'idle', set: [] });
  });

  it('a reply with a new set replaces the whole set', () => {
    const proposed = composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal });
    const edited = composerReducer(sending(proposed, 'Add a docs issue'), {
      type: 'intake-ok', request: 2, reply: { reply: 'Added.', draft: null, set: [...setItems, { ref: 'd', title: 'Docs', body: '', parent: null, related: [] }], questions: null },
    });
    expect(edited.set.map((item) => item.ref)).toEqual(['p', 'c', 'd']);
  });

  it('creating a set and discarding it both clear the set', () => {
    const proposed = composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal });
    const created = composerReducer(composerReducer(proposed, { type: 'create' }), { type: 'create-ok', text: 'Created', key: 'local:1' });
    expect(created).toMatchObject({ set: [], phase: 'idle' });
    expect(composerReducer(proposed, { type: 'discard' })).toMatchObject({ set: [], phase: 'idle' });
  });

  it('a partly created set is dropped, so a retry cannot create its issues twice', () => {
    const creating = composerReducer(
      composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal }),
      { type: 'create' },
    );
    const failed = composerReducer(creating, { type: 'create-fail', message: 'boom', created: true });
    expect(failed).toMatchObject({ set: [], phase: 'idle', error: 'boom' });
  });

  it('a set that failed before anything was created stays proposed', () => {
    const creating = composerReducer(
      composerReducer(sending(initialComposerState, 'Export'), { type: 'intake-ok', request: 1, reply: setProposal }),
      { type: 'create' },
    );
    expect(composerReducer(creating, { type: 'create-fail', message: 'disk full', created: false })).toMatchObject({
      phase: 'proposed', set: setItems,
    });
  });
});

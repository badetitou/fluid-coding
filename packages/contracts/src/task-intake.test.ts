import { describe, expect, it } from 'vitest';
import { taskIntakeReplySchema, taskIntakeRequestSchema, taskIntakeStartSchema } from './index';

describe('task intake contracts', () => {
  it('requires a conversation id and an agent to follow a background run', () => {
    expect(taskIntakeStartSchema.parse({ conversationId: 'chat-1', agent: 'fluid' })).toEqual({
      conversationId: 'chat-1', agent: 'fluid',
    });
    expect(taskIntakeStartSchema.safeParse({ conversationId: '', agent: 'fluid' }).success).toBe(false);
    expect(taskIntakeStartSchema.safeParse({ conversationId: 'chat-1' }).success).toBe(false);
  });

  it('accepts a question turn with no draft', () => {
    const reply = taskIntakeReplySchema.parse({ reply: 'Which screen does this touch?', draft: null });
    expect(reply.draft).toBeNull();
  });

  it('defaults a draft to an empty body and no sub-tasks', () => {
    const reply = taskIntakeReplySchema.parse({ reply: 'Here is a draft.', draft: { title: 'Add export' } });
    expect(reply.draft).toEqual({ title: 'Add export', body: '', subtasks: [] });
  });

  it('rejects a blank title and a blank sub-task', () => {
    expect(taskIntakeReplySchema.safeParse({ reply: 'x', draft: { title: '' } }).success).toBe(false);
    expect(
      taskIntakeReplySchema.safeParse({ reply: 'x', draft: { title: 'ok', subtasks: [''] } }).success,
    ).toBe(false);
  });

  it('requires at least one message and a known role', () => {
    expect(taskIntakeRequestSchema.safeParse({ messages: [] }).success).toBe(false);
    expect(
      taskIntakeRequestSchema.safeParse({ messages: [{ role: 'system', content: 'hi' }] }).success,
    ).toBe(false);
    expect(
      taskIntakeRequestSchema.safeParse({ messages: [{ role: 'user', content: 'hi' }] }).success,
    ).toBe(true);
  });
});

describe('task intake set contracts (#99)', () => {
  it('reads a set of linked issues and a parent with children', () => {
    const reply = taskIntakeReplySchema.parse({
      reply: 'Three issues.',
      draft: null,
      set: [
        { ref: 'p', title: 'Export', body: 'Context' },
        { ref: 'c', title: 'CSV button', parent: 'p' },
        { ref: 'd', title: 'Docs', related: ['p'] },
      ],
    });
    expect(reply.set?.[0]).toEqual({ ref: 'p', title: 'Export', body: 'Context', parent: null, related: [] });
    expect(reply.set?.[1]?.parent).toBe('p');
    expect(reply.set?.[2]?.related).toEqual(['p']);
  });

  it('treats a reply without a set field as no set', () => {
    expect(taskIntakeReplySchema.parse({ reply: 'Which scope?', draft: null }).set).toBeNull();
  });

  it('rejects a blank set item title and ref', () => {
    expect(taskIntakeReplySchema.safeParse({ reply: 'x', draft: null, set: [{ ref: 'a', title: '' }] }).success).toBe(false);
    expect(taskIntakeReplySchema.safeParse({ reply: 'x', draft: null, set: [{ ref: '', title: 'A' }] }).success).toBe(false);
  });

  it('sends the current set with the request, defaulting to none', () => {
    const messages = [{ role: 'user', content: 'Add export' }];
    expect(taskIntakeRequestSchema.parse({ messages }).currentSet).toEqual([]);
    const withSet = taskIntakeRequestSchema.parse({
      messages,
      currentSet: [{ ref: 'a', title: 'Add export' }],
    });
    expect(withSet.currentSet[0]).toMatchObject({ ref: 'a', parent: null, related: [] });
  });
});

describe('task intake question contracts (#111)', () => {
  const item = {
    key: 'screen',
    header: 'Screen',
    question: 'Where should the button live?',
    multiple: true,
    custom: true,
    options: [
      { value: 'board', label: 'Board' },
      { value: 'home', label: 'Now' },
    ],
  };
  const questions = [{ id: 'q1', items: [item] }];

  it('mirrors AgentQuestion with its flags and options', () => {
    const reply = taskIntakeReplySchema.parse({ reply: 'Which screen?', draft: null, questions });
    expect(reply.questions?.[0]?.items[0]).toEqual({
      ...item,
      options: [
        { value: 'board', label: 'Board', description: '' },
        { value: 'home', label: 'Now', description: '' },
      ],
    });
    expect(reply.set).toBeNull();
  });

  it('defaults missing questions to null', () => {
    expect(taskIntakeReplySchema.parse({ reply: 'x', draft: null }).questions).toBeNull();
  });

  it('rejects shapes the Rust parser rejects too', () => {
    const parse = (value: unknown) => taskIntakeReplySchema.safeParse(value).success;
    expect(parse({ reply: 'x', draft: null, questions: [] })).toBe(true);
    expect(parse({ reply: 'x', draft: null, questions: [questions[0], questions[0], questions[0]] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [questions[0], questions[0]] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [{ id: 'q', items: [item, item] }] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [{ id: 'q', items: [{ ...item, options: [item.options[0]] }] }] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [{ id: '', items: [item] }] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [{ id: 'q', items: [] }] })).toBe(false);
    expect(parse({ reply: 'x', draft: null, questions: [{ id: 'q', items: [{ ...item, question: '  ' }] }] })).toBe(false);
    expect(parse({
      reply: 'x',
      draft: null,
      questions: [{ id: 'q', items: [{ ...item, options: [item.options[0], { ...item.options[1], value: 'board' }] }] }],
    })).toBe(false);
  });

  it('rejects a question turn that also proposes a draft or a set', () => {
    const parse = (value: unknown) => taskIntakeReplySchema.safeParse(value).success;
    expect(parse({
      reply: 'x', draft: { title: 'Too early', body: '', subtasks: [] }, questions,
    })).toBe(false);
    expect(parse({
      reply: 'x', draft: null, set: [{ ref: 'a', title: 'Too early' }], questions,
    })).toBe(false);
  });
});

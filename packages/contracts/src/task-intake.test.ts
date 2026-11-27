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

import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { taskChatsSchema, taskChatStatusSchema } from './task-chats';

// Shared with the Rust tests in `fluid-core` (`tasks/chats.rs`): same file, same states.
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

describe('task chats contract', () => {
  it('parses the shared fixture with one chat per state', () => {
    const raw = JSON.parse(readFileSync(resolve(fixtureDir, 'task-chats.json'), 'utf8')) as unknown;
    const parsed = taskChatsSchema.parse(raw);
    expect(parsed.chats.map((chat) => chat.status)).toEqual(['running', 'failed', 'finished']);
    expect(parsed.chats.map((chat) => chat.onNow)).toEqual([true, false, false]);
  });

  it('reads a chat from before Back to now as not on Now', () => {
    const parsed = taskChatsSchema.parse({
      chats: [{ id: 'a', title: 'A', status: 'finished', updatedAt: '2026-11-30T10:00:00Z', agent: 'claude', turnCount: 1 }],
    });
    expect(parsed.chats[0]?.onNow).toBe(false);
  });

  it('defaults to no chat and refuses an unknown status', () => {
    expect(taskChatsSchema.parse({})).toEqual({ chats: [] });
    expect(taskChatStatusSchema.safeParse('stopped').success).toBe(false);
  });
});

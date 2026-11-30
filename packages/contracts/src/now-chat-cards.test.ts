import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { nowChatCardsSchema } from './now-chat-cards';

// Shared with the Rust tests in `fluid-core` (`back_to_now.rs`): same file, same wire shape.
const fixtureDir = resolve(dirname(fileURLToPath(import.meta.url)), '../../../fixtures/contracts');

describe('now chat cards contract', () => {
  it('parses the shared fixture', () => {
    const raw = JSON.parse(readFileSync(resolve(fixtureDir, 'now-chat-cards.json'), 'utf8')) as unknown;
    const parsed = nowChatCardsSchema.parse(raw);
    expect(parsed.cards.map((card) => card.status)).toEqual(['running', 'finished']);
  });

  it('defaults to no card and refuses a card without a parked time', () => {
    expect(nowChatCardsSchema.parse({})).toEqual({ cards: [] });
    const missing = { cards: [{ id: 'a', title: 'A', summary: '', status: 'running', taskKey: '', agent: 'claude', updatedAt: '' }] };
    expect(nowChatCardsSchema.safeParse(missing).success).toBe(false);
  });
});

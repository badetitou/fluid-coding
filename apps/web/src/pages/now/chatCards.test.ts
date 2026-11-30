import { describe, expect, it } from 'vitest';
import type { NowChatCard } from '@fluid-coding/contracts';
import { beamRuns, cardArchiveLabel, cardOpenLabel, cardsHeading } from './chatCards';

const card = (status: NowChatCard['status']): NowChatCard => ({
  id: 'chat-1',
  title: 'Show the chats',
  summary: 'I am wiring the list.',
  status,
  taskKey: 'local:task-1',
  agent: 'claude',
  updatedAt: '2026-11-30T10:00:00Z',
  parkedAt: '2026-11-30T10:01:00Z',
});

describe('chat cards on Now', () => {
  it('runs the beam only while the chat is running', () => {
    expect(beamRuns(card('running'))).toBe(true);
    expect(beamRuns(card('finished'))).toBe(false);
    expect(beamRuns(card('failed'))).toBe(false);
  });

  it('counts the cards in the heading', () => {
    expect(cardsHeading(1)).toBe('1 chat on Now');
    expect(cardsHeading(3)).toBe('3 chats on Now');
  });

  it('names the open and archive actions after the chat', () => {
    expect(cardOpenLabel(card('running'))).toBe('Open chat: Show the chats (Running)');
    expect(cardArchiveLabel(card('finished'))).toBe('Archive card: Show the chats');
  });
});

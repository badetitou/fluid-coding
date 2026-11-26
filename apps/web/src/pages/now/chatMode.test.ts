import { describe, expect, it } from 'vitest';
import { mockGeneralView } from '../../lib/settingsMock';
import {
  agentLabel, chatLayout, chatModeReducer, chatTitle, escapeAction, escapeLeaves, flipDelta, motionTimings, showBack,
  type ChatMode, type ChatModeEvent,
} from './chatMode';

const run = (events: ChatModeEvent[], from: ChatMode = 'now') => events.reduce(chatModeReducer, from);

describe('chatModeReducer', () => {
  it('goes now → leaving → chat on the first send', () => {
    expect(run(['send'])).toBe('leaving');
    expect(run(['send', 'cards-gone'])).toBe('chat');
  });

  it('returns chat → returning → now and can enter again', () => {
    expect(run(['back', 'chat-gone'], 'chat')).toBe('now');
    expect(run(['back', 'chat-gone', 'send'], 'chat')).toBe('leaving');
  });

  it('ignores events that do not apply to the current phase', () => {
    expect(run(['back', 'cards-gone', 'chat-gone'])).toBe('now');
    expect(run(['send', 'send', 'back'])).toBe('leaving');
    expect(run(['send', 'cards-gone'], 'chat')).toBe('chat');
    expect(run(['cards-gone'], 'returning')).toBe('returning');
  });
});

describe('chatLayout', () => {
  it('shows cards until they are gone and the chat until it is gone', () => {
    expect(chatLayout('now')).toEqual({ showCards: true, showChat: false, pinned: false });
    expect(chatLayout('leaving')).toEqual({ showCards: true, showChat: false, pinned: false });
    expect(chatLayout('chat')).toEqual({ showCards: false, showChat: true, pinned: true });
    expect(chatLayout('returning')).toEqual({ showCards: false, showChat: true, pinned: true });
  });

  it('shows the back control exactly while the chat is shown', () => {
    expect((['now', 'leaving', 'chat', 'returning'] as ChatMode[]).map(showBack)).toEqual([false, false, true, true]);
  });
});

describe('escapeLeaves', () => {
  it('leaves only an empty chat', () => {
    expect(escapeLeaves('chat', 0)).toBe(true);
    expect(escapeLeaves('chat', 2)).toBe(false);
    expect(escapeLeaves('now', 0)).toBe(false);
    expect(escapeLeaves('leaving', 0)).toBe(false);
  });
});

describe('labels', () => {
  it('names the provider, and falls back to the agent name alone', () => {
    const view = mockGeneralView();
    const selected = view.providers.find((item) => item.id === view.selected);
    expect(agentLabel(view)).toBe(selected ? `Fluid Agent · ${selected.label}` : 'Fluid Agent');
    expect(agentLabel(null)).toBe('Fluid Agent');
    expect(agentLabel({ ...view, selected: null })).toBe('Fluid Agent');
  });

  it('titles an empty and a running chat', () => {
    expect(chatTitle(0)).toBe('New task chat');
    expect(chatTitle(3)).toBe('Task chat');
  });
});

describe('motion', () => {
  it('uses the mockup timings, and zero everywhere under reduced motion', () => {
    const full = motionTimings(false);
    expect([full.cardOut, full.composer, full.chatInDelay]).toEqual([220, 480, 120]);
    expect(Object.values(motionTimings(true)).every((value) => value === 0)).toBe(true);
  });

  it('computes the translation from the old box to the new one', () => {
    expect(flipDelta({ left: 30, top: 100 }, { left: 40, top: 700 })).toEqual({ x: -10, y: -600 });
  });
});

describe('escapeAction', () => {
  const key = { key: 'Escape', defaultPrevented: false, isComposing: false };
  it('leaves an empty chat on a plain Escape', () => {
    expect(escapeAction('chat', 0, key, false)).toBe(true);
  });
  it('ignores IME composition, handled keys, open popups, other keys and non-empty chats', () => {
    expect(escapeAction('chat', 0, { ...key, isComposing: true }, false)).toBe(false);
    expect(escapeAction('chat', 0, { ...key, defaultPrevented: true }, false)).toBe(false);
    expect(escapeAction('chat', 0, key, true)).toBe(false);
    expect(escapeAction('chat', 0, { ...key, key: 'a' }, false)).toBe(false);
    expect(escapeAction('chat', 2, key, false)).toBe(false);
  });
});

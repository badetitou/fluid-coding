import type { GeneralSettingsView } from '@fluid-coding/contracts';

/**
 * Home view mode. `leaving` and `returning` are the two animated phases: cards on their way out,
 * chat on its way out. The composer is pinned to the bottom in `chat` and `returning`.
 */
export type ChatMode = 'now' | 'leaving' | 'chat' | 'returning';
export type ChatModeEvent = 'send' | 'cards-gone' | 'back' | 'chat-gone';

export function chatModeReducer(mode: ChatMode, event: ChatModeEvent): ChatMode {
  switch (event) {
    case 'send':
      return mode === 'now' ? 'leaving' : mode;
    case 'cards-gone':
      return mode === 'leaving' ? 'chat' : mode;
    case 'back':
      return mode === 'chat' ? 'returning' : mode;
    case 'chat-gone':
      return mode === 'returning' ? 'now' : mode;
  }
}

export interface ChatLayout {
  showCards: boolean;
  showChat: boolean;
  pinned: boolean;
}

export function chatLayout(mode: ChatMode): ChatLayout {
  return {
    showCards: mode === 'now' || mode === 'leaving',
    showChat: mode === 'chat' || mode === 'returning',
    pinned: mode === 'chat' || mode === 'returning',
  };
}

/** Escape leaves only an empty chat: a conversation with turns is never dropped from view by accident. */
export function escapeLeaves(mode: ChatMode, turnCount: number): boolean {
  return mode === 'chat' && turnCount === 0;
}

/** The back control is shown whenever the chat is the current view or on its way out. */
export function showBack(mode: ChatMode): boolean {
  return mode === 'chat' || mode === 'returning';
}

export const AGENT_NAME = 'Fluid Agent';

/** "Fluid Agent · Claude": the provider label shown above each reply; just the name before settings load. */
export function agentLabel(settings: GeneralSettingsView | null): string {
  const provider = settings?.providers.find((item) => item.id === settings.selected);
  return provider ? `${AGENT_NAME} · ${provider.label}` : AGENT_NAME;
}

export function chatTitle(turnCount: number): string {
  return turnCount === 0 ? 'New task chat' : 'Task chat';
}

/** Motion timings in ms, from the validated mockup. All zero under reduced motion. */
export interface MotionTimings {
  cardOut: number;
  cardStagger: number;
  composer: number;
  chatIn: number;
  chatInDelay: number;
  chatOut: number;
  cardIn: number;
  backIn: number;
}

const FULL: MotionTimings = {
  cardOut: 220, cardStagger: 35, composer: 480, chatIn: 420, chatInDelay: 120, chatOut: 200, cardIn: 360, backIn: 300,
};
const NONE: MotionTimings = {
  cardOut: 0, cardStagger: 0, composer: 0, chatIn: 0, chatInDelay: 0, chatOut: 0, cardIn: 0, backIn: 0,
};

export function motionTimings(reduced: boolean): MotionTimings {
  return reduced ? NONE : FULL;
}

/** Offset that moves an element from its old box to its new one (FLIP, translation only). */
export function flipDelta(
  first: { left: number; top: number },
  last: { left: number; top: number },
): { x: number; y: number } {
  return { x: first.left - last.left, y: first.top - last.top };
}

/** matchMedia is missing in some embedded webviews and test runners: treat that as "no preference". */
export function prefersReducedMotion(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function'
    && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Escape handling for the Home chat: ignored while an IME composition is open, when another handler already
 * took the key, and when focus sits inside an open popover or menu (that widget owns Escape).
 */
export function escapeAction(
  mode: ChatMode,
  turnCount: number,
  event: { key: string; defaultPrevented: boolean; isComposing: boolean },
  insideOpenPopup: boolean,
): boolean {
  if (event.key !== 'Escape' || event.defaultPrevented || event.isComposing || insideOpenPopup) return false;
  return escapeLeaves(mode, turnCount);
}

/** True when the element sits in an expanded menu trigger's subtree or in a composer popover. */
export function inOpenPopup(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest('[aria-expanded="true"], .composer-popover') !== null;
}

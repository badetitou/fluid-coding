import { useCallback, useEffect, useLayoutEffect, useReducer, useRef, type RefObject } from 'react';
import { chatModeReducer, escapeAction, inOpenPopup, motionTimings, prefersReducedMotion, type ChatMode } from './chatMode';
import { cardsIn, cardsOut, chatIn, chatOut, composerBox, composerMove } from './chatMotion';

export interface ChatModeController {
  mode: ChatMode;
  /** Call when a message is accepted for sending. */
  enter(): void;
  back(): void;
}

const timings = () => motionTimings(prefersReducedMotion());
/** A ChatField popover left open while focus moved elsewhere still owns the first Escape. */
const openPopupExists = () => document.querySelector('.composer-popover') !== null;

/**
 * Drives the Home view transition. The pure reducer decides the phases; this hook only measures and
 * animates (transform and opacity), then reports back when each animated phase is over.
 */
export function useChatMode(page: RefObject<HTMLElement | null>, turnCount: number): ChatModeController {
  const [mode, dispatch] = useReducer(chatModeReducer, 'now');
  const first = useRef<DOMRect | null>(null);

  useEffect(() => {
    const root = page.current;
    if (!root || (mode !== 'leaving' && mode !== 'returning')) return;
    let live = true;
    const t = timings();
    const leaving = mode === 'leaving';
    void (leaving ? cardsOut(root, t) : chatOut(root, t)).then(() => {
      if (!live) return;
      first.current = composerBox(root);
      dispatch(leaving ? 'cards-gone' : 'chat-gone');
    });
    return () => { live = false; };
  }, [mode, page]);

  // After the DOM switched: composer moves from its old box, the incoming view fades in.
  useLayoutEffect(() => {
    const root = page.current;
    const from = first.current;
    if (!root || !from || (mode !== 'chat' && mode !== 'now')) return;
    first.current = null;
    const t = timings();
    composerMove(root, from, t);
    if (mode === 'chat') {
      chatIn(root, t);
    } else {
      cardsIn(root, t);
      root.querySelector<HTMLElement>('.now-title')?.focus({ preventScroll: true });
    }
  }, [mode, page]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (escapeAction(mode, turnCount, event, inOpenPopup(event.target) || openPopupExists())) dispatch('back');
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [mode, turnCount]);

  return {
    mode,
    enter: useCallback(() => dispatch('send'), []),
    back: useCallback(() => dispatch('back'), []),
  };
}

import { useLayoutEffect, useRef, type RefObject } from 'react';
import { shouldRestoreFocus, type CardFocus } from '../lib/cardFocus';

/**
 * A card that changes column is remounted, which drops the focus it held. Remember the control
 * (`data-slot`) focused inside a card, and after `signature` changes put focus back on the same
 * control of the same card.
 */
export function useCardFocus(container: RefObject<HTMLElement | null>, signature: string): void {
  const remembered = useRef<{ focus: CardFocus; element: Element } | null>(null);
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return undefined;
    const onFocusIn = (event: FocusEvent) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      const key = target?.closest<HTMLElement>('[data-flip-key]')?.dataset['flipKey'];
      const slot = target?.dataset['slot'];
      remembered.current = target && key && slot ? { focus: { key, slot }, element: target } : null;
    };
    root.addEventListener('focusin', onFocusIn);
    return () => root.removeEventListener('focusin', onFocusIn);
  }, [container]);
  useLayoutEffect(() => {
    const root = container.current;
    const last = remembered.current;
    if (!root || !last) return;
    const lost = document.activeElement === null || document.activeElement === document.body;
    if (!shouldRestoreFocus({ connected: last.element.isConnected }, lost)) return;
    const card = [...root.querySelectorAll<HTMLElement>('[data-flip-key]')].find((el) => el.dataset['flipKey'] === last.focus.key);
    const control = [...(card?.querySelectorAll<HTMLElement>('[data-slot]') ?? [])].find((el) => el.dataset['slot'] === last.focus.slot);
    control?.focus({ preventScroll: true });
  }, [container, signature]);
}

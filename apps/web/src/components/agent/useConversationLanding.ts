import { useLayoutEffect, useRef, type RefObject } from 'react';
import { chooseLanding, isNearBottom } from './landingModel';

/** Quiet time after the last change before the view stops settling on its landing point. */
const SETTLE_QUIET_MS = 400;
const USER_SCROLL_EVENTS = ['wheel', 'touchstart', 'keydown', 'pointerdown'] as const;

function messageNodes(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>('[data-message-key]'));
}

/**
 * Lands a conversation on its linked message, or on the newest one. While content is still arriving the view
 * keeps settling there; the first user scroll or a quiet spell ends that. After that the view only follows new
 * content while the user is already at the bottom, so it never jumps away from what they are reading.
 */
export function useConversationLanding(container: RefObject<HTMLElement | null>, sessionKey: string, linkedKey: string | null): void {
  const linked = useRef(linkedKey);
  linked.current = linkedKey;

  useLayoutEffect(() => {
    const el = container.current;
    if (!el) return undefined;
    let settling = true;
    let atBottom = true;
    let quietTimer: number | undefined;

    const landOnLinked = (key: string): boolean => {
      const node = messageNodes(el).find((candidate) => candidate.dataset.messageKey === key);
      if (!node) return false;
      el.scrollTop += node.getBoundingClientRect().top - el.getBoundingClientRect().top;
      return true;
    };

    const land = () => {
      if (settling) {
        const landing = chooseLanding(linked.current, messageNodes(el).map((node) => node.dataset.messageKey ?? ''));
        if (landing.kind === 'message' && landOnLinked(landing.key)) return;
        el.scrollTop = el.scrollHeight;
      } else if (atBottom) {
        el.scrollTop = el.scrollHeight;
      }
    };

    const endSettling = () => {
      settling = false;
      window.clearTimeout(quietTimer);
    };
    const onScroll = () => {
      atBottom = isNearBottom(el);
    };
    const observer = new MutationObserver(() => {
      land();
      if (!settling) return;
      window.clearTimeout(quietTimer);
      quietTimer = window.setTimeout(endSettling, SETTLE_QUIET_MS);
    });

    land();
    quietTimer = window.setTimeout(endSettling, SETTLE_QUIET_MS);
    observer.observe(el, { childList: true, subtree: true, characterData: true });
    el.addEventListener('scroll', onScroll, { passive: true });
    USER_SCROLL_EVENTS.forEach((type) => el.addEventListener(type, endSettling, { passive: true }));
    return () => {
      observer.disconnect();
      window.clearTimeout(quietTimer);
      el.removeEventListener('scroll', onScroll);
      USER_SCROLL_EVENTS.forEach((type) => el.removeEventListener(type, endSettling));
    };
  }, [container, sessionKey]);
}

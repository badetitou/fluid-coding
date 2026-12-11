import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { dockFrame, siblingsOutside } from './dockFrame';

/**
 * Phone sheet behaviour: pins the element to the visual viewport (so the composer stays above the on-screen
 * keyboard), moves focus into it, makes everything behind it inert, and closes on Escape. Everything is
 * undone when `active` turns false or the element unmounts.
 */
export function useDockFrame(ref: RefObject<HTMLElement | null>, active: boolean, onEscape: () => void): void {
  const escape = useRef(onEscape);
  escape.current = onEscape;
  useEffect(() => {
    const element = ref.current;
    if (!active || !element) return;
    const viewport = window.visualViewport;
    const apply = () => {
      const frame = dockFrame(viewport, window.innerHeight);
      if (!frame) {
        element.style.removeProperty('--dock-top');
        element.style.removeProperty('--dock-height');
        element.removeAttribute('data-keyboard');
        return;
      }
      element.style.setProperty('--dock-top', `${frame.top}px`);
      element.style.setProperty('--dock-height', `${frame.height}px`);
      element.toggleAttribute('data-keyboard', frame.keyboardOpen);
    };
    apply();
    viewport?.addEventListener('resize', apply);
    viewport?.addEventListener('scroll', apply);
    const root = element.closest('[data-rail-position]') ?? document.body;
    const behind = siblingsOutside(element, root).filter((node) => !node.hasAttribute('inert'));
    behind.forEach((node) => node.setAttribute('inert', ''));
    // Focus moves into the sheet unless a child already asked for it (the New task field).
    if (!element.contains(document.activeElement)) element.focus({ preventScroll: true });
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented) escape.current();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      viewport?.removeEventListener('resize', apply);
      viewport?.removeEventListener('scroll', apply);
      behind.forEach((node) => node.removeAttribute('inert'));
      window.removeEventListener('keydown', onKey);
      element.style.removeProperty('--dock-top');
      element.style.removeProperty('--dock-height');
      element.removeAttribute('data-keyboard');
    };
  }, [ref, active]);
}

import { useEffect, useRef, type DependencyList } from 'react';

/**
 * After an edit removes the focused control, focus falls to <body>. Set `focusNext` to a CSS
 * selector inside the card before the edit; once `deps` change the match is focused, else
 * "+ Add member".
 */
export function useCardFocus(deps: DependencyList) {
  const cardRef = useRef<HTMLLIElement>(null);
  const focusNext = useRef<string | null>(null);
  useEffect(() => {
    const selector = focusNext.current;
    focusNext.current = null;
    if (!selector) return;
    const target = cardRef.current?.querySelector<HTMLElement>(selector);
    (target ?? cardRef.current?.querySelector<HTMLElement>('.team-add'))?.focus();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);
  return { cardRef, focusNext };
}

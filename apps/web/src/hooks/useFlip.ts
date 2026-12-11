import { useLayoutEffect, useRef, type RefObject } from 'react';
import { enteringKeys, flipDeltas, type Point } from '../lib/flip';

const DURATION_MS = 200;
const reduced = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

/** Card positions inside the container's scrolling content, so a page or board scroll is not a move. */
function measure(container: HTMLElement): Map<string, Point> {
  const origin = container.getBoundingClientRect();
  const positions = new Map<string, Point>();
  container.querySelectorAll<HTMLElement>('[data-flip-key]').forEach((element) => {
    const box = element.getBoundingClientRect();
    positions.set(element.dataset['flipKey'] ?? '', {
      x: box.left - origin.left + container.scrollLeft,
      y: box.top - origin.top + container.scrollTop,
    });
  });
  return positions;
}

/**
 * FLIP: when `signature` changes (a card changed column), every card that moved slides from its old
 * place, and a new card fades in. Transform and opacity only, 200 ms, skipped under reduced motion.
 * Between signature changes positions are only remembered, so expanding a card never animates others.
 */
export function useFlip(container: RefObject<HTMLElement | null>, signature: string): void {
  const previous = useRef<{ signature: string; positions: Map<string, Point> } | null>(null);
  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    const positions = measure(root);
    const last = previous.current;
    previous.current = { signature, positions };
    if (!last || last.signature === signature || reduced()) return;
    const byKey = new Map<string, HTMLElement>();
    root.querySelectorAll<HTMLElement>('[data-flip-key]').forEach((el) => byKey.set(el.dataset['flipKey'] ?? '', el));
    const options = { duration: DURATION_MS, easing: 'cubic-bezier(0.2, 0, 0, 1)' };
    for (const [key, delta] of flipDeltas(last.positions, positions)) {
      byKey.get(key)?.animate?.([{ transform: `translate(${delta.x}px, ${delta.y}px)` }, { transform: 'none' }], options);
    }
    for (const key of enteringKeys(last.positions, positions)) {
      byKey.get(key)?.animate?.([{ opacity: 0 }, { opacity: 1 }], options);
    }
  }, [container, signature]);
}

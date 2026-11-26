import { flipDelta, type MotionTimings } from './chatMode';

const EASE = 'cubic-bezier(.2,.8,.2,1)';

/** Plays a transform/opacity animation; resolves at once without the Web Animations API or with zero time. */
function play(element: Element, frames: Keyframe[], duration: number, delay = 0): Promise<void> {
  if (duration <= 0 || typeof element.animate !== 'function') return Promise.resolve();
  return element.animate(frames, { duration, delay, easing: EASE, fill: 'both' }).finished.then(
    () => undefined,
    () => undefined,
  );
}

const SHOWN = { opacity: 1, transform: 'none' };
const query = (page: HTMLElement, selector: string): HTMLElement[] =>
  Array.from(page.querySelectorAll<HTMLElement>(selector));

/** Cards (or the skeleton / error block when there are none) fade up and out, staggered. */
export function cardTargets(page: HTMLElement): HTMLElement[] {
  const slots = query(page, '.now-slot');
  return slots.length > 0 ? slots : query(page, '.now-body');
}

export function cardsOut(page: HTMLElement, t: MotionTimings): Promise<void> {
  return Promise.all(cardTargets(page).map((card, index) =>
    play(card, [SHOWN, { opacity: 0, transform: 'translateY(-10px)' }], t.cardOut, index * t.cardStagger),
  )).then(() => undefined);
}

export function chatOut(page: HTMLElement, t: MotionTimings): Promise<void> {
  const chat = query(page, '.now-chat')[0];
  return chat ? play(chat, [SHOWN, { opacity: 0, transform: 'translateY(14px)' }], t.chatOut) : Promise.resolve();
}

/** The composer's box before the view changes; null when it is not mounted. */
export function composerBox(page: HTMLElement): DOMRect | null {
  return query(page, '.now-composer')[0]?.getBoundingClientRect() ?? null;
}

/** Composer glides from its old box to its new one. Translation only: its width changes at once. */
export function composerMove(page: HTMLElement, first: DOMRect, t: MotionTimings): void {
  const composer = query(page, '.now-composer')[0];
  if (!composer) return;
  const { x, y } = flipDelta(first, composer.getBoundingClientRect());
  if (x === 0 && y === 0) return;
  void play(composer, [{ transform: `translate(${x}px, ${y}px)` }, { transform: 'none' }], t.composer);
}

export function chatIn(page: HTMLElement, t: MotionTimings): void {
  const chat = query(page, '.now-chat')[0];
  if (chat) void play(chat, [{ opacity: 0, transform: 'translateY(14px)' }, SHOWN], t.chatIn, t.chatInDelay);
  const back = query(page, '.now-back')[0];
  if (back) void play(back, [{ opacity: 0, transform: 'translateX(-8px)' }, SHOWN], t.backIn, t.chatInDelay + 80);
}

export function cardsIn(page: HTMLElement, t: MotionTimings): void {
  cardTargets(page).forEach((card, index) => {
    void play(card, [{ opacity: 0, transform: 'translateY(12px)' }, SHOWN], t.cardIn, 160 + index * 45);
  });
}
